pub(crate) mod metadata;
pub(crate) mod request;

use crate::AppState;
use crate::authentication;
#[expect(deprecated, reason = "ViewError migration is ongoing")]
use crate::error::InternalError;
#[expect(deprecated, reason = "ViewError migration is ongoing")]
use crate::error::Result;
use crate::views::AuthorizationError;
use crate::views::authz::retrieve_user_groups;
use crate::views::path::pathfinding::PathfindingResult as ViewPathfindingResult;
use crate::views::path::pathfinding::TrainScheduleWithConsist;
use crate::views::timetable::PhysicsConsistParameters;
use crate::views::timetable::simulation;
use crate::views::timetable::simulation::SimulationResponseSuccess;
use crate::views::timetable::simulation::consist_train_simulation_batch;
use authz;
use authz::RollingStockPrivilege;
use authz::v2;
use authz::v2::Authorizer as _;
use authz::v2::Protected;
use axum::Extension;
use axum::extract::Json;
use axum::extract::Path;
use axum::extract::Query;
use axum::extract::State;
use axum::http::HeaderMap;
use axum::http::HeaderValue;
use axum_streams::StreamBodyAs;
use common::geometry::GeoJsonPoint;
use core_client::AsCoreStreaming as _;
use core_client::CoreClient;
use core_client::Headers;
use core_client::Progress;
use core_client::pathfinding::InvalidPathItem;
use core_client::pathfinding::PathfindingResult;
use core_client::stdcm::ConflictingWorkSchedule;
use core_client::stdcm::ConsistConfiguration;
use core_client::stdcm::ConsistSchedule;
use core_client::stdcm::LastReachedOperationalPoint;
use core_client::stdcm::Request as StdcmRequest;
use core_client::stdcm::UndirectedTrackRange;
use database::DbConnection;
use database::DbConnectionPool;
use editoast_derive::EditoastError;
use futures::Stream;
use futures::StreamExt as _;
use futures::stream;
use geos::geojson::Geometry;
use geos::geojson::Value;
use itertools::Itertools as _;
use jiff::SignedDuration;
use jiff::Timestamp;
use metadata::ConsistPreprocessing;
use metadata::StdcmMetadata;
use models::Infra;
use models::WorkSchedule;
use models::prelude::*;
use models::rolling_stock::RollingStock;
use models::timetable::Timetable;
use request::Request;
use request::convert_steps;
use schemas::infra::OperationalPoint;
use schemas::primitives::PositiveDuration;
use schemas::rolling_stock::RollingResistancePerWeight;
use schemas::rolling_stock::RollingResistanceRaw;
use schemas::train_schedule::MarginValue;
use schemas::train_schedule::Margins;
use schemas::train_schedule::ReceptionSignal;
use schemas::train_schedule::ScheduleItem;
use schemas::train_schedule::TrainOccurrence;
use serde::Deserialize;
use serde::Serialize;
use std::collections::HashMap;
use std::collections::HashSet;
use std::sync::Arc;
use thiserror::Error;
use tokio::sync::mpsc;
use tracing::Instrument as _;
use unit_system::units::millisecond;
use utoipa::IntoParams;
use utoipa::ToSchema;

/// Represents the last reached operational point in a partial pathfinding result
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, ToSchema)]
pub struct StdcmLastReachedOperationalPoint {
    #[schema(value_type = GeoJsonPoint)]
    pub geographic: Geometry,
    pub arrival_time: jiff::Timestamp,
    pub operational_point: OperationalPoint,
}

/// Represents one conflicting work schedule in a partial pathfinding result
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, ToSchema)]
pub struct StdcmConflictingWorkSchedule {
    pub start_date_time: jiff::Timestamp,
    pub end_date_time: jiff::Timestamp,
    pub last_op: OperationalPoint,
}

#[editoast_derive::title_variants]
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, ToSchema)]
#[serde(tag = "status", rename_all = "snake_case")]
pub(in crate::views) enum StdcmResponse {
    Success {
        simulation: SimulationResponseSuccess,
        pathfinding_result: PathfindingResult,
        departure_time: jiff::Timestamp,
    },
    PathNotFound {
        most_blocking_work_schedules: Vec<StdcmConflictingWorkSchedule>,
        nearest_to_destination_work_schedules: Vec<StdcmConflictingWorkSchedule>,
        partial_pathfinding_result: Option<core_client::pathfinding::PathfindingResult>,
        last_reached_operational_point: Option<StdcmLastReachedOperationalPoint>,
    },
    PreprocessingSimulationError {
        error: simulation::Response,
    },
    InternalError {
        #[expect(deprecated, reason = "ViewError migration is ongoing")]
        error: InternalError,
    },
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, ToSchema)]
struct StdcmProgressionEvent {
    #[schema(value_type = common::geometry::GeoJsonPoint)]
    point: Geometry,
    best_travel_time: u64,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, ToSchema)]
#[serde(tag = "event", rename_all = "snake_case", content = "data")]
enum StdcmProgression {
    Ongoing(StdcmProgressionEvent),
    Completed(Box<StdcmResponse>),
}

#[derive(Debug, Error, EditoastError, Serialize, derive_more::From)]
#[editoast_error(base_id = "stdcm")]
enum StdcmError {
    #[error("Infrastructure {infra_id} does not exist")]
    InfraNotFound { infra_id: i64 },
    #[error("Timetable {timetable_id} does not exist")]
    #[editoast_error(status = 404)]
    TimetableNotFound { timetable_id: i64 },
    #[error("{:?} rolling stock(s) could not be found", .ids)]
    #[editoast_error(status = 404)]
    BatchRollingStockNotFound { ids: HashSet<i64> },
    #[error("Towed rolling stock {towed_rolling_stock_id} does not exist")]
    TowedRollingStockNotFound { towed_rolling_stock_id: i64 },
    #[error("Train simulation fail")]
    TrainSimulationFail,
    #[error("Path items are invalid")]
    InvalidPathItems { items: Vec<InvalidPathItem> },
    #[error(
        "Invalid consist mass {provided_consist_mass}: it should be greater than {expected_min}"
    )]
    InvalidConsistMass {
        provided_consist_mass: f64,
        expected_min: f64,
    },
    #[error(
        "Invalid consist length {provided_consist_length}: it should be greater than {expected_min}"
    )]
    InvalidConsistLength {
        provided_consist_length: f64,
        expected_min: f64,
    },
    #[error(
        "Invalid consist max speed {provided_consist_max_speed}: it should be positive and lower than {expected_max}"
    )]
    InvalidConsistMaxSpeed {
        provided_consist_max_speed: f64,
        expected_max: f64,
    },
    #[error(transparent)]
    #[editoast_error(forward)]
    #[serde(skip)]
    Authorization(AuthorizationError),
    #[error(transparent)]
    #[from(forward)]
    #[serde(skip)]
    Database(models::Error),
}

#[derive(Debug, Default, Clone, Serialize, Deserialize, IntoParams, ToSchema)]
#[into_params(parameter_in = Query)]
pub(in crate::views) struct StdcmQueryParams {
    /// The infra id
    #[param(required = true)]
    infra: i64,
}

fn is_fallback_request(headers: &HeaderMap) -> bool {
    headers
        .get("x-osrd-stdcm-fallback")
        .is_some_and(|value| value == "true")
}

pub(in crate::views) struct StdcmProgressionStream {
    body: StreamBodyAs<'static>,
}

impl StdcmProgressionStream {
    fn new(stream: impl Stream<Item = StdcmProgression> + Send + 'static) -> Self {
        Self {
            body: StreamBodyAs::json_nl(stream),
        }
    }
}

impl axum::response::IntoResponse for StdcmProgressionStream {
    fn into_response(self) -> axum::response::Response {
        let headers = [
            // Set `Content-Encoding` header to `identity` to not compress the payloads
            // This made the lmr live search progress display very laggy because the compression
            // layer compresses 8KB at a time which we do not wish to wait for (8KB of core intermediate
            // payloads is about 50 of them which is a lot to wait for)
            (
                axum::http::header::CONTENT_ENCODING,
                HeaderValue::from_static("identity"),
            ),
        ];
        (headers, self.body).into_response()
    }
}

