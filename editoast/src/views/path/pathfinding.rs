use std::collections::BTreeSet;
use std::collections::HashMap;
use std::collections::HashSet;
use std::collections::hash_map::DefaultHasher;
use std::hash::Hash;
use std::hash::Hasher as _;
use std::sync::Arc;

use authz;
use authz::v2;
use axum::Extension;
use axum::extract::Json;
use axum::extract::Path;
use axum::extract::State;
use core_client::AsCoreRequest as _;
use core_client::CoreClient;
use core_client::Headers;
use core_client::pathfinding::PathfindingCoreResult;
use core_client::pathfinding::PathfindingInputError;
use core_client::pathfinding::PathfindingNotFound;
use core_client::pathfinding::PathfindingRequest;
use database::DbConnection;
use derive_more::From;
use editoast_derive::ViewError;
use educe::Educe;
use itertools::Itertools as _;
use ordered_float::OrderedFloat;
use schemas::infra::OperationalPointStop;
use schemas::infra::hashing_forced_op_stops;
use schemas::rolling_stock::LoadingGaugeType;
use schemas::rolling_stock::SupportedSignalingSystemVariant;
use schemas::rolling_stock::hashing_supported_signaling_systems_variant;
use schemas::train_schedule::PathItemLocation;
use schemas::train_schedule::TrainScheduleLike;
use serde::Deserialize;
use serde::Serialize;
use thiserror::Error;
use tracing::debug;
use tracing::info;
use unit_system::units;
use utoipa::ToSchema;

use crate::AppState;
use crate::authentication;
#[expect(deprecated, reason = "ViewError migration is ongoing")]
use crate::error::Result;
use crate::views::AuthorizerError;
use crate::views::CoreError;
use crate::views::DatabaseError;
use crate::views::infra::InfraNotFound;
use crate::views::path::operational_point_cache::OperationalPointCache;
use crate::views::timetable::PhysicsConsistParameters;
use models::Infra;
use models::prelude::*;

