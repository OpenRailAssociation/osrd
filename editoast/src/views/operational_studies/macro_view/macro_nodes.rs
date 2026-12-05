use std::collections::HashMap;
use std::sync::Arc;

use authz::Role;
use axum::extract::Json;
use axum::extract::Path;
use axum::extract::Query;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::IntoResponse;
use database::DbConnectionPool;
use editoast_derive::ViewError;
use itertools::Itertools as _;
use serde::Deserialize;
use serde::Serialize;
use thiserror::Error;
use utoipa::IntoParams;
use utoipa::ToSchema;

use crate::views::DatabaseError;
use crate::views::operational_studies::hierarchy::scenario::ScenarioIdParam;
use crate::views::operational_studies::macro_view::ScenarioNotFound;
use crate::views::pagination::PaginatedList as _;
use crate::views::pagination::PaginationQueryParams;
use crate::views::pagination::PaginationStats;
use crate::views::path::operational_point_cache::OperationalPointCache;
use models::macro_node::MacroNode;
use models::macro_node::OperationalPointReferenceNode;
use models::prelude::*;
use models::scenario::Scenario;
use models::tags::Tags;
use schemas::train_schedule::OperationalPointReference;

#[derive(Debug, Error, ViewError)]
#[error("Node '{node_id}', could not be found")]
#[view_error(status = NOT_FOUND, context, path = macro_node::not_found)]
pub(in crate::views) struct MacroNodeNotFound {
    node_id: i64,
}