/// This function computes a STDCM and returns the result.
///
/// It first checks user authorization, then retrieves timetable, infrastructure,
/// train schedules, and rolling stock data, and runs train simulations.
/// The result contains the simulation output based on the train schedules
/// and infrastructure provided.
#[tracing::instrument(
    target = "editoast::timetable",
    name = "stdcm",
    skip_all,
    err,
    fields(
        timetable_id = id,
        infra_id = query.infra,
        path_found = tracing::field::Empty,
        is_fallback = is_fallback_request(&headers),
        user.groups = tracing::field::Empty,
    )
)]
#[editoast_derive::route(authz::Role::Stdcm)]
#[utoipa::path(
    post, path = "",
    tag = "stdcm",
    request_body = inline(Request),
    params(
        ("id" = i64, Path, description = "timetable_id"),
        StdcmQueryParams,
        ("x-osrd-stdcm-fallback" = Option<bool>, Header, nullable = false, description = "Whether this request is a fallback, sent after an initial request failed to find a path"),
    ),
    responses(
        (status = 200, body = inline(StdcmProgression), description = "The simulation result"),
    )
)]
#[expect(
    clippy::too_many_arguments,
    reason = "by design of the function: 1 to 1 mapping of the API"
)]
#[expect(deprecated, reason = "ViewError migration is ongoing")]
pub(in crate::views) async fn stdcm(
    State(AppState {
        config,
        db_pool,
        valkey_client,
        openfga,
        s3_client,
        ..
    }): State<AppState>,
    Extension(authn_state): Extension<authentication::State>,
    Extension(user): Extension<Option<models::User>>,
    Extension(core_client): Extension<CoreClient>,
    Path(id): Path<i64>,
    Query(query): Query<StdcmQueryParams>,
    headers: HeaderMap,
    Json(request): Json<Request>,
) -> Result<StdcmProgressionStream> {
    let request_time = Timestamp::now();
    let consist_schedule_values = &request.consist_schedule.values;
    if authn_state.user().is_some() {
        let authorizer = authn_state.authorizer(&openfga);
        let checks = consist_schedule_values.iter().map(|consist| {
            v2::rolling_stock_privilege_check(
                authz::RollingStock(consist.rolling_stock_id),
                RollingStockPrivilege::CanRead,
            )
        });
        let protected = Protected::from_iter(checks);
        authz::v2::Access::access(authorizer.authorize(protected).await?)
            .await?
            .map_err(|_| StdcmError::Authorization(AuthorizationError::Forbidden))?;
    }

    let mut conn = db_pool.get().await?;

    let user_groups: Vec<String> = match authn_state.user() {
        Some(authz_user) => retrieve_user_groups(authz_user, &authn_state, &openfga, &mut conn)
            .await?
            .into_iter()
            .map(|group| group.name)
            .collect(),
        None => vec![],
    };
    tracing::Span::current().record("user.groups", tracing::field::debug(&user_groups));

    let timetable_id = id;
    let infra_id = query.infra;
    // Default 12h value when the simulation fails
    const DEFAULT_VALUE_FAILED_SIMULATION: u64 = 12 * 3_600_000;

    // 1. Get Infra
    let infra = Infra::retrieve_or_fail(conn.clone(), infra_id, || StdcmError::InfraNotFound {
        infra_id,
    })
    .await?;

    v2::infra_privilege_check(
        authz::Infra(infra_id),
        authz::InfraPrivilege::CanRestrictedRead,
    )
    .run::<AuthorizationError, _>(&authn_state.authorizer(&openfga))
    .await?;

    // 2. Get Timetable / Work schedules
    Timetable::exists_or_fail(&mut conn, timetable_id, || StdcmError::TimetableNotFound {
        timetable_id,
    })
    .await?;
    let work_schedules = request.get_work_schedules(&mut conn).await?;

    // 3. Get RollingStock
    let rolling_stock_ids: Vec<i64> = consist_schedule_values
        .iter()
        .map(|consist_config| consist_config.rolling_stock_id)
        .collect();

    let rolling_stocks_models: Vec<RollingStock> = RollingStock::retrieve_batch_or_fail(
        &mut conn.clone(),
        rolling_stock_ids.clone(),
        |missing| StdcmError::BatchRollingStockNotFound { ids: missing },
    )
    .await?;

    let rolling_stocks_models: Vec<RollingStock> = rolling_stock_ids
        .iter()
        .map(|id| {
            rolling_stocks_models
                .iter()
                .find(|rs| rs.id == *id)
                .cloned()
                .unwrap()
        })
        .collect();

    let rolling_stocks: Vec<schemas::RollingStock<RollingResistancePerWeight>> =
        rolling_stocks_models.into_iter().map(Into::into).collect();
    let rolling_stocks: Vec<_> = rolling_stocks
        .into_iter()
        .map(schemas::RollingStock::<RollingResistanceRaw>::from)
        .collect();

    let mut physics_consists_parameters = vec![];
    for (consist, rolling_stock) in
        itertools::izip!(&request.consist_schedule.values, rolling_stocks)
    {
        let towed_rolling_stock = consist
            .get_towed_rolling_stock(&mut conn)
            .await?
            .map(From::from);

        consist.validate_consist(&rolling_stock, towed_rolling_stock.as_ref())?;
        physics_consists_parameters.push(PhysicsConsistParameters {
            max_speed: consist.max_speed,
            total_length: consist.total_length,
            total_mass: consist.total_mass,
            speed_limit_tag: consist.speed_limit_tag.clone(),
            loading_gauge_type: consist.loading_gauge_type,
            towed_rolling_stock,
            traction_engine: rolling_stock,
        });
    }

    // 4. Compute the earliest start time and maximum departure delay
    let virtual_train_runs = VirtualTrainRun::simulate_consists_sequence(
        db_pool.clone(),
        valkey_client.clone(),
        core_client.clone(),
        config.app_version.as_deref(),
        &request,
        &infra,
        &physics_consists_parameters,
    )
    .await?;

    let preprocessing_metadata: Vec<_> = virtual_train_runs
        .iter()
        .map(ConsistPreprocessing::from)
        .collect();

    let (mut pathfinding_failures, runs): (Vec<_>, Vec<_>) =
        virtual_train_runs.into_iter().partition(|run| {
            matches!(
                run.simulation,
                simulation::Response::PathfindingFailed { .. }
            )
        });
    let total_simulation_run_time = runs
        .iter()
        .map(|run| run.simulation.simulation_run_time())
        .sum::<Option<_>>()
        .unwrap_or(DEFAULT_VALUE_FAILED_SIMULATION);

    let earliest_departure_time = request.get_earliest_departure_time(total_simulation_run_time);
    let latest_simulation_end = request.get_latest_simulation_end(total_simulation_run_time);
    let maximum_departure_delay = request.get_maximum_departure_delay(total_simulation_run_time);
    let maximum_run_time = request.get_maximum_run_time(total_simulation_run_time);
    if let Some(s3) = s3_client {
        let metadata = StdcmMetadata {
            request_time,
            app_version: config.app_version.clone(),
            user_name: user.map(|user| user.name),
            user_groups,
            roles: authn_state.roles().to_vec(),
            infra_id,
            timetable_id,
            is_fallback: is_fallback_request(&headers),
            steps: request.steps.clone(),
            preprocessing: preprocessing_metadata,
            earliest_departure_time,
            maximum_departure_delay,
            maximum_run_time,
            consist_schedule: request.consist_schedule.clone(),
            rolling_stock_names: physics_consists_parameters
                .iter()
                .map(|consist| consist.traction_engine.name.clone())
                .collect(),
        };
        tokio::spawn(async move { metadata.save(&s3).await }.in_current_span());
    }

    if let Some(failure) = pathfinding_failures.pop() {
        let payload =
            StdcmProgression::Completed(Box::new(StdcmResponse::PreprocessingSimulationError {
                error: failure.simulation,
            }));
        return Ok(StdcmProgressionStream::new(stream::once(async { payload })));
    }

    let stdcm_consist_schedule_values = physics_consists_parameters
        .iter()
        .map(|physics_consist_param| ConsistConfiguration {
            loading_gauge_type: physics_consist_param
                .loading_gauge_type
                .unwrap_or(physics_consist_param.traction_engine.loading_gauge),
            supported_signaling_systems: physics_consist_param
                .traction_engine
                .supported_signaling_systems(),
            speed_limit_tag: physics_consist_param.speed_limit_tag.clone(),
            physics_consist: physics_consist_param.clone().into(),
        })
        .collect_vec();

    // 5. Build STDCM request
    let stdcm_request = StdcmRequest {
        infra: infra.id,
        expected_version: infra.version,
        timetable_id,
        allowed_track_sections: request.allowed_track_sections.clone(),
        forced_op_stops: request.forced_op_stops.clone(),
        consist_schedule: ConsistSchedule {
            boundaries: request.consist_schedule.boundaries.clone(),
            values: stdcm_consist_schedule_values,
        },
        temporary_speed_limits: request
            .get_temporary_speed_limits(&mut conn, total_simulation_run_time)
            .await?,
        comfort: request.comfort,
        path_items: request.get_stdcm_path_items(conn.clone(), infra_id).await?,
        start_time: earliest_departure_time,
        maximum_departure_delay,
        maximum_run_time,
        time_gap_before: request.time_gap_before,
        time_gap_after: request.time_gap_after,
        margin: request.margin,
        time_step: Some(2000),
        // TODO: filter editoast work schedules according to time window and save as variable to be used later on in step 6
        work_schedules: work_schedules
            .iter()
            .filter_map(|ws| {
                as_core_work_schedule(
                    ws,
                    earliest_departure_time.into(),
                    latest_simulation_end.into(),
                )
            })
            .collect(),
    };

    let (response_tx, response_rx) = mpsc::unbounded_channel();
    let stdcm_task = async move {
        let stdcm_stream = stdcm_request.fetch(&core_client, Headers::default()).await;

        match stdcm_stream {
            Err(error) => response_tx
                .send(StdcmProgression::Completed(Box::new(
                    StdcmResponse::InternalError {
                        error: error.into(),
                    },
                )))
                .expect("the receiver should not be dropped"),
            Ok(stream) => {
                stream
                    .fold(
                        (response_tx, infra, conn, work_schedules),
                        async |(tx, infra, mut conn, work_schedules), event| {
                            let api_event = match event {
                                Ok(Progress::Event(core_client::stdcm::UpdateEvent {
                                    point,
                                    best_travel_time,
                                })) => StdcmProgression::Ongoing(StdcmProgressionEvent {
                                    point: Geometry::new(Value::Point(vec![point.lon, point.lat])),
                                    best_travel_time,
                                }),
                                Ok(Progress::Final(core_client::stdcm::FinalEvent { result })) => {
                                    match result {
                                        core_client::stdcm::Response::Success {
                                            simulation,
                                            path,
                                            departure_time,
                                        } => {
                                            tracing::Span::current().record("path_found", true);
                                            StdcmProgression::Completed(Box::new(
                                                StdcmResponse::Success {
                                                    simulation: simulation.into(),
                                                    pathfinding_result: path,
                                                    departure_time,
                                                },
                                            ))
                                        }
                                        core_client::stdcm::Response::PathNotFound {
                                            most_blocking_work_schedules,
                                            nearest_to_destination_work_schedules,
                                            partial_path,
                                            last_reached_operational_point,
                                        } => {
                                            tracing::Span::current().record("path_found", false);
                                            let last_reached_operational_point =
                                                match last_reached_operational_point {
                                                    Some(last_reached_op) => {
                                                        let op = fetch_operational_point(
                                                            &infra,
                                                            &mut conn,
                                                            &last_reached_op.id,
                                                        )
                                                        .await;
                                                        Some(
                                                            as_stdcm_last_reached_operational_point(
                                                                last_reached_op,
                                                                op,
                                                            ),
                                                        )
                                                    }
                                                    None => None,
                                                };

                                            let ws_map: HashMap<_, _> = work_schedules
                                                .iter()
                                                .map(|ws| (ws.obj_id.as_str(), ws))
                                                .collect();
                                            let stdcm_most_blocking_work_schedules =
                                                enrich_conflicting_work_schedules(
                                                    most_blocking_work_schedules,
                                                    &ws_map,
                                                    &infra,
                                                    &mut conn,
                                                )
                                                .await;
                                            let stdcm_nearest_to_destination_work_schedules =
                                                enrich_conflicting_work_schedules(
                                                    nearest_to_destination_work_schedules,
                                                    &ws_map,
                                                    &infra,
                                                    &mut conn,
                                                )
                                                .await;

                                            StdcmProgression::Completed(Box::new(
                                                StdcmResponse::PathNotFound {
                                                    most_blocking_work_schedules:
                                                        stdcm_most_blocking_work_schedules,
                                                    nearest_to_destination_work_schedules:
                                                        stdcm_nearest_to_destination_work_schedules,
                                                    partial_pathfinding_result: partial_path,
                                                    last_reached_operational_point,
                                                },
                                            ))
                                        }
                                    }
                                }
                                Err(error) => StdcmProgression::Completed(Box::new(
                                    StdcmResponse::InternalError {
                                        error: error.into(),
                                    },
                                )),
                            };
                            tx.send(api_event)
                                .expect("the receiver should not be dropped");
                            (tx, infra, conn, work_schedules)
                        },
                    )
                    .await;
            }
        }
    };
    tokio::spawn(stdcm_task.in_current_span());

    Ok(StdcmProgressionStream::new(
        tokio_stream::wrappers::UnboundedReceiverStream::new(response_rx),
    ))
}