#[derive(Debug, Error, ViewError, From)]
pub(in crate::views) enum PathfindingError {
    #[error(transparent)]
    InfraNotFound(
        #[from]
        #[view_error]
        InfraNotFound,
    ),
    #[error(transparent)]
    #[from(database::DatabaseError, database::DatabasePoolError, models::Error)]
    Database(#[view_error] DatabaseError),
    #[error(transparent)]
    Authorizer(
        #[from]
        #[view_error]
        AuthorizerError,
    ),
    #[error(transparent)]
    #[from(core_client::Error)]
    Core(#[view_error] CoreError),
}

/// Path input is described by some rolling stock information
/// and a list of path waypoints
#[derive(Deserialize, Clone, Debug, educe::Educe, ToSchema)]
#[educe(Hash)]
#[cfg_attr(test, derive(Serialize))]
pub(in crate::views) struct PathfindingInput {
    /// The loading gauge of the rolling stock
    rolling_stock_loading_gauge: LoadingGaugeType,
    /// Can the rolling stock run on non-electrified tracks
    rolling_stock_is_thermal: bool,
    /// List of supported electrification modes.
    /// Empty if does not support any electrification
    rolling_stock_supported_electrifications: BTreeSet<String>,
    /// List of supported signaling systems
    #[educe(Hash(method(hashing_supported_signaling_systems_variant)))]
    rolling_stock_supported_signaling_systems: HashSet<SupportedSignalingSystemVariant>,
    /// List of waypoints given to the pathfinding
    path_items: Vec<PathfindingItem>,
    /// Rolling stock maximum speed
    #[schema(value_type = f64)]
    rolling_stock_maximum_speed: OrderedFloat<f64>,
    /// Rolling stock length in millimeters
    rolling_stock_length: u64,
    /// Speed limit tag, used to estimate the travel time
    speed_limit_tag: Option<String>,
    /// Stop the train at the next block-delimiting signal,
    /// staying in the same block and keeping the tail on the initial position
    stops_at_end_of_block: Option<bool>,
    /// Set of authorized track section ids, empty means no restriction
    #[serde(default)]
    allowed_track_sections: BTreeSet<String>,
    /// List of operational points where stop is mandatory
    #[educe(Hash(method(hashing_forced_op_stops)))]
    #[serde(default)]
    forced_op_stops: HashSet<OperationalPointStop>,
}

#[derive(Debug, Serialize, Deserialize, PartialEq, Clone, ToSchema, Hash)]
pub(crate) struct PathfindingItem {
    pub(crate) location: PathItemLocation,
    pub(crate) can_backtrack: bool,
}

impl PathfindingInput {
    pub fn from(
        consist: &PhysicsConsistParameters,
        train_schedule: &impl TrainScheduleLike,
    ) -> Self {
        let can_backtracks: HashSet<_> = train_schedule
            .schedule()
            .iter()
            .filter(|item| item.can_backtrack)
            .map(|item| &item.at)
            .collect();
        Self {
            rolling_stock_loading_gauge: consist.compute_loading_gauge(),
            rolling_stock_is_thermal: consist.traction_engine.effort_curves.has_thermal_curves(),
            rolling_stock_supported_electrifications: consist
                .traction_engine
                .effort_curves
                .supported_electrification(),
            rolling_stock_supported_signaling_systems: consist
                .traction_engine
                .supported_signaling_systems
                .iter()
                .map_into()
                .collect(),
            rolling_stock_maximum_speed: OrderedFloat(units::meter_per_second::from(
                consist.compute_max_speed(),
            )),
            rolling_stock_length: units::millimeter::from(consist.compute_length()).round() as u64,
            path_items: train_schedule
                .path()
                .iter()
                .map(|path_item| PathfindingItem {
                    location: path_item.location.clone(),
                    can_backtrack: can_backtracks.contains(&path_item.key),
                })
                .collect(),
            speed_limit_tag: train_schedule.speed_limit_tag().cloned(),
            stops_at_end_of_block: Some(train_schedule.options().stops_at_end_of_block()),
            allowed_track_sections: BTreeSet::new(),
            forced_op_stops: HashSet::new(),
        }
    }

    /// Generates a unique hash based on the pathfinding entries.
    /// We need to recalculate the path if:
    ///   - The path entry is different
    ///   - The infrastructure has been modified
    ///   - The application has been updated (the algorithm or payloads may have changed)
    fn compute_path_hash_with_versioning(
        &self,
        infra: i64,
        infra_version: i64,
        app_version: Option<&str>,
    ) -> String {
        // Use provided app version or default
        let osrd_version = app_version.unwrap_or("default");
        let mut hasher = DefaultHasher::new();
        self.hash(&mut hasher);
        let hash_path_input = hasher.finish();
        format!("pathfinding_{osrd_version}.{infra}.{infra_version}.{hash_path_input}")
    }

    fn path_item_locations(&self) -> Vec<&PathItemLocation> {
        self.path_items
            .iter()
            .map(|item| &item.location)
            .collect_vec()
    }
}

impl From<&PathfindingInput> for core_task::PathfindingConsist {
    fn from(val: &PathfindingInput) -> Self {
        core_task::PathfindingConsist {
            loading_gauge: val.rolling_stock_loading_gauge,
            thermal: val.rolling_stock_is_thermal,
            supported_electrifications: val.rolling_stock_supported_electrifications.clone(),
            supported_signaling_systems: val.rolling_stock_supported_signaling_systems.clone(),
            maximum_speed: val.rolling_stock_maximum_speed,
            length: val.rolling_stock_length,
            speed_limit_tag: val.speed_limit_tag.clone(),
        }
    }
}

impl From<PathfindingInput> for core_task::PathfindingConsist {
    fn from(val: PathfindingInput) -> Self {
        (&val).into()
    }
}

#[editoast_derive::title_variants]
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, ToSchema)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum PathfindingResult {
    Success(core_client::pathfinding::PathfindingResult),
    Failure(PathfindingFailure),
}

impl From<PathfindingCoreResult> for PathfindingResult {
    fn from(core_result: PathfindingCoreResult) -> Self {
        match core_result {
            PathfindingCoreResult::Success(success) => match success.length {
                0 => PathfindingResult::Failure(PathfindingFailure::PathfindingInputError(
                    PathfindingInputError::ZeroLengthPath,
                )),
                _ => PathfindingResult::Success(success),
            },
            PathfindingCoreResult::NotFoundInBlocks {
                track_section_ranges,
                length,
            } => PathfindingResult::Failure(PathfindingFailure::PathfindingNotFound(
                PathfindingNotFound::NotFoundInBlocks {
                    track_section_ranges,
                    length,
                },
            )),
            PathfindingCoreResult::NotFoundInRoutes {
                track_section_ranges,
                length,
            } => PathfindingResult::Failure(PathfindingFailure::PathfindingNotFound(
                PathfindingNotFound::NotFoundInRoutes {
                    track_section_ranges,
                    length,
                },
            )),
            PathfindingCoreResult::NotFoundInTracks => PathfindingResult::Failure(
                PathfindingFailure::PathfindingNotFound(PathfindingNotFound::NotFoundInTracks),
            ),
            PathfindingCoreResult::IncompatibleConstraints {
                relaxed_constraints_path,
                incompatible_constraints,
            } => PathfindingResult::Failure(PathfindingFailure::PathfindingNotFound(
                PathfindingNotFound::IncompatibleConstraints {
                    relaxed_constraints_path,
                    incompatible_constraints,
                },
            )),
            PathfindingCoreResult::InvalidPathItems { items } => {
                PathfindingResult::Failure(PathfindingFailure::PathfindingInputError(
                    PathfindingInputError::InvalidPathItems { items },
                ))
            }
            PathfindingCoreResult::NotEnoughPathItems => {
                PathfindingResult::Failure(PathfindingFailure::PathfindingInputError(
                    PathfindingInputError::NotEnoughPathItems,
                ))
            }
            PathfindingCoreResult::RollingStockNotFound { rolling_stock_name } => {
                PathfindingResult::Failure(PathfindingFailure::PathfindingInputError(
                    PathfindingInputError::RollingStockNotFound { rolling_stock_name },
                ))
            }
        }
    }
}

#[editoast_derive::title_variants]
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, ToSchema, Educe)]
#[educe(Default)]
#[serde(tag = "failed_status", rename_all = "snake_case")]
pub enum PathfindingFailure {
    PathfindingInputError(PathfindingInputError),
    #[educe(Default)]
    PathfindingNotFound(PathfindingNotFound),
}