#[derive(Debug, Error, ViewError, derive_more::From)]
pub(in crate::views) enum MacroNodeError {
    #[error(transparent)]
    ScenarioNotFound(
        #[from]
        #[view_error]
        ScenarioNotFound,
    ),
    #[error(transparent)]
    NotFound(
        #[from]
        #[view_error]
        MacroNodeNotFound,
    ),
    #[error(transparent)]
    #[from(forward)]
    Database(#[view_error] DatabaseError),
}

impl From<models::scenario::Error> for MacroNodeError {
    fn from(e: models::scenario::Error) -> Self {
        match e {
            models::scenario::Error::NotFound { scenario_id } => {
                MacroNodeError::from(ScenarioNotFound { scenario_id })
            }
            models::scenario::Error::Database(e) => Self::from(e),
        }
    }
}

#[derive(Debug, Error, ViewError, derive_more::From)]
pub(in crate::views) enum CreateMacroNodeError {
    #[error(transparent)]
    ScenarioNotFound(
        #[from]
        #[view_error]
        ScenarioNotFound,
    ),
    #[error(transparent)]
    #[from(forward)]
    Database(#[view_error] DatabaseError),
}

impl From<models::scenario::Error> for CreateMacroNodeError {
    fn from(e: models::scenario::Error) -> Self {
        match e {
            models::scenario::Error::NotFound { scenario_id } => {
                CreateMacroNodeError::from(ScenarioNotFound { scenario_id })
            }
            models::scenario::Error::Database(e) => Self::from(e),
        }
    }
}

#[derive(Debug, Error, ViewError, derive_more::From)]
pub(in crate::views) enum GetMacroNodeError {
    #[error(transparent)]
    NotFound(
        #[from]
        #[view_error]
        MacroNodeNotFound,
    ),
    #[error(transparent)]
    #[from(forward)]
    Database(#[view_error] DatabaseError),
}

#[derive(IntoParams, Deserialize)]
pub(in crate::views) struct MacroNodeIdParam {
    node_id: i64,
}

#[derive(Debug, Deserialize, ToSchema, Clone)]
#[cfg_attr(test, derive(Serialize, PartialEq))]
pub(in crate::views) struct MacroNodeForm {
    position_x: i64,
    position_y: i64,
    full_name: Option<String>,
    labels: Tags,
    short_name: Option<String>,
    node_location: OperationalPointReferenceNode,
    #[serde(default)]
    is_collapsed: bool,
}

#[derive(Debug, Deserialize, ToSchema)]
#[cfg_attr(test, derive(Serialize, PartialEq))]
pub(in crate::views) struct MacroNodeBatchForm {
    macro_nodes: Vec<MacroNodeForm>,
    scenario_id: i64,
}

impl MacroNodeForm {
    pub fn into_macro_node_changeset(self, scenario_id: i64) -> Changeset<MacroNode> {
        MacroNode::changeset()
            .scenario_id(scenario_id)
            .position_x(self.position_x)
            .position_y(self.position_y)
            .full_name(self.full_name)
            .labels(self.labels)
            .short_name(self.short_name)
            .node_location(self.node_location)
            .is_collapsed(self.is_collapsed)
    }
}

#[derive(Debug, Serialize, ToSchema)]
#[cfg_attr(test, derive(Deserialize, PartialEq))]
pub(in crate::views) struct MacroNodeResponse {
    id: i64,
    position_x: i64,
    position_y: i64,
    full_name: Option<String>,
    labels: Tags,
    short_name: Option<String>,
    node_location: OperationalPointReferenceNode,
    is_collapsed: bool,
}

#[derive(Debug, Serialize, ToSchema)]
#[cfg_attr(test, derive(Deserialize, PartialEq))]
pub(in crate::views) struct MacroNodeBatchResponse {
    macro_nodes: Vec<MacroNodeResponse>,
}

impl From<MacroNode> for MacroNodeResponse {
    fn from(node: MacroNode) -> Self {
        Self {
            id: node.id,
            position_x: node.position_x,
            position_y: node.position_y,
            full_name: node.full_name,
            labels: node.labels,
            short_name: node.short_name,
            node_location: node.node_location,
            is_collapsed: node.is_collapsed,
        }
    }
}

#[derive(Debug, Serialize, ToSchema)]
#[cfg_attr(test, derive(Deserialize))]
pub(in crate::views) struct MacroNodeListResponse {
    #[serde(flatten)]
    stats: PaginationStats,
    results: Vec<MacroNodeResponse>,
}

#[derive(IntoParams, Deserialize)]
#[into_params(parameter_in = Query)]
pub(in crate::views) struct ListMacroNodesQueryParams {
    #[param(inline)]
    scenario_id: i64,
}

/// Get macro node list by scenario id
#[editoast_derive::route(Role::OperationalStudies)]
#[utoipa::path(
    get, path = "",
    tag = "scenarios",
    params(ListMacroNodesQueryParams, PaginationQueryParams<100>),
    responses(
        (status = 200, body = MacroNodeListResponse, description = "List of macro nodes for the requested scenario"),
        DatabaseError
    )
)]
pub(in crate::views) async fn list(
    State(db_pool): State<Arc<DbConnectionPool>>,
    Query(ListMacroNodesQueryParams { scenario_id }): Query<ListMacroNodesQueryParams>,
    Query(pagination_params): Query<PaginationQueryParams<100>>,
) -> Result<Json<MacroNodeListResponse>, DatabaseError> {
    // Checking role
    let mut conn = db_pool.get().await?;

    // Ask the db
    let settings = pagination_params
        .into_selection_settings()
        .filter(move || MacroNode::SCENARIO_ID.eq(scenario_id));
    let (result, stats) =
        MacroNode::list_paginated(&mut conn, settings.order_by(move || MacroNode::ID.asc()))
            .await?;

    // Produce the response
    Ok(Json(MacroNodeListResponse {
        stats,
        results: result
            .into_iter()
            .map(MacroNodeResponse::from)
            .collect_vec(),
    }))
}

/// Create macro nodes in batch
#[editoast_derive::route(Role::OperationalStudies)]
#[utoipa::path(
    post, path = "",
    tag = "scenarios",
    request_body = MacroNodeBatchForm,
    responses(
        (status = 201, body = MacroNodeBatchResponse, description = "Macro nodes created"),
        CreateMacroNodeError
    )
)]
pub(in crate::views) async fn create(
    State(db_pool): State<Arc<DbConnectionPool>>,
    Json(MacroNodeBatchForm {
        macro_nodes,
        scenario_id,
    }): Json<MacroNodeBatchForm>,
) -> Result<impl IntoResponse, CreateMacroNodeError> {
    // Checking role
    let created = Scenario::transactional_content_update(
        db_pool.get().await?,
        scenario_id,
        async move |mut conn, _scenario, _study, _project| {
            let changesets: Vec<_> = macro_nodes
                .into_iter()
                .map(|node| node.into_macro_node_changeset(scenario_id))
                .collect();

            let macro_nodes: Vec<_> = MacroNode::create_batch(&mut conn, changesets).await?;

            Ok::<_, CreateMacroNodeError>(macro_nodes)
        },
    )
    .await??;

    Ok((
        StatusCode::CREATED,
        Json(MacroNodeBatchResponse {
            macro_nodes: created.into_iter().map_into().collect(),
        }),
    ))
}