async fn fetch_operational_point(
    infra: &Infra,
    conn: &mut DbConnection,
    op_id: &str,
) -> OperationalPoint {
    infra
        .get_objects(
            conn,
            schemas::primitives::ObjectType::OperationalPoint,
            &vec![op_id.to_owned()],
        )
        .await
        .ok()
        .and_then(|objs| objs.into_iter().next())
        .and_then(|obj| serde_json::from_value(obj.railjson).ok())
         .expect("the operational point ID should exist since it has been sent to `core`, and returned back")
}

async fn enrich_conflicting_work_schedules(
    conflicting_work_schedules: Vec<ConflictingWorkSchedule>,
    work_schedule_map: &HashMap<&str, &WorkSchedule>,
    infra: &Infra,
    conn: &mut DbConnection,
) -> Vec<StdcmConflictingWorkSchedule> {
    let mut enriched = Vec::with_capacity(conflicting_work_schedules.len());
    for ConflictingWorkSchedule { id, last_op_id } in conflicting_work_schedules {
        let ws = work_schedule_map.get(id.as_str()).expect(
            "the work schedule ID should exist since it has been sent to `core`, and returned back",
        );
        let op: OperationalPoint = fetch_operational_point(infra, conn, &last_op_id).await;
        enriched.push(StdcmConflictingWorkSchedule {
            start_date_time: ws.start_date_time.into(),
            end_date_time: ws.end_date_time.into(),
            last_op: op,
        });
    }
    enriched
}

struct VirtualTrainRun {
    simulation: simulation::Response,
    path_length: Option<u64>,
}

impl VirtualTrainRun {
    // TODO: `too_many_arguments` can probably be removed (but might need some refacto)
    #[expect(deprecated, reason = "ViewError migration is ongoing")]
    async fn simulate_consists_sequence(
        db_pool: Arc<DbConnectionPool>,
        valkey_client: Arc<cache::Client>,
        core_client: CoreClient,
        app_version: Option<&str>,
        stdcm_request: &Request,
        infra: &Infra,
        consists_parameters: &[PhysicsConsistParameters],
    ) -> Result<Vec<Self>> {
        // Doesn't matter for now, but eventually it will affect tmp speed limits
        let approx_start_time = stdcm_request.get_earliest_step_time();
        let train_schedules_with_consists = itertools::chain!(
            std::iter::once(0),
            stdcm_request.consist_schedule.boundaries.clone(),
            std::iter::once(stdcm_request.steps.len() - 1)
        )
        .tuple_windows()
        .zip(consists_parameters)
        .map(|((start, end), consist)| {
            let path = convert_steps(&stdcm_request.steps[start..=end]);
            let train_occurrence = TrainOccurrence {
                train_name: "".to_string(),
                labels: vec![],
                rolling_stock_name: consist.traction_engine.name.clone(),
                start_time: millisecond::i64::new(approx_start_time.as_millisecond()),
                schedule: stdcm_request.steps[start..=end]
                    .iter()
                    .zip(&path)
                    .map(|(stdcm_step, path_item)| ScheduleItem {
                        at: path_item.key.clone(),
                        arrival: stdcm_step.timing_data.as_ref().map(|timing_data| {
                            PositiveDuration::try_from(
                                timing_data.arrival_time.duration_since(approx_start_time),
                            )
                            .unwrap()
                        }),
                        stop_for: stdcm_step.duration.map(|duration| {
                            PositiveDuration::try_from(SignedDuration::from_millis(duration as i64))
                                .unwrap()
                        }),
                        reception_signal: ReceptionSignal::Stop,
                        can_backtrack: stdcm_step.pathfinding_item.can_backtrack,
                        ..Default::default()
                    })
                    .collect::<Vec<ScheduleItem>>(),
                margins: build_single_margin(stdcm_request.margin),
                initial_speed: 0.0,
                comfort: stdcm_request.comfort,
                path,
                constraint_distribution: Default::default(),
                speed_limit_tag: consist
                    .speed_limit_tag
                    .clone()
                    .map(schemas::primitives::NonBlankString::from),
                power_restrictions: vec![],
                options: Default::default(),
                category: None,
            };
            TrainScheduleWithConsist {
                train_schedule: train_occurrence,
                consist: consist.clone(),
            }
        })
        .collect_vec();

        // Compute simulation of a train schedule
        let simulations: Vec<Self> = consist_train_simulation_batch(
            &mut db_pool.get().await?,
            valkey_client,
            core_client,
            infra,
            &train_schedules_with_consists,
            None,
            app_version,
        )
        .await?
        .into_iter()
        .map(|(simulation, pathfinding)| Self {
            simulation: Arc::unwrap_or_clone(simulation),
            path_length: match pathfinding.as_ref() {
                ViewPathfindingResult::Success(path) => Some(path.length),
                ViewPathfindingResult::Failure(_) => None,
            },
        })
        .collect();

        if simulations.len() != train_schedules_with_consists.len() {
            return Err(StdcmError::TrainSimulationFail.into());
        }

        Ok(simulations)
    }
}

/// Build a margins object with one margin value covering the entire range
fn build_single_margin(margin: Option<MarginValue>) -> Margins {
    match margin {
        None => Margins {
            boundaries: vec![],
            values: vec![],
        },
        Some(m) => Margins {
            boundaries: vec![],
            values: vec![m],
        },
    }
}

/// Convert a WorkSchedule to a core_client WorkSchedule
pub fn as_core_work_schedule(
    work_schedule: &WorkSchedule,
    earliest_departure_time: models::Timestamp,
    latest_simulation_end: models::Timestamp,
) -> Option<core_client::stdcm::WorkSchedule> {
    if work_schedule.end_date_time <= earliest_departure_time
        || work_schedule.start_date_time >= latest_simulation_end
    {
        return None;
    }

    Some(core_client::stdcm::WorkSchedule {
        obj_id: work_schedule.obj_id.clone(),
        start_time: jiff::Timestamp::from(work_schedule.start_date_time).as_millisecond() as u64,
        end_time: jiff::Timestamp::from(work_schedule.end_date_time).as_millisecond() as u64,
        track_ranges: work_schedule
            .track_ranges
            .iter()
            .map(|track| UndirectedTrackRange {
                track_section: track.track.to_string(),
                begin: (track.begin * 1000.0).round() as u64,
                end: (track.end * 1000.0).round() as u64,
            })
            .collect(),
    })
}

/// Convert core_client LastReachedOperationalPoint to StdcmLastReachedOperationalPoint
fn as_stdcm_last_reached_operational_point(
    lrop: LastReachedOperationalPoint,
    operational_point: OperationalPoint,
) -> StdcmLastReachedOperationalPoint {
    StdcmLastReachedOperationalPoint {
        geographic: Geometry::new(Value::Point(vec![
            lrop.coordinates.lon,
            lrop.coordinates.lat,
        ])),
        arrival_time: lrop.arrival_time,
        operational_point,
    }
}

#[cfg(test)]
mod tests {
    use approx::assert_relative_eq;
    use authz::InfraGrant;
    use authz::Role;
    use authz::RollingStockGrant;
    use axum::http::StatusCode;
    use core_client;
    use core_client::mocking::MockingClient;
    use core_client::pathfinding::TrainPath;
    use core_client::simulation::PhysicsConsist;
    use jiff::Timestamp;
    use pretty_assertions::assert_eq;
    use rstest::rstest;
    use schemas::fixtures::simple_rolling_stock;
    use schemas::fixtures::towed_rolling_stock;
    use schemas::infra::OperationalPointPart;
    use schemas::rolling_stock::LoadingGaugeType;
    use schemas::rolling_stock::RollingResistanceRaw;
    use schemas::train_schedule::Comfort;
    use schemas::train_schedule::OperationalPointPartReference;
    use schemas::train_schedule::OperationalPointReference;
    use schemas::train_schedule::PathItemLocation;
    use std::str::FromStr as _;
    use unit_system::units;
    use unit_system::units::*;
    use uuid::Uuid;

    #[expect(deprecated, reason = "ViewError migration is ongoing")]
    use crate::error::InternalError;
    use crate::fixtures::create_fast_rolling_stock;
    use crate::fixtures::create_rolling_stock_with_energy_sources;
    use crate::fixtures::create_small_infra;
    use crate::fixtures::create_timetable;
    use crate::fixtures::create_towed_rolling_stock;
    use crate::fixtures::create_work_schedules_fixture_set;
    use crate::views::path::pathfinding::PathfindingItem;
    use crate::views::path::pathfinding::PathfindingResult;
    use crate::views::test_app::TestRequestExt as _;
    use crate::views::test_app::TestResponseExt as _;
    use crate::views::test_app::test_app;
    use crate::views::timetable::stdcm::Request;
    use crate::views::timetable::stdcm::request::ConsistSchedule;
    use crate::views::timetable::stdcm::request::StdcmPathfindingItem;
    use crate::views::timetable::stdcm::request::StepTimingData;

    use super::*;