/// Compute a pathfinding
#[editoast_derive::route]
#[utoipa::path(
    post, path = "",
    tag = "pathfinding",
    params(
        ("infra_id" = i64, Path, description = "The infra id"),
    ),
    request_body = PathfindingInput,
    responses(
        (status = 200, description = "Pathfinding Result", body = PathfindingResult),
        PathfindingError
    ),
)]
pub(in crate::views) async fn post(
    State(AppState {
        db_pool,
        valkey_client,
        openfga,
        ..
    }): State<AppState>,
    Extension(authn_state): Extension<authentication::State>,
    Extension(core_client): Extension<CoreClient>,
    Path(infra_id): Path<i64>,
    Json(path_input): Json<PathfindingInput>,
) -> std::result::Result<Json<PathfindingResult>, PathfindingError> {
    let conn = db_pool.get().await?;
    let infra = Infra::retrieve_or_fail(conn.clone(), infra_id, || {
        PathfindingError::from(InfraNotFound { infra_id })
    })
    .await?;

    v2::infra_privilege_check(
        authz::Infra(infra_id),
        authz::InfraPrivilege::CanRestrictedRead,
    )
    .run::<AuthorizerError, _>(&authn_state.authorizer(&openfga))
    .await?;

    let op_cache =
        OperationalPointCache::load_path_items(conn, infra.id, &path_input.path_item_locations())
            .await?;
    let pathfinding_request = match build_pathfinding_request(&path_input, &infra, &op_cache) {
        Ok(pathfinding_request) => pathfinding_request,
        Err(result) => return Ok(Json(*result)),
    };
    use core_task::Task as _;
    let result = pathfinding_request.run(valkey_client, core_client).await?;
    Ok(Json(result.into()))
}