#[derive(Debug, Deserialize, ToSchema)]
#[cfg_attr(test, derive(Serialize))]
pub(in crate::views) struct MatchMacroNodesForm {
    operational_point_references: Vec<OperationalPointReference>,
}

#[derive(Debug, Serialize, ToSchema)]
#[cfg_attr(test, derive(Deserialize))]
pub(in crate::views) struct MatchMacroNodesResponse {
    related_operational_points: Vec<Option<MacroNodeResponse>>,
}

#[derive(Debug, Error, ViewError, derive_more::From)]
pub(in crate::views) enum MatchMacroNodesError {
    #[error(transparent)]
    ScenarioNotFound(
        #[from]
        #[view_error]
        ScenarioNotFound,
    ),
    #[error(transparent)]
    #[from(forward)]
    Database(#[view_error] DatabaseError),
}

/// Take a list of operational point references and return for each of them the macro node
/// of the scenario referencing the same operational point
#[editoast_derive::route(Role::OperationalStudies)]
#[utoipa::path(
    post, path = "",
    tag = "scenarios",
    params(ScenarioIdParam),
    request_body = inline(MatchMacroNodesForm),
    responses(
        (status = 200, body = inline(MatchMacroNodesResponse), description = "The macro node matching each operational point reference"),
        MatchMacroNodesError
    )
)]
pub(in crate::views) async fn match_macro_nodes(
    State(db_pool): State<Arc<DbConnectionPool>>,
    Path(ScenarioIdParam { scenario_id }): Path<ScenarioIdParam>,
    Json(MatchMacroNodesForm {
        operational_point_references,
    }): Json<MatchMacroNodesForm>,
) -> Result<Json<MatchMacroNodesResponse>, MatchMacroNodesError> {
    let mut conn = db_pool.get().await?;
    let scenario = Scenario::retrieve_or_fail(conn.clone(), scenario_id, || {
        MatchMacroNodesError::from(ScenarioNotFound { scenario_id })
    })
    .await?;
    let settings = SelectionSettings::new()
        .filter(move || MacroNode::SCENARIO_ID.eq(scenario_id))
        .order_by(move || MacroNode::ID.asc());
    let nodes = MacroNode::list(&mut conn, settings)
        .await?
        .into_iter()
        .filter_map(|node| match &node.node_location {
            OperationalPointReferenceNode::OperationalPointReference { operational_point } => {
                Some((operational_point.clone(), node))
            }
            OperationalPointReferenceNode::TrackOffset(_) => None,
        })
        .collect_vec();

    // Load the infra operational points referenced by the nodes
    let op_cache = OperationalPointCache::load_from_operational_points(
        conn,
        scenario.infra_id,
        &nodes
            .iter()
            .map(|(reference, _)| reference.clone())
            .collect_vec(),
    )
    .await?;

    // When several nodes reference the same operational point, the oldest one is kept
    let key = |reference: &OperationalPointReference| match op_cache.get_op_ref_id(reference) {
        Some(op_id) => OperationalPointReference::Id {
            operational_point: op_id.into(),
        },
        None => reference.clone(),
    };
    let mut nodes_by_key = HashMap::new();
    for (reference, node) in nodes {
        nodes_by_key.entry(key(&reference)).or_insert(node);
    }

    Ok(Json(MatchMacroNodesResponse {
        related_operational_points: operational_point_references
            .iter()
            .map(|reference| {
                nodes_by_key
                    .get(&key(reference))
                    .cloned()
                    .map(MacroNodeResponse::from)
            })
            .collect(),
    }))
}

