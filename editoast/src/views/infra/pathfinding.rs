use std::collections::HashMap;

use authz;
use authz::v2;
use axum::Extension;
use axum::extract::Json;
use axum::extract::Path;
use axum::extract::Query;
use axum::extract::State;
use derive_more::From;
use editoast_derive::ViewError;
use educe::Educe;
use pathfinding::prelude::yen;
use serde::Deserialize;
use serde::Serialize;
use thiserror::Error;
use utoipa::IntoParams;
use utoipa::ToSchema;

use crate::AppState;
use crate::authentication;
use crate::views::AuthorizerError;
use crate::views::DatabaseError;
use crate::views::infra::CacheOperationError;
use crate::views::infra::InfraIdParam;
use crate::views::infra::InfraNotFound;
use infra_cache::Graph;
use infra_cache::InfraCache;
use models::Infra;
use models::prelude::*;
use schemas::infra::Direction;
use schemas::infra::DirectionalTrackRange;
use schemas::infra::Endpoint;
use schemas::infra::TrackEndpoint;
use schemas::primitives::Identifier;
use schemas::primitives::ObjectType;

const DEFAULT_NUMBER_OF_PATHS: u8 = 5;
const MAX_NUMBER_OF_PATHS: u8 = 5;

#[derive(Debug, Error, ViewError, From)]
#[view_error(path = infra::pathfinding)]
pub(in crate::views) enum PathfindingViewError {
    #[error("Starting track location was not found")]
    #[view_error(status = NOT_FOUND)]
    StartingTrackLocationNotFound,
    #[error("Ending track location was not found")]
    #[view_error(status = NOT_FOUND)]
    EndingTrackLocationNotFound,
    #[error("The pathfinding cannot return {path_number} paths (expected: [1-{max_number}])")]
    #[view_error(status = BAD_REQUEST, context)]
    InvalidNumberOfPaths { path_number: u8, max_number: u8 },
    #[error(transparent)]
    #[from(infra_cache::CacheOperationError)]
    CacheOperation(#[view_error] CacheOperationError),
    #[error(transparent)]
    InfraNotFound(
        #[from]
        #[view_error]
        InfraNotFound,
    ),
    #[error(transparent)]
    Authorizer(
        #[from]
        #[view_error]
        AuthorizerError,
    ),
    #[error(transparent)]
    #[from(forward)]
    Database(#[view_error] DatabaseError),
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
struct PathfindingTrackLocationInput {
    #[schema(inline)]
    track: Identifier,
    position: f64,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
pub(in crate::views) struct InfraPathfindingInput {
    starting: PathfindingTrackLocationInput,
    ending: PathfindingTrackLocationInput,
}

#[derive(Debug, Default, Clone, Serialize, ToSchema)]
pub(in crate::views) struct PathfindingOutput {
    track_ranges: Vec<DirectionalTrackRange>,
    detectors: Vec<Identifier>,
    #[schema(inline)]
    switches_directions: HashMap<Identifier, Identifier>,
}

#[derive(Debug, Clone, IntoParams, Deserialize)]
#[into_params(parameter_in = Query)]
pub(in crate::views) struct QueryParam {
    number: Option<u8>,
}

/// This endpoint search path between starting and ending track locations
#[editoast_derive::route]
#[utoipa::path(
    post, path = "",
    tags = ["infra", "pathfinding"],
    params(InfraIdParam, QueryParam),
    request_body = InfraPathfindingInput,
    responses(
        (status = 200, description = "A list of shortest paths between starting and ending track locations", body = Vec<PathfindingOutput>)
    )
)]
pub(in crate::views) async fn pathfinding_view(
    State(AppState {
        db_pool,
        infra_caches,
        valkey_client,
        config,
        openfga,
        ..
    }): State<AppState>,
    Extension(authn_state): Extension<authentication::State>,
    Path(InfraIdParam { infra_id }): Path<InfraIdParam>,
    Query(params): Query<QueryParam>,
    Json(input): Json<InfraPathfindingInput>,
) -> Result<Json<Vec<PathfindingOutput>>, PathfindingViewError> {
    // Parse and check input
    let number = params.number.unwrap_or(DEFAULT_NUMBER_OF_PATHS);
    if !(1..=MAX_NUMBER_OF_PATHS).contains(&number) {
        return Err(PathfindingViewError::InvalidNumberOfPaths {
            path_number: number,
            max_number: MAX_NUMBER_OF_PATHS,
        });
    }

    // TODO: lock for share
    let infra = Infra::retrieve_or_fail(db_pool.get().await?, infra_id, || {
        PathfindingViewError::from(InfraNotFound { infra_id })
    })
    .await?;

    v2::infra_privilege_check(
        authz::Infra(infra_id),
        authz::InfraPrivilege::CanRestrictedRead,
    )
    .run::<AuthorizerError, _>(&authn_state.authorizer(&openfga))
    .await?;

    let infra_cache = InfraCache::get_or_load(
        &mut db_pool.get().await?,
        &infra_caches,
        &infra,
        &valkey_client,
        config.app_version.as_deref(),
    )
    .await?;

    // Check that the starting and ending track locations are valid
    if !infra_cache
        .track_sections()
        .contains_key(&input.starting.track.0)
    {
        return Err(PathfindingViewError::StartingTrackLocationNotFound);
    } else if !infra_cache
        .track_sections()
        .contains_key(&input.ending.track.0)
    {
        return Err(PathfindingViewError::EndingTrackLocationNotFound);
    }
    // Generating the graph
    let graph = Graph::load(&infra_cache);
    Ok(Json(compute_path(&input, &infra_cache, &graph, number)))
}

#[derive(Debug, Clone, Educe)]
#[educe(Hash, Eq, PartialEq)]
struct PathfindingStep {
    track: String,
    #[educe(Hash(ignore), PartialEq(ignore))]
    position: f64,
    direction: Direction,
    switch_direction: Option<(Identifier, Identifier)>,
    found: bool,
    starting_step: bool,
    #[educe(Hash(ignore), PartialEq(ignore))]
    previous: Option<Box<PathfindingStep>>,
    total_length: u64,
}

impl PathfindingStep {
    fn new_init(track: String, position: f64) -> Self {
        Self {
            track,
            position,
            direction: Direction::StartToStop, // Ignored for initial node
            switch_direction: None,
            found: false,
            starting_step: true,
            previous: None,
            total_length: 0,
        }
    }

    fn new(
        track: String,
        position: f64,
        direction: Direction,
        switch_direction: Option<(Identifier, Identifier)>,
        found: bool,
        previous: PathfindingStep,
        length: u64,
    ) -> Self {
        let total_length = previous.total_length + length;
        Self {
            track,
            position,
            direction,
            switch_direction,
            found,
            starting_step: false,
            previous: Some(Box::new(previous)),
            total_length,
        }
    }

    /// Check if the step or a previous step is using the given switch
    fn is_using_switch(&self, switch_id: &String) -> bool {
        if let Some((switch, _)) = &self.switch_direction
            && switch.0 == *switch_id
        {
            return true;
        }

        self.previous
            .as_ref()
            .is_some_and(|p| p.is_using_switch(switch_id))
    }
}

/// Compute the path between starting and ending locations using Dijkstra (return at most `number_result` paths)
fn compute_path(
    input: &InfraPathfindingInput,
    infra_cache: &InfraCache,
    graph: &Graph,
    k: u8,
) -> Vec<PathfindingOutput> {
    let start = &input.starting;
    let start = PathfindingStep::new_init(start.track.0.clone(), start.position);

    let track_sections = infra_cache.track_sections();
    // Transform a length (in m) into a cost (in mm). This provide the Ord implementation for our cost using u64.
    let into_cost = |length: f64| (length * 100.).round() as u64;
    let get_length = |track: &String| track_sections[track].unwrap_track_section().length;
    let success = |step: &PathfindingStep| step.found;

    let starting_track = track_sections[&input.starting.track.0].unwrap_track_section();
    let ending_track = track_sections[&input.ending.track.0].unwrap_track_section();
    let best_distance = starting_track
        .bbox_geo
        .clone()
        .union(&ending_track.bbox_geo)
        .diagonal_length();
    // We build an upper bound that is the diagonal of the bounding box covering start and end
    // During the path search, we prune any route that is twice that distance
    // We set an upper bound of at least 10 km to avoid problems on very short distances
    let mut best_distance = into_cost(best_distance.max(10_000.0));

    let successors = |step: &PathfindingStep| {
        // We initially don’t know in which direction start searching the path
        // So the first step as two successors, at the same track-position, but in opposite directions
        if step.starting_step {
            return vec![
                (
                    PathfindingStep::new(
                        step.track.clone(),
                        step.position,
                        Direction::StartToStop,
                        None,
                        false,
                        step.clone(),
                        0,
                    ),
                    0,
                ),
                (
                    PathfindingStep::new(
                        step.track.clone(),
                        step.position,
                        Direction::StopToStart,
                        None,
                        false,
                        step.clone(),
                        0,
                    ),
                    0,
                ),
            ];
        }
        // The successor is our on ending track
        if step.track == input.ending.track.0 {
            // If we aren't in the good direction to reach the ending position, it's a dead end
            if step.direction == Direction::StartToStop && step.position > input.ending.position
                || step.direction == Direction::StopToStart && step.position < input.ending.position
            {
                return vec![];
            }
            let cost = into_cost((step.position - input.ending.position).abs());
            best_distance = best_distance.min(step.total_length + cost);
            return vec![(
                PathfindingStep::new(
                    step.track.clone(),
                    input.ending.position,
                    step.direction,
                    None,
                    true,
                    step.clone(),
                    cost,
                ),
                cost,
            )];
        }

        // Compute the cost to go to the end of the track
        let track_length = get_length(&step.track);
        let cost = if step.direction == Direction::StartToStop {
            into_cost(track_length - step.position)
        } else {
            into_cost(step.position)
        };
        // We search for k-shortest path. However, we want to prune routes that are too long compared to the shortest
        // We can’t do best_distance * 3, as initially it is u64::MAX
        if (step.total_length + cost) / 3 > best_distance {
            return vec![];
        }

        // Find neighbors
        let mut successors = vec![];
        let endpoint = TrackEndpoint::from_track_and_direction(&step.track, step.direction);
        let switch = graph.get_switch(&endpoint);

        // Check switch not already used
        if let Some(switch) = switch {
            let switch_id = &switch.obj_id;
            if step.is_using_switch(switch_id) {
                return vec![];
            }
        }

        for neighbor_group in graph.get_neighbor_groups(&endpoint) {
            let neighbor = graph.get_neighbor(&endpoint, neighbor_group).unwrap();
            if let Some(neighbor_track) = infra_cache.track_sections().get(&neighbor.track.0) {
                let neighbor_track = neighbor_track.unwrap_track_section();
                let (pos, dir) = if neighbor.endpoint == Endpoint::Begin {
                    (0.0, Direction::StartToStop)
                } else {
                    (neighbor_track.length, Direction::StopToStart)
                };
                successors.push((
                    PathfindingStep::new(
                        neighbor_track.obj_id.clone(),
                        pos,
                        dir,
                        switch.map(|s| (s.obj_id.clone().into(), neighbor_group.clone())),
                        false,
                        step.clone(),
                        cost,
                    ),
                    cost,
                ));
            }
        }
        successors
    };

    let results = yen(&start, successors, success, k.into());

    // Build the output
    results
        .iter()
        .map(|(result, _)| build_path_output(result, infra_cache))
        .collect()
}

fn build_path_output(path: &[PathfindingStep], infra_cache: &InfraCache) -> PathfindingOutput {
    // Fill track ranges
    let mut track_ranges = Vec::new();
    // We ignore the first element of path, as it is a virtual step to handle going in both directions
    (1..(path.len() - 2)).for_each(|i| {
        let end = if path[i].direction == Direction::StartToStop {
            infra_cache.track_sections()[&path[i].track]
                .unwrap_track_section()
                .length
        } else {
            0.0
        };
        track_ranges.push(DirectionalTrackRange::new(
            path[i].track.clone(),
            path[i].position.min(end),
            path[i].position.max(end),
            path[i].direction,
        ));
    });
    let last = &path[path.len() - 1];
    let before_last = &path[path.len() - 2];
    track_ranges.push(DirectionalTrackRange::new(
        last.track.clone(),
        last.position.min(before_last.position),
        last.position.max(before_last.position),
        last.direction,
    ));
    // Fill switches directions
    let switches_directions = path
        .iter()
        .filter_map(|step| step.switch_direction.clone())
        .collect();

    // Search for detectors on the path
    let mut detectors = Vec::new();
    for track_range in track_ranges.iter() {
        detectors.extend(
            infra_cache
                .get_track_refs_type(&track_range.track, ObjectType::Detector)
                .iter()
                .filter_map(|detector| {
                    let detector = infra_cache.detectors()[&detector.obj_id].unwrap_detector();
                    // Keep detectors that are contained in the track range
                    if (track_range.begin..=track_range.end).contains(&detector.position) {
                        Some(detector.obj_id.clone().into())
                    } else {
                        None
                    }
                }),
        )
    }

    PathfindingOutput {
        track_ranges,
        detectors,
        switches_directions,
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use serde_json::json;

    use super::compute_path;
    use crate::fixtures::create_empty_infra;
    use crate::views::infra::pathfinding::InfraPathfindingInput;
    use crate::views::infra::pathfinding::PathfindingTrackLocationInput;
    use crate::views::test_app;
    use crate::views::test_app::TestRequestExt as _;
    use infra_cache::Graph;
    use infra_cache::InfraCache;
    use schemas::infra::Direction;
    use schemas::infra::DirectionalTrackRange;
    use schemas::primitives::Identifier;

    fn expected_path() -> Vec<DirectionalTrackRange> {
        vec![
            DirectionalTrackRange::new("A", 30., 500., Direction::StartToStop),
            DirectionalTrackRange::new("B", 0., 500., Direction::StartToStop),
            DirectionalTrackRange::new("C", 0., 470., Direction::StartToStop),
        ]
    }
    fn expected_switches() -> HashMap<Identifier, Identifier> {
        HashMap::from([
            ("link".into(), "LINK".into()),
            ("switch".into(), "A_B1".into()),
        ])
    }

    #[test]
    fn compute_path_works() {
        let infra_cache = InfraCache::small();
        let graph = Graph::load(&infra_cache);
        let input = InfraPathfindingInput {
            starting: PathfindingTrackLocationInput {
                track: "A".into(),
                position: 30.0,
            },
            ending: PathfindingTrackLocationInput {
                track: "C".into(),
                position: 470.0,
            },
        };
        let mut paths = compute_path(&input, &infra_cache, &graph, 1);

        assert_eq!(paths.len(), 1);
        let path = paths.pop().unwrap();
        assert_eq!(path.track_ranges, expected_path());
        assert_eq!(path.detectors, vec!["D1".into()]);
        assert_eq!(path.switches_directions, expected_switches());
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn pathfinding_requires_can_read() {
        let app = test_app!().build();
        let db_pool = app.db_pool();
        let empty_infra = create_empty_infra(&mut db_pool.get_ok()).await;
        let user = app.user("user", "User").create().await;

        app.post(format!("/infra/{}/pathfinding/", empty_infra.id).as_str())
            .by_user(user.as_ref())
            .json(&json!({
                "starting": { "track": "A", "position": 0.0 },
                "ending": { "track": "B", "position": 0.0 },
            }))
            .await
            .assert_status_forbidden();
    }

    #[test]
    fn compute_path_opposite_direction() {
        let infra_cache = InfraCache::small();
        let graph = Graph::load(&infra_cache);
        let input = InfraPathfindingInput {
            starting: PathfindingTrackLocationInput {
                track: "A".into(),
                position: 30.0,
            },
            ending: PathfindingTrackLocationInput {
                track: "C".into(),
                position: 470.0,
            },
        };
        let mut paths = compute_path(&input, &infra_cache, &graph, 1);

        assert_eq!(paths.len(), 1);
        let path = paths.pop().unwrap();
        assert_eq!(path.track_ranges, expected_path());
        assert_eq!(path.detectors, vec!["D1".into()]);
        assert_eq!(path.switches_directions, expected_switches());
    }
}