/// Pathfinding batch computation given a list of path inputs
#[expect(deprecated, reason = "ViewError migration is ongoing")]
async fn pathfinding_blocks_batch(
    conn: DbConnection,
    valkey_conn: &mut cache::Connection,
    core: CoreClient,
    infra: &Infra,
    pathfinding_inputs: &[PathfindingInput],
    app_version: Option<&str>,
) -> Result<Vec<Arc<PathfindingResult>>> {
    let mut hash_to_path_indexes: HashMap<String, Vec<usize>> = HashMap::default();
    let mut path_request_map: HashMap<String, PathfindingInput> = HashMap::default();
    let initial_value = Arc::new(PathfindingResult::Failure(PathfindingFailure::default()));
    let mut pathfinding_results = vec![initial_value; pathfinding_inputs.len()];
    for (index, path_input) in pathfinding_inputs.iter().enumerate() {
        let pathfinding_hash =
            path_input.compute_path_hash_with_versioning(infra.id, infra.version, app_version);
        hash_to_path_indexes
            .entry(pathfinding_hash.clone())
            .or_default()
            .push(index);
        path_request_map
            .entry(pathfinding_hash)
            .or_insert(path_input.clone());
    }

    info!(
        nb_pathfindings = pathfinding_inputs.len(),
        nb_unique_pathfindings = hash_to_path_indexes.len()
    );

    // Compute hashes of all path_inputs
    let hashes = hash_to_path_indexes.keys().collect::<Vec<_>>();

    // Try to retrieve the result from Valkey
    let pathfinding_cached_results: Vec<Option<Arc<PathfindingResult>>> = valkey_conn
        .json_get_bulk(&hashes)
        .await?
        .into_iter()
        .map(|result| result.map(Arc::new))
        .collect();
    let pathfinding_cached_results: HashMap<_, _> =
        hashes.into_iter().zip(pathfinding_cached_results).collect();

    // Report number of hit cache
    let nb_hit = pathfinding_cached_results.values().flatten().count();
    let nb_miss = pathfinding_cached_results.len() - nb_hit;
    info!(nb_hit, nb_miss, "Hit cache");

    // Handle miss cache:
    debug!("Extracting locations from path items");
    let path_items = pathfinding_cached_results
        .iter()
        .filter(|(_, res)| res.is_none())
        .flat_map(|(hash, _)| &path_request_map[*hash].path_items)
        .map(|item| &item.location)
        .collect_vec();
    let op_cache = OperationalPointCache::load_path_items(conn, infra.id, &path_items).await?;

    debug!(
        nb_path_items = path_items.len(),
        "Preparing pathfinding requests"
    );
    let mut to_cache = vec![];
    let mut pathfinding_requests = vec![];
    let mut to_compute_hashes = vec![];
    for (hash, pathfinding_result) in pathfinding_cached_results {
        if let Some(result) = pathfinding_result {
            hash_to_path_indexes[hash]
                .iter()
                .for_each(|index| pathfinding_results[*index] = result.clone());
            continue;
        }
        let pathfinding_input = &path_request_map[hash];
        match build_pathfinding_request(pathfinding_input, infra, &op_cache) {
            Ok(pathfinding_request) => {
                pathfinding_requests.push(pathfinding_request);
                to_compute_hashes.push(hash);
            }
            Err(result) => {
                let arc_result = Arc::new(*result.clone());
                hash_to_path_indexes[hash]
                    .iter()
                    .for_each(|index| pathfinding_results[*index] = arc_result.clone());
                to_cache.push((hash.to_string(), result));
            }
        }
    }

    debug!(
        nb_requests = pathfinding_requests.len(),
        "Sending pathfinding requests to core"
    );
    let mut futures = vec![];
    for request in &pathfinding_requests {
        futures.push(Box::pin(request.fetch(&core, Headers::default())));
    }
    let computed_paths: Vec<_> = futures::future::join_all(futures)
        .await
        .into_iter()
        .collect();

    for (path_result, hash) in computed_paths.into_iter().zip(to_compute_hashes) {
        let path = path_result?;
        to_cache.push((hash.to_string(), Box::new(path.clone().into())));
        let result: Arc<PathfindingResult> = Arc::new(path.into());
        hash_to_path_indexes[hash]
            .iter()
            .for_each(|index| pathfinding_results[*index] = result.clone());
    }

    debug!(nb_cached = to_cache.len(), "Caching pathfinding response");
    valkey_conn.json_set_bulk(to_cache).await?;

    Ok(pathfinding_results)
}