/// Retrieve a macro node by id
#[editoast_derive::route(Role::OperationalStudies)]
#[utoipa::path(
    get, path = "",
    tag = "scenarios",
    params(MacroNodeIdParam),
    responses(
        (status = 200, body = MacroNodeResponse, description = "The requested Macro node"),
        GetMacroNodeError
    )
)]
pub(in crate::views) async fn get(
    State(db_pool): State<Arc<DbConnectionPool>>,
    Path(MacroNodeIdParam { node_id }): Path<MacroNodeIdParam>,
) -> Result<Json<MacroNodeResponse>, GetMacroNodeError> {
    // Checking role
    let conn = db_pool.get().await?;

    // Get the node
    let macro_node = MacroNode::retrieve_or_fail(conn, node_id, || {
        GetMacroNodeError::from(MacroNodeNotFound { node_id })
    })
    .await?;

    Ok(Json(MacroNodeResponse::from(macro_node)))
}

/// Update a macro node
#[editoast_derive::route(Role::OperationalStudies)]
#[utoipa::path(
    put, path = "",
    tag = "scenarios",
    params(MacroNodeIdParam),
    request_body = MacroNodeForm,
    responses(
        (status = 200, body = MacroNodeResponse, description = "The updated macro node"),
        MacroNodeError
    )
)]
pub(in crate::views) async fn update(
    State(db_pool): State<Arc<DbConnectionPool>>,
    Path(MacroNodeIdParam { node_id }): Path<MacroNodeIdParam>,
    Json(data): Json<MacroNodeForm>,
) -> Result<Json<MacroNodeResponse>, MacroNodeError> {
    let conn = db_pool.get().await?;

    let updated_macro_node = conn
        .transaction(async move |conn| {
            let node = MacroNode::retrieve_or_fail(conn.clone(), node_id, || {
                MacroNodeError::from(MacroNodeNotFound { node_id })
            })
            .await?;

            let updated_macro_node = Scenario::transactional_content_update(
                conn,
                node.scenario_id,
                async move |mut conn, scenario, _study, _project| {
                    let node = data
                        .into_macro_node_changeset(scenario.id)
                        .update_or_fail(&mut conn, node_id, || {
                            MacroNodeError::from(MacroNodeNotFound { node_id })
                        })
                        .await?;

                    Ok::<_, MacroNodeError>(node)
                },
            )
            .await??;

            Ok::<_, MacroNodeError>(updated_macro_node)
        })
        .await?;

    Ok(Json(MacroNodeResponse::from(updated_macro_node)))
}

/// Delete a macro node
#[editoast_derive::route(Role::OperationalStudies)]
#[utoipa::path(
    delete, path = "",
    tag = "scenarios",
    params(MacroNodeIdParam),
    responses(
        (status = 204, description = "The macro node was deleted successfully"),
        MacroNodeError
    )
)]
pub(in crate::views) async fn delete(
    State(db_pool): State<Arc<DbConnectionPool>>,
    Path(MacroNodeIdParam { node_id }): Path<MacroNodeIdParam>,
) -> Result<impl IntoResponse, MacroNodeError> {
    let conn = db_pool.get().await?;

    conn.transaction(async move |conn| {
        let node = MacroNode::retrieve_or_fail(conn.clone(), node_id, || {
            MacroNodeError::from(MacroNodeNotFound { node_id })
        })
        .await?;

        Scenario::transactional_content_update(
            conn,
            node.scenario_id,
            async move |mut conn, _scenario, _study, _project| {
                node.delete(&mut conn).await?;
                Ok::<_, MacroNodeError>(())
            },
        )
        .await??;

        Ok::<_, MacroNodeError>(())
    })
    .await?;

    Ok(StatusCode::NO_CONTENT)
}