    fn get_stdcm_payload(
        work_schedule_group_id: Option<i64>,
        consist_schedule: ConsistSchedule,
    ) -> Request {
        Request {
            start_time: Some(
                Timestamp::from_str("2024-01-01T10:00:00Z").expect("Failed to parse datetime"),
            ),
            steps: vec![
                StdcmPathfindingItem {
                    duration: Some(0),
                    pathfinding_item: PathfindingItem {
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
                    timing_data: Some(StepTimingData {
                        arrival_time: Timestamp::from_str("2024-01-01T14:00:00Z")
                            .expect("Failed to parse datetime"),
                        arrival_time_tolerance_before: 0,
                        arrival_time_tolerance_after: 0,
                    }),
                },
                StdcmPathfindingItem {
                    duration: Some(0),
                    pathfinding_item: PathfindingItem {
                        location: PathItemLocation::OperationalPointPartReference(
                            OperationalPointPartReference {
                                operational_point: OperationalPointReference::Domestic {
                                    country_code: "FR".into(),
                                    main_code: "MWS".into(),
                                    secondary_code: Some("BV".into()),
                                },
                                local_track_name: None,
                            },
                        ),
                        can_backtrack: false,
                    },
                    timing_data: None,
                },
            ],
            electrical_profile_set_id: None,
            work_schedule_group_id,
            temporary_speed_limit_group_id: None,
            comfort: Comfort::Standard,
            maximum_departure_delay: None,
            maximum_run_time: None,
            time_gap_before: 35000,
            time_gap_after: 35000,
            margin: Some(MarginValue::MinPer100Km(4.5)),
            allowed_track_sections: HashSet::new(),
            consist_schedule,
            forced_op_stops: HashSet::new(),
        }
    }

    fn build_consist_config(
        rolling_stock_id: i64,
        total_mass: Option<f64>,
        total_length: Option<f64>,
        max_speed: Option<f64>,
        loading_gauge_type: Option<LoadingGaugeType>,
        towed_rolling_stock_id: Option<i64>,
    ) -> request::ConsistConfiguration {
        request::ConsistConfiguration {
            rolling_stock_id,
            towed_rolling_stock_id,
            total_mass: total_mass.map(kilogram::new),
            total_length: total_length.map(meter::new),
            max_speed: max_speed.map(kilometer_per_hour::new),
            speed_limit_tag: Some("AR120".to_string()),
            loading_gauge_type,
        }
    }

    fn build_single_consist(consist_config: request::ConsistConfiguration) -> ConsistSchedule {
        ConsistSchedule {
            boundaries: vec![],
            values: vec![consist_config],
        }
    }

    fn build_step(main_code: &str) -> StdcmPathfindingItem {
        StdcmPathfindingItem {
            duration: Some(0),
            pathfinding_item: PathfindingItem {
                location: PathItemLocation::OperationalPointPartReference(
                    OperationalPointPartReference {
                        operational_point: OperationalPointReference::Domestic {
                            country_code: "FR".into(),
                            main_code: main_code.into(),
                            secondary_code: Some("BV".into()),
                        },
                        local_track_name: None,
                    },
                ),
                can_backtrack: false,
            },
            timing_data: None,
        }
    }

    fn pathfinding_result_success() -> core_client::pathfinding::PathfindingResult {
        core_client::pathfinding::PathfindingResult {
            path: TrainPath {
                blocks: vec![],
                routes: vec![],
                track_section_ranges: vec![],
            },
            length: 1,
            path_item_positions: vec![0, 10],
            backtrack_path_items: Some(vec![]),
        }
    }

    fn pathfinding_result_partial() -> core_client::pathfinding::PathfindingResult {
        core_client::pathfinding::PathfindingResult {
            path: TrainPath {
                blocks: vec![],
                routes: vec![],
                track_section_ranges: vec![],
            },
            length: 10,
            path_item_positions: vec![0, 5],
            backtrack_path_items: Some(vec![]),
        }
    }

    fn last_reached_operational_point() -> LastReachedOperationalPoint {
        LastReachedOperationalPoint {
            id: "South_East_station".to_string(),
            coordinates: core_client::stdcm::ProgressCoordinates { lat: 2.0, lon: 2.0 },
            arrival_time: Timestamp::from_str("2024-01-02T00:00:00Z")
                .expect("Failed to parse datetime"),
        }
    }

    fn new_ses_op() -> OperationalPoint {
        OperationalPoint {
            id: "South_East_station".into(),
            parts: vec![OperationalPointPart {
                track: "TH1".into(),
                position: 4400.0,
                local_track_name: "V1".into(),
                ..Default::default()
            }],
            name: "South_East_station".into(),
            uic: Some(8788),
            country_code: "FR".into(),
            main_code: "SES".into(),
            secondary_code: Some("BV".into()),
            is_passenger_station: true,
            secondary_name: Some("0".into()),
            ..Default::default()
        }
    }

    fn new_ss_op() -> OperationalPoint {
        OperationalPoint {
            id: "South_station".into(),
            parts: vec![OperationalPointPart {
                track: "TF1".into(),
                position: 4300.0,
                local_track_name: "V1".into(),
                ..Default::default()
            }],
            name: "South_station".into(),
            uic: Some(8766),
            country_code: "FR".into(),
            main_code: "SS".into(),
            secondary_code: Some("BV".into()),
            is_passenger_station: true,
            secondary_name: Some("0".into()),
            ..Default::default()
        }
    }

    fn new_work_schedule_changeset(obj_ids: Vec<String>) -> Vec<Changeset<WorkSchedule>> {
        let track_ranges = vec![schemas::infra::TrackRange::new("d", 100.0, 150.0)];
        let start_date_time = Timestamp::from_str("2024-03-13 06:00:00Z").unwrap();
        let end_date_time = Timestamp::from_str("2024-03-13 12:00:00Z").unwrap();

        obj_ids
            .into_iter()
            .map(|obj_id| {
                WorkSchedule::changeset()
                    .start_date_time(start_date_time.into())
                    .end_date_time(end_date_time.into())
                    .track_ranges(track_ranges.clone())
                    .obj_id(obj_id)
                    .work_schedule_type(models::work_schedules::WorkScheduleType::Track)
            })
            .collect()
    }

    fn simulation_empty_response() -> core_client::simulation::Response {
        crate::views::timetable::simulation_empty_response(4)
    }

    fn core_mocking_client() -> MockingClient {
        let mut core = MockingClient::new();
        core.stub("/pathfinding/blocks")
            .response(StatusCode::OK)
            .json(PathfindingResult::Success(pathfinding_result_success()))
            .finish();
        core.stub("/standalone_simulation")
            .response(StatusCode::OK)
            .json(simulation_empty_response())
            .finish();
        core
    }

    #[test]
    fn simulation_with_towed_rolling_stock_parameters() {
        let mut rolling_stock = simple_rolling_stock();
        rolling_stock.mass = units::kilogram::new(100000.0);
        rolling_stock.length = units::meter::new(20.0);
        rolling_stock.inertia_coefficient = 1.10;
        rolling_stock.comfort_acceleration = units::meter_per_second_squared::new(0.1);
        rolling_stock.startup_acceleration = units::meter_per_second_squared::new(0.04);
        rolling_stock.rolling_resistance = RollingResistanceRaw {
            rolling_resistance_type: "davis".to_string(),
            A: units::newton::new(1000.0),
            B: units::kilogram_per_second::new(40.0),
            C: units::kilogram_per_meter::new(2.0),
        };

        let towed_rolling_stock = towed_rolling_stock();

        let total_mass = units::kilogram::new(200000.0);

        let simulation_parameters = PhysicsConsistParameters {
            total_length: None,
            max_speed: None,
            total_mass: Some(total_mass),
            speed_limit_tag: None,
            loading_gauge_type: Some(rolling_stock.loading_gauge),
            towed_rolling_stock: Some(towed_rolling_stock),
            traction_engine: rolling_stock,
        };

        let physics_consist: PhysicsConsist = simulation_parameters.into();

        assert_eq!(physics_consist.mass, total_mass);

        assert_relative_eq!(physics_consist.inertia_coefficient, 1.075);

        assert_eq!(
            physics_consist.rolling_resistance,
            RollingResistanceRaw {
                rolling_resistance_type: "davis".to_string(),
                A: units::newton::new(2000.0),
                B: units::kilogram_per_second::new(60.0),
                C: units::kilogram_per_meter::new(4.0),
            }
        );
    }

    #[test]
    fn simulation_with_parameters() {
        let simulation_parameters = PhysicsConsistParameters {
            total_mass: Some(units::kilogram::new(123.0)),
            total_length: Some(units::meter::new(455.0)),
            max_speed: Some(units::meter_per_second::new(10.0)),
            speed_limit_tag: None,
            loading_gauge_type: Some(simple_rolling_stock().loading_gauge),
            towed_rolling_stock: None,
            traction_engine: simple_rolling_stock(),
        };

        let physics_consist: PhysicsConsist = simulation_parameters.into();

        assert_eq!(physics_consist.mass, units::kilogram::new(123.0));
        assert_eq!(physics_consist.length, units::millimeter::new(455000.0)); // It should be converted in mm
        assert_eq!(
            physics_consist.max_speed,
            units::meter_per_second::new(10_f64)
        ); // It should be in m/s
    }

    #[test]
    fn simulation_without_parameters() {
        let rolling_stock = simple_rolling_stock();
        let simulation_parameters = PhysicsConsistParameters::from_traction_engine(rolling_stock);

        let physics_consist: PhysicsConsist = simulation_parameters.into();

        assert_eq!(physics_consist.mass, units::kilogram::new(15000.0));
        assert_eq!(physics_consist.length, units::millimeter::new(140000.)); // It should be converted in mm
        assert_eq!(
            physics_consist.max_speed,
            units::meter_per_second::new(20_f64)
        );
    }

    #[test]
    fn new_physics_rolling_stock_keeps_the_smallest_available_comfort_acceleration() {
        let mut rolling_stock = simple_rolling_stock();
        let mut towed_rolling_stock = towed_rolling_stock();
        rolling_stock.comfort_acceleration = units::meter_per_second_squared::new(0.2);
        towed_rolling_stock.comfort_acceleration = units::meter_per_second_squared::new(0.1);

        let mut simulation_parameters = PhysicsConsistParameters {
            max_speed: None,
            total_length: None,
            total_mass: None,
            towed_rolling_stock: Some(towed_rolling_stock.clone()),
            speed_limit_tag: None,
            loading_gauge_type: Some(simple_rolling_stock().loading_gauge),
            traction_engine: rolling_stock,
        };

        let physics_consist: PhysicsConsist = simulation_parameters.clone().into();

        assert_eq!(
            physics_consist.comfort_acceleration,
            units::meter_per_second_squared::new(0.1)
        );

        simulation_parameters.traction_engine.comfort_acceleration =
            units::meter_per_second_squared::new(0.2);
        towed_rolling_stock.comfort_acceleration = units::meter_per_second_squared::new(0.67);
        simulation_parameters.towed_rolling_stock = Some(towed_rolling_stock);

        let physics_consist: PhysicsConsist = simulation_parameters.into();

        assert_eq!(
            physics_consist.comfort_acceleration,
            units::meter_per_second_squared::new(0.2)
        );
    }

    #[test]
    fn new_physics_rolling_stock_keeps_the_biggest_available_startup_acceleration() {
        let mut simulation_parameters = PhysicsConsistParameters {
            max_speed: None,
            total_length: None,
            total_mass: None,
            speed_limit_tag: None,
            loading_gauge_type: Some(simple_rolling_stock().loading_gauge),
            towed_rolling_stock: Some(towed_rolling_stock()),
            traction_engine: simple_rolling_stock(),
        };

        simulation_parameters.traction_engine.startup_acceleration =
            units::meter_per_second_squared::new(0.3);
        if let Some(trs) = simulation_parameters.towed_rolling_stock.as_mut() {
            trs.startup_acceleration = units::meter_per_second_squared::new(0.45);
        }

        let physics_consist: PhysicsConsist = simulation_parameters.clone().into();

        assert_eq!(
            physics_consist.startup_acceleration,
            units::meter_per_second_squared::new(0.45)
        );

        if let Some(trs) = simulation_parameters.towed_rolling_stock.as_mut() {
            trs.startup_acceleration = units::meter_per_second_squared::new(0.4);
        }
        simulation_parameters.traction_engine.startup_acceleration =
            units::meter_per_second_squared::new(0.88);

        let physics_consist: PhysicsConsist = simulation_parameters.into();

        assert_eq!(
            physics_consist.startup_acceleration,
            units::meter_per_second_squared::new(0.88)
        );
    }

    #[test]
    fn new_physics_rolling_stock_keeps_the_smallest_available_max_speed() {
        let simulation_parameters = PhysicsConsistParameters {
            total_mass: None,
            total_length: None,
            max_speed: Some(units::meter_per_second::new(30.0)),
            speed_limit_tag: None,
            loading_gauge_type: Some(simple_rolling_stock().loading_gauge),
            towed_rolling_stock: None,
            traction_engine: simple_rolling_stock(),
        };

        let physics_consist: PhysicsConsist = simulation_parameters.into();

        assert_eq!(
            physics_consist.max_speed,
            units::meter_per_second::new(20_f64)
        );
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn stdcm_return_success() {
        let mass = kilogram::new(1000000.0);
        let length = meter::new(400.0);
        let maximum_speed = kilometer_per_hour::new(30.0);
        let core = {
            let mut core = MockingClient::new();
            core.stub("/pathfinding/blocks")
                .on_body("/rolling_stock_loading_gauge", "GLOTT")
                .on_body(
                    "/rolling_stock_maximum_speed",
                    meter_per_second::from(maximum_speed),
                )
                .on_body("/rolling_stock_length", millimeter::from(length) as u64)
                .response(StatusCode::OK)
                .json(PathfindingResult::Success(pathfinding_result_success()))
                .finish();
            core.stub("/standalone_simulation")
                .on_body("/physics_consist/length", millimeter::from(length) as u64)
                .on_body(
                    "/physics_consist/max_speed",
                    meter_per_second::from(maximum_speed),
                )
                .on_body("/physics_consist/mass", kilogram::from(mass) as u64)
                .response(StatusCode::OK)
                .json(simulation_empty_response())
                .finish();
            core.stub("/stdcm")
                .on_body("/consist_schedule/values/0/loading_gauge_type", "GLOTT")
                .on_body(
                    "/consist_schedule/values/0/physics_consist/length",
                    millimeter::from(length) as u64,
                )
                .on_body(
                    "/consist_schedule/values/0/physics_consist/max_speed",
                    meter_per_second::from(maximum_speed),
                )
                .on_body(
                    "/consist_schedule/values/0/physics_consist/mass",
                    kilogram::from(mass) as u64,
                )
                .response(StatusCode::OK)
                .json(core_client::stdcm::FinalEvent {
                    result: core_client::stdcm::Response::Success {
                        simulation: simulation_empty_response().success().unwrap(),
                        path: pathfinding_result_success(),
                        departure_time: Timestamp::from_str("2024-01-02T00:00:00Z")
                            .expect("Failed to parse datetime"),
                    },
                })
                .finish();
            core
        };

        let app = test_app!().core_client(core.into()).build();
        let db_pool = app.db_pool();
        let small_infra = create_small_infra(&mut db_pool.get_ok()).await;
        let timetable = create_timetable(&mut db_pool.get_ok()).await;
        let rolling_stock =
            create_fast_rolling_stock(&mut db_pool.get_ok(), &Uuid::new_v4().to_string()).await;
        let user = app
            .user("user", "identity")
            .with_roles([Role::Stdcm])
            .with_rolling_stock_grant(rolling_stock.id, RollingStockGrant::Reader)
            .with_infra_grant(small_infra.id, InfraGrant::Reader)
            .create()
            .await;
        let consist_schedule = build_single_consist(build_consist_config(
            rolling_stock.id,
            Some(kilogram::from(mass)),
            Some(meter::from(length)),
            Some(kilometer_per_hour::from(maximum_speed)),
            Some(LoadingGaugeType::Glott),
            None,
        ));

        let stdcm_response: StdcmProgression = app
            .post(format!("/timetable/{}/stdcm?infra={}", timetable.id, small_infra.id).as_str())
            .by_user(user.as_ref())
            .json(&get_stdcm_payload(None, consist_schedule.clone()))
            .await
            .assert_status_ok()
            .last_jsonl();

        if let PathfindingResult::Success(path) =
            PathfindingResult::Success(pathfinding_result_success())
        {
            assert_eq!(
                stdcm_response,
                StdcmProgression::Completed(Box::new(StdcmResponse::Success {
                    simulation: simulation_empty_response().success().unwrap().into(),
                    pathfinding_result: path,
                    departure_time: Timestamp::from_str("2024-01-02T00:00:00Z")
                        .expect("Failed to parse datetime"),
                }))
            );
        }
    }

    #[rstest::rstest]
    #[case::incorrect_mass(
        Some(80_000.0),
        None,
        None,
        "editoast:stdcm:InvalidConsistMass",
        "expected_min",
        900_000.0
    )]
    #[case::incorrect_length(
        None,
        Some(300.0),
        None,
        "editoast:stdcm:InvalidConsistLength",
        "expected_min",
        400.0
    )]
    #[case::incorrect_max_speed(
        None,
        None,
        Some(-1_337.0),
        "editoast:stdcm:InvalidConsistMaxSpeed",
        "expected_max",
        80.0
    )]
    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn stdcm_request_validation(
        #[case] total_mass: Option<f64>,
        #[case] total_length: Option<f64>,
        #[case] max_speed: Option<f64>,
        #[case] expected_error_type: &str,
        #[case] expected_context_key: &str,
        #[case] expected_context_value: f64,
    ) {
        let mut core = core_mocking_client();
        core.stub("/stdcm")
            .response(StatusCode::OK)
            .json(core_client::stdcm::Response::Success {
                simulation: simulation_empty_response().success().unwrap(),
                path: pathfinding_result_success(),
                departure_time: Timestamp::from_str("2024-01-02T00:00:00Z")
                    .expect("Failed to parse datetime"),
            })
            .finish();

        let app = test_app!().core_client(core.into()).build();
        let db_pool = app.db_pool();
        let small_infra = create_small_infra(&mut db_pool.get_ok()).await;
        let timetable = create_timetable(&mut db_pool.get_ok()).await;
        let rolling_stock =
            create_fast_rolling_stock(&mut db_pool.get_ok(), &Uuid::new_v4().to_string()).await;
        let user = app
            .user("user", "identity")
            .with_roles([Role::Stdcm])
            .with_rolling_stock_grant(rolling_stock.id, RollingStockGrant::Reader)
            .with_infra_grant(small_infra.id, InfraGrant::Reader)
            .create()
            .await;
        let consist_schedule = build_single_consist(build_consist_config(
            rolling_stock.id,
            total_mass,
            total_length,
            max_speed,
            None,
            None,
        ));

        #[expect(deprecated, reason = "ViewError migration is ongoing")]
        let stdcm_response: InternalError = app
            .post(format!("/timetable/{}/stdcm?infra={}", timetable.id, small_infra.id).as_str())
            .by_user(user.as_ref())
            .json(&get_stdcm_payload(None, consist_schedule))
            .await
            .assert_status_bad_request()
            .json();

        #[expect(deprecated, reason = "ViewError migration is ongoing")]
        let () = assert_eq!(stdcm_response.error_type, expected_error_type.to_string());
        #[expect(deprecated, reason = "ViewError migration is ongoing")]
        let () = assert_relative_eq!(
            stdcm_response.context[expected_context_key]
                .as_f64()
                .unwrap(),
            expected_context_value
        );
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn stdcm_fails() {
        let mut core = core_mocking_client();
        core.stub("/stdcm")
            .response(StatusCode::OK)
            .json(core_client::stdcm::FinalEvent {
                result: core_client::stdcm::Response::PathNotFound {
                    most_blocking_work_schedules: vec![
                        ConflictingWorkSchedule {
                            id: "work_schedule_0".to_string(),
                            last_op_id: "South_East_station".to_string(),
                        },
                        ConflictingWorkSchedule {
                            id: "work_schedule_1".to_string(),
                            last_op_id: "South_station".to_string(),
                        },
                    ],
                    nearest_to_destination_work_schedules: vec![ConflictingWorkSchedule {
                        id: "work_schedule_2".to_string(),
                        last_op_id: "South_East_station".to_string(),
                    }],
                    partial_path: Some(pathfinding_result_partial()),
                    last_reached_operational_point: Some(last_reached_operational_point()),
                },
            })
            .finish();

        let app = test_app!().core_client(core.into()).build();
        let db_pool = app.db_pool();
        let small_infra = create_small_infra(&mut db_pool.get_ok()).await;
        let timetable = create_timetable(&mut db_pool.get_ok()).await;
        let rolling_stock =
            create_fast_rolling_stock(&mut db_pool.get_ok(), &Uuid::new_v4().to_string()).await;
        let user = app
            .user("user", "identity")
            .with_roles([Role::Stdcm])
            .with_rolling_stock_grant(rolling_stock.id, RollingStockGrant::Reader)
            .with_infra_grant(small_infra.id, InfraGrant::Reader)
            .create()
            .await;
        let consist_schedule = build_single_consist(build_consist_config(
            rolling_stock.id,
            None,
            None,
            None,
            None,
            None,
        ));
        let work_schedules_changeset = new_work_schedule_changeset(vec![
            "work_schedule_0".to_string(),
            "work_schedule_1".to_string(),
            "work_schedule_2".to_string(),
        ]);
        let (_, work_schedules) =
            create_work_schedules_fixture_set(&mut db_pool.get_ok(), work_schedules_changeset)
                .await;
        let (most_blocking_work_schedules, nearest_to_destination_work_schedules) =
            work_schedules.split_at(2);
        let stdcm_most_blocking_work_schedules = most_blocking_work_schedules
            .iter()
            .zip(vec![new_ses_op(), new_ss_op()])
            .map(|(ws, op)| StdcmConflictingWorkSchedule {
                start_date_time: ws.start_date_time.into(),
                end_date_time: ws.end_date_time.into(),
                last_op: op,
            })
            .collect();
        let stdm_nearest_blocking_work_schedules = nearest_to_destination_work_schedules
            .iter()
            .map(|ws| StdcmConflictingWorkSchedule {
                start_date_time: ws.start_date_time.into(),
                end_date_time: ws.end_date_time.into(),
                last_op: new_ses_op(),
            })
            .collect();

        let stdcm_response: StdcmProgression = app
            .post(format!("/timetable/{}/stdcm?infra={}", timetable.id, small_infra.id).as_str())
            .by_user(user.as_ref())
            .json(&get_stdcm_payload(Some(1), consist_schedule))
            .await
            .assert_status_ok()
            .last_jsonl();

        assert_eq!(
            stdcm_response,
            StdcmProgression::Completed(Box::new(StdcmResponse::PathNotFound {
                most_blocking_work_schedules: stdcm_most_blocking_work_schedules,
                nearest_to_destination_work_schedules: stdm_nearest_blocking_work_schedules,
                partial_pathfinding_result: Some(pathfinding_result_partial()),
                last_reached_operational_point: Some(as_stdcm_last_reached_operational_point(
                    last_reached_operational_point(),
                    new_ses_op()
                )),
            }))
        );
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn stdcm_multiple_response_return_success() {
        let mut core = core_mocking_client();
        core.stub("/stdcm")
            .response(StatusCode::OK)
            .json(core_client::stdcm::UpdateEvent {
                point: core_client::stdcm::ProgressCoordinates { lat: 0.0, lon: 0.0 },
                best_travel_time: 1,
            })
            .json(core_client::stdcm::UpdateEvent {
                point: core_client::stdcm::ProgressCoordinates { lat: 1.0, lon: 1.0 },
                best_travel_time: 5,
            })
            .json(core_client::stdcm::FinalEvent {
                result: core_client::stdcm::Response::Success {
                    simulation: simulation_empty_response().success().unwrap(),
                    path: pathfinding_result_success(),
                    departure_time: Timestamp::from_str("2024-01-02T00:00:00Z")
                        .expect("Failed to parse datetime"),
                },
            })
            .finish();

        let app = test_app!().core_client(core.into()).build();
        let db_pool = app.db_pool();
        let small_infra = create_small_infra(&mut db_pool.get_ok()).await;
        let timetable = create_timetable(&mut db_pool.get_ok()).await;
        let rolling_stock =
            create_fast_rolling_stock(&mut db_pool.get_ok(), &Uuid::new_v4().to_string()).await;
        let user = app
            .user("admin", "identity")
            .with_roles([Role::Admin])
            .create()
            .await;
        let consist_schedule = build_single_consist(build_consist_config(
            rolling_stock.id,
            None,
            None,
            None,
            None,
            None,
        ));

        let stdcm_response: Vec<StdcmProgression> = app
            .post(format!("/timetable/{}/stdcm?infra={}", timetable.id, small_infra.id).as_str())
            .by_user(user.as_ref())
            .json(&get_stdcm_payload(None, consist_schedule))
            .await
            .assert_status_ok()
            .jsonl();

        if let PathfindingResult::Success(path) =
            PathfindingResult::Success(pathfinding_result_success())
        {
            assert_eq!(stdcm_response.len(), 3);
            assert_eq!(
                stdcm_response[0].clone(),
                StdcmProgression::Ongoing(StdcmProgressionEvent {
                    point: Geometry::new(Value::Point(vec![0.0, 0.0])),
                    best_travel_time: 1,
                })
            );
            assert_eq!(
                stdcm_response[1].clone(),
                StdcmProgression::Ongoing(StdcmProgressionEvent {
                    point: Geometry::new(Value::Point(vec![1.0, 1.0])),
                    best_travel_time: 5,
                })
            );
            assert_eq!(
                stdcm_response[2].clone(),
                StdcmProgression::Completed(Box::new(StdcmResponse::Success {
                    simulation: simulation_empty_response().success().unwrap().into(),
                    pathfinding_result: path,
                    departure_time: Timestamp::from_str("2024-01-02T00:00:00Z")
                        .expect("Failed to parse datetime"),
                }))
            );
        }
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn stdcm_multiple_response_path_not_found() {
        let mut core = core_mocking_client();
        core.stub("/stdcm")
            .response(StatusCode::OK)
            .json(core_client::stdcm::UpdateEvent {
                point: core_client::stdcm::ProgressCoordinates { lat: 0.0, lon: 0.0 },
                best_travel_time: 1,
            })
            .json(core_client::stdcm::UpdateEvent {
                point: core_client::stdcm::ProgressCoordinates { lat: 1.0, lon: 1.0 },
                best_travel_time: 5,
            })
            .json(core_client::stdcm::FinalEvent {
                result: core_client::stdcm::Response::PathNotFound {
                    most_blocking_work_schedules: vec![
                        ConflictingWorkSchedule {
                            id: "work_schedule_0".to_string(),
                            last_op_id: "South_station".to_string(),
                        },
                        ConflictingWorkSchedule {
                            id: "work_schedule_1".to_string(),
                            last_op_id: "South_East_station".to_string(),
                        },
                    ],
                    nearest_to_destination_work_schedules: vec![ConflictingWorkSchedule {
                        id: "work_schedule_2".to_string(),
                        last_op_id: "South_station".to_string(),
                    }],
                    partial_path: Some(pathfinding_result_partial()),
                    last_reached_operational_point: Some(last_reached_operational_point()),
                },
            })
            .finish();

        let app = test_app!().core_client(core.into()).build();
        let db_pool = app.db_pool();
        let small_infra = create_small_infra(&mut db_pool.get_ok()).await;
        let timetable = create_timetable(&mut db_pool.get_ok()).await;
        let rolling_stock =
            create_fast_rolling_stock(&mut db_pool.get_ok(), &Uuid::new_v4().to_string()).await;
        let user = app
            .user("user", "identity")
            .with_roles([Role::Stdcm])
            .with_rolling_stock_grant(rolling_stock.id, RollingStockGrant::Reader)
            .with_infra_grant(small_infra.id, InfraGrant::Reader)
            .create()
            .await;
        let consist_schedule = build_single_consist(build_consist_config(
            rolling_stock.id,
            None,
            None,
            None,
            None,
            None,
        ));
        let work_schedules_changeset = new_work_schedule_changeset(vec![
            "work_schedule_0".to_string(),
            "work_schedule_1".to_string(),
            "work_schedule_2".to_string(),
        ]);
        let (_, work_schedules) =
            create_work_schedules_fixture_set(&mut db_pool.get_ok(), work_schedules_changeset)
                .await;
        let (most_blocking_work_schedules, nearest_to_destination_work_schedules) =
            work_schedules.split_at(2);
        let stdcm_most_blocking_work_schedules = most_blocking_work_schedules
            .iter()
            .zip(vec![new_ss_op(), new_ses_op()])
            .map(|(ws, op)| StdcmConflictingWorkSchedule {
                start_date_time: ws.start_date_time.into(),
                end_date_time: ws.end_date_time.into(),
                last_op: op,
            })
            .collect();
        let stdcm_nearest_blocking_work_schedules = nearest_to_destination_work_schedules
            .iter()
            .map(|ws| StdcmConflictingWorkSchedule {
                start_date_time: ws.start_date_time.into(),
                end_date_time: ws.end_date_time.into(),
                last_op: new_ss_op(),
            })
            .collect();

        let stdcm_response: Vec<StdcmProgression> = app
            .post(format!("/timetable/{}/stdcm?infra={}", timetable.id, small_infra.id).as_str())
            .by_user(user.as_ref())
            .json(&get_stdcm_payload(Some(1), consist_schedule))
            .await
            .assert_status_ok()
            .jsonl();

        assert_eq!(stdcm_response.len(), 3);
        assert_eq!(
            stdcm_response[0].clone(),
            StdcmProgression::Ongoing(StdcmProgressionEvent {
                point: Geometry::new(Value::Point(vec![0.0, 0.0])),
                best_travel_time: 1,
            })
        );
        assert_eq!(
            stdcm_response[1].clone(),
            StdcmProgression::Ongoing(StdcmProgressionEvent {
                point: Geometry::new(Value::Point(vec![1.0, 1.0])),
                best_travel_time: 5,
            })
        );
        assert_eq!(
            stdcm_response[2].clone(),
            StdcmProgression::Completed(Box::new(StdcmResponse::PathNotFound {
                most_blocking_work_schedules: stdcm_most_blocking_work_schedules,
                nearest_to_destination_work_schedules: stdcm_nearest_blocking_work_schedules,
                partial_pathfinding_result: Some(pathfinding_result_partial()),
                last_reached_operational_point: Some(as_stdcm_last_reached_operational_point(
                    last_reached_operational_point(),
                    new_ses_op()
                )),
            })),
        );
    }

    #[rstest]
    // A day before the 'start_time' -> FILTERED OUT
    #[case("2024-03-13 06:00:00Z", "2024-03-13 12:00:00Z", true)]
    // Finishing just after the 'start_time' -> KEPT
    #[case("2024-03-14 06:00:00Z", "2024-03-14 08:01:00Z", false)]
    // Starting after the 'latest_simulation_end' -> FILTERED OUT
    #[case("2024-03-14 10:01:00Z", "2024-03-14 12:00:00Z", true)]
    // Starting before the 'latest_simulation_end' -> KEPT
    #[case("2024-03-14 09:59:00Z", "2024-03-14 12:00:00Z", false)]
    // Starting before the 'start_time' and finishing after 'latest_simulation_end' -> KEPT
    #[case("2024-03-14 06:00:00Z", "2024-03-14 12:00:00Z", false)]
    // Starting after the 'start_time' and finishing before 'latest_simulation_end' -> KEPT
    #[case("2024-03-14 08:30:00Z", "2024-03-14 09:30:00Z", false)]
    fn filter_stdcm_work_schedules_with_window(
        #[case] ws_start_time: &str,
        #[case] ws_end_time: &str,
        #[case] filtered_out: bool,
    ) {
        // GIVEN

        use models::WorkSchedule;
        let work_schedules = [WorkSchedule {
            id: rand::random::<i64>(),
            start_date_time: Timestamp::from_str(ws_start_time).unwrap().into(),
            end_date_time: Timestamp::from_str(ws_end_time).unwrap().into(),
            ..Default::default()
        }];
        let start_time = Timestamp::from_str("2024-03-14T08:00:00Z").unwrap();
        let latest_simulation_end = Timestamp::from_str("2024-03-14T10:00:00Z").unwrap();

        // WHEN
        let filtered: Vec<_> = work_schedules
            .iter()
            .filter_map(|ws| {
                as_core_work_schedule(ws, start_time.into(), latest_simulation_end.into())
            })
            .collect();

        // THEN
        assert_eq!(filtered.is_empty(), filtered_out);
    }

    #[test]
    fn consist_schedule_reject_same_len_values_and_boundaries() {
        let req = get_stdcm_payload(
            None,
            ConsistSchedule {
                boundaries: vec![1, 2],
                values: vec![
                    build_consist_config(1, None, None, None, None, None),
                    build_consist_config(2, None, None, None, None, None),
                ],
            },
        );

        let json = serde_json::to_string(&req).unwrap();
        let result = serde_json::from_str::<Request>(&json);
        assert!(result.is_err());
    }

    #[test]
    fn consist_schedule_reject_has_boundary_zero() {
        let req = get_stdcm_payload(
            None,
            ConsistSchedule {
                boundaries: vec![0],
                values: vec![
                    build_consist_config(1, None, None, None, None, None),
                    build_consist_config(2, None, None, None, None, None),
                ],
            },
        );

        let json = serde_json::to_string(&req).unwrap();
        let result = serde_json::from_str::<Request>(&json);
        assert!(result.is_err());
    }

    #[test]
    fn consist_schedule_reject_has_boundary_last_step() {
        let req = get_stdcm_payload(
            None,
            ConsistSchedule {
                boundaries: vec![2],
                values: vec![
                    build_consist_config(1, None, None, None, None, None),
                    build_consist_config(2, None, None, None, None, None),
                ],
            },
        );

        let json = serde_json::to_string(&req).unwrap();
        let result = serde_json::from_str::<Request>(&json);
        assert!(result.is_err());
    }

    #[test]
    fn consist_schedule_reject_decreasing_boundaries() {
        let req = get_stdcm_payload(
            None,
            ConsistSchedule {
                boundaries: vec![5, 3],
                values: vec![
                    build_consist_config(1, None, None, None, None, None),
                    build_consist_config(2, None, None, None, None, None),
                    build_consist_config(3, None, None, None, None, None),
                ],
            },
        );

        let json = serde_json::to_string(&req).unwrap();
        let result = serde_json::from_str::<Request>(&json);
        assert!(result.is_err());
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn stdcm_with_two_consists_with_different_total_mass() {
        let mut core = core_mocking_client();
        // Repeat the stubs for the 2 requests for the 2 consists
        core.stub("/pathfinding/blocks")
            .response(StatusCode::OK)
            .json(PathfindingResult::Success(pathfinding_result_success()))
            .finish();
        core.stub("/standalone_simulation")
            .response(StatusCode::OK)
            .json(simulation_empty_response())
            .finish();
        core.stub("/stdcm")
            .response(StatusCode::OK)
            .json(core_client::stdcm::FinalEvent {
                result: core_client::stdcm::Response::Success {
                    simulation: simulation_empty_response().success().unwrap(),
                    path: pathfinding_result_success(),
                    departure_time: Timestamp::from_str("2024-01-02T00:00:00Z")
                        .expect("Failed to parse datetime"),
                },
            })
            .finish();

        let app = test_app!().core_client(core.into()).build();
        let db_pool = app.db_pool();
        let small_infra = create_small_infra(&mut db_pool.get_ok()).await;
        let timetable = create_timetable(&mut db_pool.get_ok()).await;
        let first_rolling_stock =
            create_fast_rolling_stock(&mut db_pool.get_ok(), &Uuid::new_v4().to_string()).await;
        let second_rolling_stock = create_rolling_stock_with_energy_sources(
            &mut db_pool.get_ok(),
            &Uuid::new_v4().to_string(),
        )
        .await;

        let total_mass_first_rolling_stock = Some(900_000.0);
        let total_mass_second_rolling_stock = Some(50_000.0);

        let mut payload = get_stdcm_payload(
            None,
            ConsistSchedule {
                boundaries: vec![1],
                values: vec![
                    build_consist_config(
                        first_rolling_stock.id,
                        total_mass_first_rolling_stock,
                        None,
                        None,
                        None,
                        None,
                    ),
                    build_consist_config(
                        second_rolling_stock.id,
                        total_mass_second_rolling_stock,
                        None,
                        None,
                        None,
                        None,
                    ),
                ],
            },
        );

        payload.steps.push(build_step("SS"));

        // Three Stations [ "WS", "MWS", "SS" ]
        // WS -> MWS
        // Consist change
        // MWS -> SS
        //
        let user = app
            .user("user", "identity")
            .with_roles([Role::Stdcm])
            .with_rolling_stock_grant(first_rolling_stock.id, RollingStockGrant::Reader)
            .with_rolling_stock_grant(second_rolling_stock.id, RollingStockGrant::Reader)
            .with_infra_grant(small_infra.id, InfraGrant::Reader)
            .create()
            .await;

        let stdcm_response: StdcmProgression = app
            .post(format!("/timetable/{}/stdcm?infra={}", timetable.id, small_infra.id).as_str())
            .by_user(user.as_ref())
            .json(&payload)
            .await
            .assert_status_ok()
            .last_jsonl();

        assert_eq!(
            stdcm_response,
            StdcmProgression::Completed(Box::new(StdcmResponse::Success {
                simulation: simulation_empty_response().success().unwrap().into(),
                pathfinding_result: pathfinding_result_success(),
                departure_time: Timestamp::from_str("2024-01-02T00:00:00Z")
                    .expect("Failed to parse datetime"),
            }))
        );
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn stdcm_with_multiple_consists() {
        let mut core = core_mocking_client();
        // Repeat the stubs for all the 3 requests for the 3 consists
        core.stub("/pathfinding/blocks")
            .response(StatusCode::OK)
            .json(PathfindingResult::Success(pathfinding_result_success()))
            .finish();
        core.stub("/standalone_simulation")
            .response(StatusCode::OK)
            .json(simulation_empty_response())
            .finish();
        core.stub("/pathfinding/blocks")
            .response(StatusCode::OK)
            .json(PathfindingResult::Success(pathfinding_result_success()))
            .finish();
        core.stub("/standalone_simulation")
            .response(StatusCode::OK)
            .json(simulation_empty_response())
            .finish();
        core.stub("/stdcm")
            .response(StatusCode::OK)
            .json(core_client::stdcm::FinalEvent {
                result: core_client::stdcm::Response::Success {
                    simulation: simulation_empty_response().success().unwrap(),
                    path: pathfinding_result_success(),
                    departure_time: Timestamp::from_str("2024-01-02T00:00:00Z")
                        .expect("Failed to parse datetime"),
                },
            })
            .finish();

        let app = test_app!().core_client(core.into()).build();
        let db_pool = app.db_pool();
        let small_infra = create_small_infra(&mut db_pool.get_ok()).await;
        let timetable = create_timetable(&mut db_pool.get_ok()).await;
        let first_rolling_stock =
            create_fast_rolling_stock(&mut db_pool.get_ok(), &Uuid::new_v4().to_string()).await;
        let second_rolling_stock =
            create_fast_rolling_stock(&mut db_pool.get_ok(), &Uuid::new_v4().to_string()).await;
        let third_rolling_stock =
            create_fast_rolling_stock(&mut db_pool.get_ok(), &Uuid::new_v4().to_string()).await;
        let user = app
            .user("user", "identity")
            .with_roles([Role::Stdcm])
            .with_rolling_stock_grant(first_rolling_stock.id, RollingStockGrant::Reader)
            .with_rolling_stock_grant(second_rolling_stock.id, RollingStockGrant::Reader)
            .with_rolling_stock_grant(third_rolling_stock.id, RollingStockGrant::Reader)
            .with_infra_grant(small_infra.id, InfraGrant::Reader)
            .create()
            .await;

        let mut payload = get_stdcm_payload(
            None,
            ConsistSchedule {
                boundaries: vec![1, 2],
                values: vec![
                    build_consist_config(first_rolling_stock.id, None, None, None, None, None),
                    build_consist_config(second_rolling_stock.id, None, None, None, None, None),
                    build_consist_config(third_rolling_stock.id, None, None, None, None, None),
                ],
            },
        );

        payload.steps.push(build_step("MES"));
        payload.steps.push(build_step("SES"));

        // Four Stations [ "WS", "MWS", "MES", "SES" ]
        // WS -> MWS
        // Consist change
        // MWS -> MES
        // Consist change
        // MES -> SES

        let stdcm_response: StdcmProgression = app
            .post(format!("/timetable/{}/stdcm?infra={}", timetable.id, small_infra.id).as_str())
            .by_user(user.as_ref())
            .json(&payload)
            .await
            .assert_status_ok()
            .last_jsonl();

        assert_eq!(
            stdcm_response,
            StdcmProgression::Completed(Box::new(StdcmResponse::Success {
                simulation: simulation_empty_response().success().unwrap().into(),
                pathfinding_result: pathfinding_result_success(),
                departure_time: Timestamp::from_str("2024-01-02T00:00:00Z")
                    .expect("Failed to parse datetime"),
            }))
        );
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn stdcm_with_towed_rolling_stock() {
        let mut core: MockingClient = MockingClient::new();
        // Added masses of both the rolling stock and the towed rolling stock
        let mass = kilogram::new(950000.0);
        // Added lengths of both the rolling stock and the towed rolling stock
        let length = meter::new(430.0);
        // Minimum of both the rolling stock and the towed rolling stock maximum speeds
        let maximum_speed = meter_per_second::new(35.0);
        // The maximum startup acceleration of both the rolling stock and the towed rolling stock
        let startup_acceleration = units::meter_per_second_squared::new(0.06);
        // The minimum comfort acceleration of both the rolling stock and the towed rolling stock
        let comfort_acceleration = units::meter_per_second_squared::new(0.2);
        core.stub("/pathfinding/blocks")
            .on_body("/rolling_stock_loading_gauge", "G1")
            .on_body("/rolling_stock_length", millimeter::from(length) as u64)
            .on_body(
                "/rolling_stock_maximum_speed",
                meter_per_second::from(maximum_speed),
            )
            .response(StatusCode::OK)
            .json(PathfindingResult::Success(pathfinding_result_success()))
            .finish();
        core.stub("/standalone_simulation")
            .on_body("/physics_consist/length", millimeter::from(length) as u64)
            .on_body(
                "/physics_consist/max_speed",
                meter_per_second::from(maximum_speed),
            )
            .on_body("/physics_consist/mass", kilogram::from(mass) as u64)
            .on_body(
                "/physics_consist/startup_acceleration",
                meter_per_second_squared::from(startup_acceleration),
            )
            .on_body(
                "/physics_consist/comfort_acceleration",
                meter_per_second_squared::from(comfort_acceleration),
            )
            .response(StatusCode::OK)
            .json(simulation_empty_response())
            .finish();
        core.stub("/stdcm")
            .on_body(
                "/consist_schedule/values/0/physics_consist/length",
                millimeter::from(length) as u64,
            )
            .on_body(
                "/consist_schedule/values/0/physics_consist/max_speed",
                meter_per_second::from(maximum_speed),
            )
            .on_body(
                "/consist_schedule/values/0/physics_consist/mass",
                kilogram::from(mass) as u64,
            )
            .on_body(
                "/consist_schedule/values/0/physics_consist/startup_acceleration",
                meter_per_second_squared::from(startup_acceleration),
            )
            .on_body(
                "/consist_schedule/values/0/physics_consist/comfort_acceleration",
                meter_per_second_squared::from(comfort_acceleration),
            )
            .response(StatusCode::OK)
            .json(core_client::stdcm::FinalEvent {
                result: core_client::stdcm::Response::Success {
                    simulation: simulation_empty_response().success().unwrap(),
                    path: pathfinding_result_success(),
                    departure_time: Timestamp::from_str("2024-01-02T00:00:00Z")
                        .expect("Failed to parse datetime"),
                },
            })
            .finish();

        let app = test_app!().core_client(core.into()).build();
        let db_pool = app.db_pool();
        let small_infra = create_small_infra(&mut db_pool.get_ok()).await;
        let timetable = create_timetable(&mut db_pool.get_ok()).await;
        let rolling_stock =
            create_fast_rolling_stock(&mut db_pool.get_ok(), &Uuid::new_v4().to_string()).await;
        let towed_rolling_stock =
            create_towed_rolling_stock(&mut db_pool.get_ok(), &Uuid::new_v4().to_string()).await;
        let consist_schedule = build_single_consist(build_consist_config(
            rolling_stock.id,
            None,
            None,
            None,
            None,
            Some(towed_rolling_stock.id),
        ));

        let user = app
            .user("user", "identity")
            .with_roles([Role::Stdcm])
            .with_rolling_stock_grant(rolling_stock.id, RollingStockGrant::Reader)
            .with_infra_grant(small_infra.id, InfraGrant::Reader)
            .create()
            .await;
        let stdcm_response: StdcmProgression = app
            .post(format!("/timetable/{}/stdcm?infra={}", timetable.id, small_infra.id).as_str())
            .by_user(user.as_ref())
            .json(&get_stdcm_payload(None, consist_schedule))
            .await
            .assert_status_ok()
            .last_jsonl();

        assert_eq!(
            stdcm_response,
            StdcmProgression::Completed(Box::new(StdcmResponse::Success {
                simulation: simulation_empty_response().success().unwrap().into(),
                pathfinding_result: pathfinding_result_success(),
                departure_time: Timestamp::from_str("2024-01-02T00:00:00Z")
                    .expect("Failed to parse datetime"),
            }))
        );
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn user_with_no_grant_is_forbidden() {
        let mass = kilogram::new(1000000.0);
        let length = meter::new(400.0);
        let maximum_speed = kilometer_per_hour::new(30.0);
        let app = test_app!().build();
        let db_pool = app.db_pool();
        let small_infra = create_small_infra(&mut db_pool.get_ok()).await;
        let timetable = create_timetable(&mut db_pool.get_ok()).await;
        let rolling_stock =
            create_fast_rolling_stock(&mut db_pool.get_ok(), &Uuid::new_v4().to_string()).await;
        let user = app
            .user("user", "identity")
            .with_roles([Role::Stdcm])
            .create()
            .await;
        let consist_schedule = build_single_consist(build_consist_config(
            rolling_stock.id,
            Some(kilogram::from(mass)),
            Some(meter::from(length)),
            Some(kilometer_per_hour::from(maximum_speed)),
            Some(LoadingGaugeType::Glott),
            None,
        ));

        app.post(format!("/timetable/{}/stdcm?infra={}", timetable.id, small_infra.id).as_str())
            .by_user(user.as_ref())
            .json(&get_stdcm_payload(None, consist_schedule))
            .await
            .assert_status_forbidden();
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn user_without_stdcm_role_is_forbidden() {
        let mass = kilogram::new(1000000.0);
        let length = meter::new(400.0);
        let maximum_speed = kilometer_per_hour::new(30.0);
        let app = test_app!().build();
        let db_pool = app.db_pool();
        let small_infra = create_small_infra(&mut db_pool.get_ok()).await;
        let timetable = create_timetable(&mut db_pool.get_ok()).await;
        let rolling_stock =
            create_fast_rolling_stock(&mut db_pool.get_ok(), &Uuid::new_v4().to_string()).await;
        let user = app
            .user("user", "identity")
            .with_rolling_stock_grant(rolling_stock.id, RollingStockGrant::Reader)
            .with_infra_grant(small_infra.id, InfraGrant::Reader)
            .create()
            .await;
        let consist_schedule = build_single_consist(build_consist_config(
            rolling_stock.id,
            Some(kilogram::from(mass)),
            Some(meter::from(length)),
            Some(kilometer_per_hour::from(maximum_speed)),
            Some(LoadingGaugeType::Glott),
            None,
        ));

        app.post(format!("/timetable/{}/stdcm?infra={}", timetable.id, small_infra.id).as_str())
            .by_user(user.as_ref())
            .json(&get_stdcm_payload(None, consist_schedule))
            .await
            .assert_status_forbidden();
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn user_without_infra_grant_is_forbidden() {
        let mass = kilogram::new(1000000.0);
        let length = meter::new(400.0);
        let maximum_speed = kilometer_per_hour::new(30.0);
        let app = test_app!().build();
        let db_pool = app.db_pool();
        let small_infra = create_small_infra(&mut db_pool.get_ok()).await;
        let timetable = create_timetable(&mut db_pool.get_ok()).await;
        let rolling_stock =
            create_fast_rolling_stock(&mut db_pool.get_ok(), &Uuid::new_v4().to_string()).await;
        let user = app
            .user("user", "identity")
            .with_roles([Role::Stdcm])
            .with_rolling_stock_grant(rolling_stock.id, RollingStockGrant::Reader)
            .create()
            .await;
        let consist_schedule = build_single_consist(build_consist_config(
            rolling_stock.id,
            Some(kilogram::from(mass)),
            Some(meter::from(length)),
            Some(kilometer_per_hour::from(maximum_speed)),
            Some(LoadingGaugeType::Glott),
            None,
        ));

        app.post(format!("/timetable/{}/stdcm?infra={}", timetable.id, small_infra.id).as_str())
            .by_user(user.as_ref())
            .json(&get_stdcm_payload(None, consist_schedule))
            .await
            .assert_status_forbidden();
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn multiple_consist_one_missing_grant_makes_request_forbidden() {
        let app = test_app!().build();
        let db_pool = app.db_pool();
        let small_infra = create_small_infra(&mut db_pool.get_ok()).await;
        let timetable = create_timetable(&mut db_pool.get_ok()).await;
        let first_rolling_stock =
            create_fast_rolling_stock(&mut db_pool.get_ok(), &Uuid::new_v4().to_string()).await;
        let second_rolling_stock =
            create_fast_rolling_stock(&mut db_pool.get_ok(), &Uuid::new_v4().to_string()).await;
        let third_rolling_stock =
            create_fast_rolling_stock(&mut db_pool.get_ok(), &Uuid::new_v4().to_string()).await;
        // User missing the Reader privilege on one of the request rolling stocks
        let user = app
            .user("user", "identity")
            .with_roles([Role::Stdcm])
            .with_rolling_stock_grant(first_rolling_stock.id, RollingStockGrant::Reader)
            .with_rolling_stock_grant(second_rolling_stock.id, RollingStockGrant::Reader)
            .with_infra_grant(small_infra.id, InfraGrant::Reader)
            .create()
            .await;

        let mut payload = get_stdcm_payload(
            None,
            ConsistSchedule {
                boundaries: vec![1, 2],
                values: vec![
                    build_consist_config(first_rolling_stock.id, None, None, None, None, None),
                    build_consist_config(second_rolling_stock.id, None, None, None, None, None),
                    build_consist_config(third_rolling_stock.id, None, None, None, None, None),
                ],
            },
        );

        payload.steps.push(build_step("MES"));
        payload.steps.push(build_step("SES"));

        app.post(format!("/timetable/{}/stdcm?infra={}", timetable.id, small_infra.id).as_str())
            .by_user(user.as_ref())
            .json(&payload)
            .await
            .assert_status_forbidden();
    }
}