fn build_pathfinding_request(
    pathfinding_input: &PathfindingInput,
    infra: &Infra,
    op_cache: &OperationalPointCache,
) -> std::result::Result<PathfindingRequest, Box<PathfindingResult>> {
    if pathfinding_input.path_items.len() <= 1 {
        return Err(Box::from(PathfindingResult::Failure(
            PathfindingFailure::PathfindingInputError(PathfindingInputError::NotEnoughPathItems),
        )));
    }
    let track_offsets = op_cache
        .extract_location_from_path_items(&pathfinding_input.path_item_locations())
        .map_err(PathfindingResult::Failure)?;

    // Create the pathfinding request
    Ok(PathfindingRequest {
        infra: infra.id,
        expected_version: infra.version,
        path_items: track_offsets
            .into_iter()
            .zip(&pathfinding_input.path_items)
            .map(|(offsets, path_item)| core_client::pathfinding::PathItem {
                locations: offsets,
                can_backtrack: path_item.can_backtrack,
            })
            .collect(),
        rolling_stock_loading_gauge: pathfinding_input.rolling_stock_loading_gauge,
        rolling_stock_is_thermal: pathfinding_input.rolling_stock_is_thermal,
        rolling_stock_supported_electrifications: pathfinding_input
            .rolling_stock_supported_electrifications
            .clone(),
        rolling_stock_supported_signaling_systems: pathfinding_input
            .rolling_stock_supported_signaling_systems
            .clone(),
        rolling_stock_maximum_speed: pathfinding_input.rolling_stock_maximum_speed,
        rolling_stock_length: pathfinding_input.rolling_stock_length,
        speed_limit_tag: pathfinding_input.speed_limit_tag.clone(),
        stops_at_end_of_block: pathfinding_input.stops_at_end_of_block,
        allowed_track_sections: pathfinding_input.allowed_track_sections.clone(),
        forced_op_stops: pathfinding_input.forced_op_stops.clone(),
    })
}

#[derive(Debug, Clone)]
pub struct TrainScheduleWithConsist<T: TrainScheduleLike> {
    pub train_schedule: T,
    pub consist: PhysicsConsistParameters,
}

/// Compute a path given a batch of trainschedule and an infrastructure.
#[expect(deprecated, reason = "ViewError migration is ongoing")]
pub async fn pathfinding_from_train_batch<T: TrainScheduleLike>(
    conn: DbConnection,
    valkey: &mut cache::Connection,
    core: CoreClient,
    infra: &Infra,
    train_schedules_with_consists: &[TrainScheduleWithConsist<T>],
    app_version: Option<&str>,
) -> Result<Vec<Arc<PathfindingResult>>> {
    let initial_value = Arc::new(PathfindingResult::Failure(
        PathfindingFailure::PathfindingInputError(PathfindingInputError::NotEnoughPathItems),
    ));
    let mut results = vec![initial_value; train_schedules_with_consists.len()];

    let mut to_compute = vec![];
    let mut to_compute_index = vec![];
    for (
        index,
        TrainScheduleWithConsist {
            train_schedule,
            consist,
        },
    ) in train_schedules_with_consists.iter().enumerate()
    {
        // Create the path input
        let path_input = PathfindingInput::from(consist, train_schedule);
        to_compute.push(path_input);
        to_compute_index.push(index);
    }

    for (index, res) in
        pathfinding_blocks_batch(conn, valkey, core, infra, &to_compute, app_version)
            .await?
            .into_iter()
            .enumerate()
    {
        results[to_compute_index[index]] = res;
    }
    Ok(results)
}