#[cfg(test)]
pub mod test {
    use pretty_assertions::assert_eq;
    use rand::RngExt as _;
    use rand::distr::Alphanumeric;
    use rand::rng;

    use schemas::infra::TrackOffset;
    use schemas::train_schedule::OperationalPointReference;

    use super::*;
    use crate::fixtures::create_project;
    use crate::fixtures::create_scenario;
    use crate::fixtures::create_scenario_fixtures_set;
    use crate::fixtures::create_small_infra;
    use crate::fixtures::create_study;
    use crate::fixtures::create_timetable_with_train_schedule_set;
    use crate::views::test_app;

    impl PartialEq<MacroNodeResponse> for MacroNode {
        fn eq(&self, other: &MacroNodeResponse) -> bool {
            self.id == other.id
                && self.position_x == other.position_x
                && self.position_y == other.position_y
                && self.full_name == other.full_name
                && self.labels == other.labels
                && self.short_name == other.short_name
                && self.node_location == other.node_location
                && self.is_collapsed == other.is_collapsed
        }
    }

    impl PartialEq<MacroNodeResponse> for MacroNodeForm {
        fn eq(&self, other: &MacroNodeResponse) -> bool {
            self.position_x == other.position_x
                && self.position_y == other.position_y
                && self.full_name == other.full_name
                && self.labels == other.labels
                && self.short_name == other.short_name
                && self.node_location == other.node_location
                && self.is_collapsed == other.is_collapsed
        }
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn create() {
        let app = test_app!().skip_authz().build();
        let db_pool = app.db_pool();

        let fixtures =
            create_scenario_fixtures_set(&mut db_pool.get_ok(), "test_scenario_name").await;

        let nodes_data = vec![MacroNodeForm {
            position_x: 12,
            position_y: 51,
            full_name: Some("My super node".to_string()),
            labels: Tags::new(vec!["".to_string(), "".to_string()]),
            short_name: None,
            node_location: OperationalPointReferenceNode::OperationalPointReference {
                operational_point: OperationalPointReference::Id {
                    operational_point: "op".into(),
                },
            },
            is_collapsed: false,
        }];

        let response: MacroNodeBatchResponse = app
            .post("/macro_nodes")
            .json(&MacroNodeBatchForm {
                macro_nodes: nodes_data.clone(),
                scenario_id: fixtures.scenario.id,
            })
            .await
            .assert_status(StatusCode::CREATED)
            .json();

        let node = MacroNode::retrieve(db_pool.get_ok(), response.macro_nodes[0].id)
            .await
            .unwrap()
            .expect("Failed to retrieve node");

        assert_eq!(nodes_data, response.macro_nodes);
        assert_eq!(node, response.macro_nodes[0]);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn update() {
        let app = test_app!().skip_authz().build();
        let db_pool = app.db_pool();
        let fixtures = create_macro_node_fixtures_set(&mut db_pool.get_ok(), 1).await;

        let node_data = MacroNodeForm {
            position_x: 4,
            position_y: 1,
            full_name: Some("My super node".to_string()),
            labels: Tags::new(vec!["A".to_string(), "B".to_string()]),
            short_name: None,
            node_location: OperationalPointReferenceNode::TrackOffset(TrackOffset::new(
                "track", 1000,
            )),
            is_collapsed: false,
        };
        let response: MacroNodeResponse = app
            .put(&format!("/macro_nodes/{}", fixtures.nodes[0].id))
            .json(&node_data)
            .await
            .assert_status_ok()
            .json();

        let node = MacroNode::retrieve(db_pool.get_ok(), fixtures.nodes[0].id)
            .await
            .unwrap()
            .expect("Failed to retrieve node");

        assert_eq!(node_data, response);
        assert_eq!(node, response);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn get() {
        let app = test_app!().skip_authz().build();
        let db_pool = app.db_pool();
        let fixtures = create_macro_node_fixtures_set(&mut db_pool.get_ok(), 1).await;

        let response: MacroNodeResponse = app
            .get(&format!("/macro_nodes/{}", fixtures.nodes[0].id))
            .await
            .assert_status_ok()
            .json();

        assert!(fixtures.nodes[0] == response);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn get_node_not_found() {
        let app = test_app!().skip_authz().build();

        app.get("/macro_nodes/999999")
            .await
            .assert_status_not_found();
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn match_macro_nodes_scenario_not_found() {
        let app = test_app!().skip_authz().build();

        let error: serde_json::Value = app
            .post("/scenarios/999999/match_macro_nodes")
            .json(&MatchMacroNodesForm {
                operational_point_references: vec![],
            })
            .await
            .assert_status_not_found()
            .json();

        assert_eq!(error["type"], "editoast:scenario_not_found");
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn list() {
        let app = test_app!().skip_authz().build();
        let db_pool = app.db_pool();
        let fixtures = create_macro_node_fixtures_set(&mut db_pool.get_ok(), 10).await;

        let response: MacroNodeListResponse = app
            .get(&format!(
                "/macro_nodes?page=1&page_size=5&scenario_id={}",
                fixtures.scenario.id
            ))
            .await
            .assert_status_ok()
            .json();

        assert_eq!(10, response.stats.count);
        assert_eq!(5, response.results.len());
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn delete() {
        let app = test_app!().skip_authz().build();
        let db_pool = app.db_pool();
        let fixtures = create_macro_node_fixtures_set(&mut db_pool.get_ok(), 1).await;

        app.delete(&format!("/macro_nodes/{}", fixtures.nodes[0].id))
            .await
            .assert_status_no_content();

        let found = MacroNode::exists(&mut db_pool.get_ok(), fixtures.nodes[0].id)
            .await
            .unwrap();
        assert_eq!(false, found)
    }

    fn random_string(n: usize) -> String {
        rng()
            .sample_iter(&Alphanumeric)
            .take(n)
            .map(char::from)
            .collect()
    }

    struct MacroNodeFixtureSet {
        scenario: Scenario,
        nodes: Vec<MacroNode>,
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn match_macro_nodes() {
        let app = test_app!().skip_authz().build();
        let db_pool = app.db_pool();
        let conn = &mut db_pool.get_ok();
        let infra = create_small_infra(conn).await;
        let (timetable, _) = create_timetable_with_train_schedule_set(conn).await;
        let project = create_project(conn, "project").await;
        let study = create_study(conn, "study", project.id).await;
        let scenario = create_scenario(conn, "scenario", study.id, timetable.id, infra.id).await;
        let (other_timetable, _) = create_timetable_with_train_schedule_set(conn).await;
        let other_scenario = create_scenario(
            conn,
            "other_scenario",
            study.id,
            other_timetable.id,
            infra.id,
        )
        .await;

        let west_station_id = OperationalPointReference::Id {
            operational_point: "West_station".into(),
        };
        let west_station_domestic = OperationalPointReference::Domestic {
            country_code: "FR".into(),
            main_code: "WS".into(),
            secondary_code: Some("BV".into()),
        };
        let west_station_uic = OperationalPointReference::Uic {
            uic: 8722,
            secondary_code: Some("BV".into()),
        };
        let mid_east_station_id = OperationalPointReference::Id {
            operational_point: "Mid_East_station".into(),
        };
        let unknown_op_id = OperationalPointReference::Id {
            operational_point: "unknown".into(),
        };
        let unknown_op_domestic = OperationalPointReference::Domestic {
            country_code: "FR".into(),
            main_code: "PLY".into(),
            secondary_code: Some("BV".into()),
        };
        let south_west_station_id = OperationalPointReference::Id {
            operational_point: "South_West_station".into(),
        };
        let op_location = |operational_point: &OperationalPointReference| {
            OperationalPointReferenceNode::OperationalPointReference {
                operational_point: operational_point.clone(),
            }
        };

        let mut nodes = Vec::new();
        for (scenario_id, location) in [
            (scenario.id, op_location(&west_station_domestic)),
            (scenario.id, op_location(&mid_east_station_id)),
            (scenario.id, op_location(&unknown_op_id)),
            // West_station part, never matched since it is a track offset
            (
                scenario.id,
                OperationalPointReferenceNode::TrackOffset(TrackOffset::new("TA1", 500_000)),
            ),
            (other_scenario.id, op_location(&south_west_station_id)),
            (scenario.id, op_location(&unknown_op_domestic)),
            (scenario.id, op_location(&west_station_id)),
        ] {
            let node = MacroNode::changeset()
                .scenario_id(scenario_id)
                .position_x(0)
                .position_y(0)
                .labels(Tags::default())
                .node_location(location)
                .create(conn)
                .await
                .expect("Failed to create macro node");
            nodes.push(node);
        }

        let operational_point_references = vec![
            west_station_id,
            west_station_uic,
            OperationalPointReference::Domestic {
                country_code: "FR".into(),
                main_code: "MES".into(),
                secondary_code: Some("BV".into()),
            },
            unknown_op_id,
            unknown_op_domestic,
            OperationalPointReference::Id {
                operational_point: "unknown_without_node".into(),
            },
            south_west_station_id,
        ];
        let response: MatchMacroNodesResponse = app
            .post(format!("/scenarios/{}/match_macro_nodes", scenario.id).as_str())
            .json(&MatchMacroNodesForm {
                operational_point_references,
            })
            .await
            .assert_status(StatusCode::OK)
            .json();

        let matched_ids = response
            .related_operational_points
            .iter()
            .map(|node| node.as_ref().map(|node| node.id))
            .collect_vec();
        assert_eq!(
            matched_ids,
            [
                // West_station by id and by UIC, its oldest node references it by domestic code
                Some(nodes[0].id),
                Some(nodes[0].id),
                Some(nodes[1].id),
                // Not in the infra: only the exact same reference matches
                Some(nodes[2].id),
                Some(nodes[5].id),
                None,
                // Only in another scenario
                None,
            ]
        );
        assert_eq!(
            &nodes[0],
            response.related_operational_points[0].as_ref().unwrap()
        );
    }

    async fn create_macro_node_fixtures_set(
        conn: &mut database::DbConnection,
        number: usize,
    ) -> MacroNodeFixtureSet {
        let mut rng = rand::rng();
        let fixtures = create_scenario_fixtures_set(conn, "test_scenario_name").await;

        let mut nodes: Vec<MacroNode> = Vec::new();
        for _ in 0..number {
            // Create node
            let node = MacroNode::changeset()
                .scenario_id(fixtures.scenario.id)
                .position_x(rng.random_range(0..100))
                .position_y(rng.random_range(0..100))
                .full_name(Some(random_string(10)))
                .labels(Tags::new(vec![random_string(5), random_string(5)]))
                .short_name(Some(random_string(3)))
                .node_location(OperationalPointReferenceNode::TrackOffset(
                    TrackOffset::new(random_string(10), 0),
                ))
                .create(conn)
                .await
                .expect("Failed to create macro node");

            nodes.push(node)
        }

        MacroNodeFixtureSet {
            scenario: fixtures.scenario,
            nodes,
        }
    }
}