#[cfg(test)]
pub mod tests {
    use std::collections::BTreeSet;
    use std::collections::HashSet;

    use axum::http::StatusCode;
    use core_client::mocking::MockingClient;
    use core_client::pathfinding::InvalidPathItem;
    use core_client::pathfinding::PathfindingInputError;
    use core_client::pathfinding::TrainPath;
    use pretty_assertions::assert_eq;
    use schemas::rolling_stock::LoadingGaugeType;
    use schemas::rolling_stock::SupportedSignalingSystemVariant;
    use schemas::train_schedule::OperationalPointPartReference;
    use schemas::train_schedule::OperationalPointReference;
    use schemas::train_schedule::PathItemLocation;

    use crate::fixtures::create_small_infra;
    use crate::views::path::pathfinding::PathfindingFailure;
    use crate::views::path::pathfinding::PathfindingInput;
    use crate::views::path::pathfinding::PathfindingItem;
    use crate::views::path::pathfinding::PathfindingResult;
    use crate::views::test_app;

    fn pathfinding_input(path_items: Vec<PathfindingItem>) -> PathfindingInput {
        PathfindingInput {
            rolling_stock_loading_gauge: LoadingGaugeType::G1,
            rolling_stock_is_thermal: true,
            rolling_stock_supported_electrifications: BTreeSet::new(),
            rolling_stock_supported_signaling_systems: HashSet::from([
                SupportedSignalingSystemVariant::BAL,
                SupportedSignalingSystemVariant::BAPR,
            ]),
            rolling_stock_maximum_speed: 22.0.into(),
            rolling_stock_length: 26_000,
            speed_limit_tag: None,
            stops_at_end_of_block: None,
            allowed_track_sections: BTreeSet::new(),
            forced_op_stops: HashSet::new(),
            path_items,
        }
    }

    fn pathfinding_result(length: u64) -> PathfindingResult {
        PathfindingResult::Success(core_client::pathfinding::PathfindingResult {
            path: TrainPath {
                blocks: vec![],
                routes: vec![],
                track_section_ranges: vec![],
            },
            length,
            path_item_positions: vec![],
            backtrack_path_items: Some(vec![]),
        })
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn pathfinding_fails_when_core_responds_with_zero_length_path() {
        let mut core = MockingClient::new();
        core.stub("/pathfinding/blocks")
            .response(StatusCode::OK)
            .json(pathfinding_result(0))
            .finish();
        let app = test_app!().skip_authz().core_client(core.into()).build();
        let db_pool = app.db_pool();
        let small_infra = create_small_infra(&mut db_pool.get_ok()).await;
        let path_items = vec![
            PathfindingItem {
                location: PathItemLocation::OperationalPointPartReference(
                    OperationalPointPartReference {
                        operational_point: OperationalPointReference::Domestic {
                            country_code: "FR".into(),
                            main_code: "WS".into(),
                            secondary_code: Some("BV".into()),
                        },
                        local_track_name: None,
                    },
                ),
                can_backtrack: false,
            },
            PathfindingItem {
                location: PathItemLocation::OperationalPointPartReference(
                    OperationalPointPartReference {
                        operational_point: OperationalPointReference::Domestic {
                            country_code: "FR".into(),
                            main_code: "WS".into(),
                            secondary_code: Some("BV".into()),
                        },
                        local_track_name: None,
                    },
                ),
                can_backtrack: false,
            },
        ];

        let pathfinding_result: PathfindingResult = app
            .post(format!("/infra/{}/pathfinding/blocks", small_infra.id).as_str())
            .json(&pathfinding_input(path_items))
            .await
            .assert_status_ok()
            .json();
        assert_eq!(
            pathfinding_result,
            PathfindingResult::Failure(PathfindingFailure::PathfindingInputError(
                PathfindingInputError::ZeroLengthPath,
            ))
        );
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn pathfinding_with_invalid_path_items_returns_invalid_path_items() {
        let app = test_app!().skip_authz().build();
        let db_pool = app.db_pool();
        let small_infra = create_small_infra(&mut db_pool.get_ok()).await;
        let path_items = vec![
            PathfindingItem {
                location: PathItemLocation::OperationalPointPartReference(
                    OperationalPointPartReference {
                        operational_point: OperationalPointReference::Domestic {
                            country_code: "FR".into(),
                            main_code: "WS".into(),
                            secondary_code: Some("BV".into()),
                        },
                        local_track_name: None,
                    },
                ),
                can_backtrack: false,
            },
            PathfindingItem {
                location: PathItemLocation::OperationalPointPartReference(
                    OperationalPointPartReference {
                        operational_point: OperationalPointReference::Domestic {
                            country_code: "FR".into(),
                            main_code: "NO_MAIN_CODE".into(),
                            secondary_code: None,
                        },
                        local_track_name: None,
                    },
                ),
                can_backtrack: false,
            },
            PathfindingItem {
                location: PathItemLocation::OperationalPointPartReference(
                    OperationalPointPartReference {
                        operational_point: OperationalPointReference::Domestic {
                            country_code: "FR".into(),
                            main_code: "SWS".into(),
                            secondary_code: Some("BV".into()),
                        },
                        local_track_name: None,
                    },
                ),
                can_backtrack: false,
            },
            PathfindingItem {
                location: PathItemLocation::OperationalPointPartReference(
                    OperationalPointPartReference {
                        operational_point: OperationalPointReference::Domestic {
                            country_code: "NO_COUNTRY_CODE".into(),
                            main_code: "WS".into(),
                            secondary_code: Some("BV".into()),
                        },
                        local_track_name: None,
                    },
                ),
                can_backtrack: false,
            },
            PathfindingItem {
                location: PathItemLocation::OperationalPointPartReference(
                    OperationalPointPartReference {
                        operational_point: OperationalPointReference::Domestic {
                            country_code: "FR".into(),
                            main_code: "WS".into(),
                            secondary_code: Some("NO_SECONDARY_CODE".into()),
                        },
                        local_track_name: None,
                    },
                ),
                can_backtrack: false,
            },
        ];

        let pathfinding_result: PathfindingResult = app
            .post(format!("/infra/{}/pathfinding/blocks", small_infra.id).as_str())
            .json(&pathfinding_input(path_items))
            .await
            .assert_status_ok()
            .json();
        assert_eq!(
            pathfinding_result,
            PathfindingResult::Failure(PathfindingFailure::PathfindingInputError(
                PathfindingInputError::InvalidPathItems {
                    items: vec![
                        InvalidPathItem {
                            index: 1,
                            path_item: PathItemLocation::OperationalPointPartReference(
                                OperationalPointPartReference {
                                    operational_point: OperationalPointReference::Domestic {
                                        country_code: "FR".into(),
                                        main_code: "NO_MAIN_CODE".into(),
                                        secondary_code: None
                                    },
                                    local_track_name: None,
                                }
                            )
                        },
                        InvalidPathItem {
                            index: 3,
                            path_item: PathItemLocation::OperationalPointPartReference(
                                OperationalPointPartReference {
                                    operational_point: OperationalPointReference::Domestic {
                                        country_code: "NO_COUNTRY_CODE".into(),
                                        main_code: "WS".into(),
                                        secondary_code: Some("BV".into())
                                    },
                                    local_track_name: None,
                                }
                            )
                        },
                        InvalidPathItem {
                            index: 4,
                            path_item: PathItemLocation::OperationalPointPartReference(
                                OperationalPointPartReference {
                                    operational_point: OperationalPointReference::Domestic {
                                        country_code: "FR".into(),
                                        main_code: "WS".into(),
                                        secondary_code: Some("NO_SECONDARY_CODE".into())
                                    },
                                    local_track_name: None,
                                }
                            )
                        }
                    ]
                }
            ))
        );
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn pathfinding_with_invalid_path_items_due_to_local_track_name() {
        let app = test_app!().skip_authz().build();
        let db_pool = app.db_pool();
        let small_infra = create_small_infra(&mut db_pool.get_ok()).await;
        let path_items = vec![
            PathfindingItem {
                location: PathItemLocation::OperationalPointPartReference(
                    OperationalPointPartReference {
                        operational_point: OperationalPointReference::Uic {
                            uic: 8733,
                            secondary_code: Some("BV".into()),
                        },
                        local_track_name: Some("V2".into()),
                    },
                ),
                can_backtrack: false,
            },
            PathfindingItem {
                location: PathItemLocation::OperationalPointPartReference(
                    OperationalPointPartReference {
                        operational_point: OperationalPointReference::Uic {
                            uic: 8788,
                            secondary_code: Some("BV".into()),
                        },
                        local_track_name: Some("V_INVALID".into()),
                    },
                ),
                can_backtrack: false,
            },
            PathfindingItem {
                location: PathItemLocation::OperationalPointPartReference(
                    OperationalPointPartReference {
                        operational_point: OperationalPointReference::Uic {
                            uic: 8733,
                            secondary_code: Some("NO_SECONDARY_CODE".into()),
                        },
                        local_track_name: Some("V2".into()),
                    },
                ),
                can_backtrack: false,
            },
        ];

        let pathfinding_result: PathfindingResult = app
            .post(format!("/infra/{}/pathfinding/blocks", small_infra.id).as_str())
            .json(&pathfinding_input(path_items))
            .await
            .assert_status_ok()
            .json();
        assert_eq!(
            pathfinding_result,
            PathfindingResult::Failure(PathfindingFailure::PathfindingInputError(
                PathfindingInputError::InvalidPathItems {
                    items: vec![
                        InvalidPathItem {
                            index: 1,
                            path_item: PathItemLocation::OperationalPointPartReference(
                                OperationalPointPartReference {
                                    operational_point: OperationalPointReference::Uic {
                                        uic: 8788,
                                        secondary_code: Some("BV".into())
                                    },
                                    local_track_name: Some("V_INVALID".into()),
                                }
                            )
                        },
                        InvalidPathItem {
                            index: 2,
                            path_item: PathItemLocation::OperationalPointPartReference(
                                OperationalPointPartReference {
                                    operational_point: OperationalPointReference::Uic {
                                        uic: 8733,
                                        secondary_code: Some("NO_SECONDARY_CODE".into()),
                                    },
                                    local_track_name: Some("V2".into()),
                                }
                            )
                        }
                    ]
                }
            ))
        );
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn pathfinding_with_valid_path_items_returns_successful_result() {
        let mut core = MockingClient::new();
        core.stub("/pathfinding/blocks")
            .response(StatusCode::OK)
            .json(pathfinding_result(1))
            .finish();
        let app = test_app!().skip_authz().core_client(core.into()).build();
        let db_pool = app.db_pool();
        let small_infra = create_small_infra(&mut db_pool.get_ok()).await;
        let path_items = vec![
            PathfindingItem {
                location: PathItemLocation::OperationalPointPartReference(
                    OperationalPointPartReference {
                        operational_point: OperationalPointReference::Domestic {
                            country_code: "FR".into(),
                            main_code: "WS".into(),
                            secondary_code: Some("BV".into()),
                        },
                        local_track_name: None,
                    },
                ),
                can_backtrack: false,
            },
            PathfindingItem {
                location: PathItemLocation::OperationalPointPartReference(
                    OperationalPointPartReference {
                        operational_point: OperationalPointReference::Domestic {
                            country_code: "FR".into(),
                            main_code: "SWS".into(),
                            secondary_code: Some("BV".into()),
                        },
                        local_track_name: None,
                    },
                ),
                can_backtrack: false,
            },
        ];

        let pathfinding_res: PathfindingResult = app
            .post(format!("/infra/{}/pathfinding/blocks", small_infra.id).as_str())
            .json(&pathfinding_input(path_items))
            .await
            .assert_status_ok()
            .json();
        assert_eq!(pathfinding_res, pathfinding_result(1));
    }
}
