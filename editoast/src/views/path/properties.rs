//! This module handles the path properties endpoint.
//! The computation of the properties is done by the core but editoast caches the results in Valkey.
//!
//! The cache system handles partial path properties, meaning that :
//! - If a user requests only the slopes, the core will only compute the slopes and editoast will cache the result.
//! - Then if the user requests the curves and slopes, editoast will retrieve the slopes from the cache and ask the core to compute the curves.

use authz;
use authz::v2;
use axum::Extension;
use axum::extract::Json;
use axum::extract::Path;
use axum::extract::State;
use common::geometry::GeoJsonLineString;
use core_client::CoreClient;
use core_client::path_properties::GeometryProjection;
use core_client::path_properties::OperationalPointOnPath;
use core_client::path_properties::PathPropertiesRequest;
use core_client::path_properties::PropertyElectrificationValues;
use core_client::path_properties::PropertyValuesF64;
use core_client::path_properties::PropertyZoneValues;
use core_client::pathfinding::TrackRange;
use derive_more::From;
use editoast_derive::ViewError;
use geos::geojson::Geometry;
use serde::Deserialize;
use serde::Serialize;
use std::hash::Hash;
use thiserror::Error;
use utoipa::ToSchema;

use crate::AppState;
use crate::authentication;
use crate::views::AuthorizerError;
use crate::views::CoreError;
use crate::views::DatabaseError;
use crate::views::infra::InfraNotFound;
use models::Infra;
use models::prelude::*;

#[derive(Debug, Serialize, Deserialize, ToSchema, Hash)]
pub struct PathPropertiesInput {
    /// List of track sections
    pub track_section_ranges: Vec<TrackRange>,
}

#[derive(Debug, Error, ViewError, From)]
pub enum PathPropertiesError {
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

/// Properties along a path. Each property is optional since it depends on what the user requests.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub(in crate::views) struct PathProperties {
    #[schema(inline)]
    /// Slopes along the path
    slopes: PropertyValuesF64,
    #[schema(inline)]
    /// Curves along the path
    curves: PropertyValuesF64,
    /// Electrification modes and neutral section along the path
    #[schema(inline)]
    electrifications: PropertyElectrificationValues,
    /// Geometry of the path
    #[schema(value_type = GeoJsonLineString)]
    geometry: Geometry,
    /// Operational points along the path
    operational_points: Vec<OperationalPointOnPath>,
    /// Zones along the path
    #[schema(inline)]
    zones: PropertyZoneValues,
    /// Curve to map topological offset to geometric offset on the path
    geom_projection: GeometryProjection,
}

impl From<core_client::path_properties::PathPropertiesResponse> for PathProperties {
    fn from(response: core_client::path_properties::PathPropertiesResponse) -> Self {
        PathProperties {
            slopes: response.slopes,
            curves: response.curves,
            electrifications: response.electrifications,
            geometry: response.geometry,
            operational_points: response.operational_points,
            zones: response.zones,
            geom_projection: response.geom_projection,
        }
    }
}

/// Compute path properties
#[editoast_derive::route]
#[utoipa::path(
    post, path = "",
    tag = "pathfinding",
    request_body = PathPropertiesInput,
    params(
        ("infra_id" = i64, Path, description = "The infra id"),
    ),
    responses(
        (status = 200, description = "Path properties", body = PathProperties),
        PathPropertiesError,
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
    Json(path_properties_input): Json<PathPropertiesInput>,
) -> Result<Json<PathProperties>, PathPropertiesError> {
    // Extract information from parameters
    let conn = &mut db_pool.get().await?;
    let infra_version = Infra::retrieve_or_fail(conn.clone(), infra_id, || {
        PathPropertiesError::InfraNotFound(InfraNotFound { infra_id })
    })
    .await?
    .version;

    v2::infra_privilege_check(
        authz::Infra(infra_id),
        authz::InfraPrivilege::CanRestrictedRead,
    )
    .run::<AuthorizerError, _>(&authn_state.authorizer(&openfga))
    .await?;

    use core_task::Task as _;
    let path_properties = PathPropertiesRequest {
        track_section_ranges: &path_properties_input.track_section_ranges,
        infra: infra_id,
        expected_version: infra_version,
    }
    .run(valkey_client, core_client)
    .await?;

    Ok(Json(PathProperties::from(path_properties)))
}

#[cfg(test)]
mod tests {
    use axum::http::StatusCode;
    use core_client::mocking::MockingClient;
    use core_client::path_properties::GeometryProjection;
    use core_client::path_properties::OperationalPointOnPath;
    use core_client::path_properties::PropertyElectrificationValue;
    use core_client::path_properties::PropertyElectrificationValues;
    use core_client::path_properties::PropertyValuesF64;
    use core_client::path_properties::PropertyZoneValues;
    use pretty_assertions::assert_eq;

    use serde_json::json;

    use super::PathProperties;
    use crate::fixtures::create_small_infra;
    use crate::views::test_app;
    use crate::views::test_app::TestApp;

    fn path_properties_response() -> core_client::path_properties::PathPropertiesResponse {
        let geom_projection = GeometryProjection::try_new(vec![0, 1], vec![0, 0]);
        assert!(geom_projection.is_some());
        let geom_projection = geom_projection.unwrap();
        core_client::path_properties::PathPropertiesResponse {
            slopes: PropertyValuesF64::new(vec![0, 1], vec![0.0]),
            curves: PropertyValuesF64::new(vec![0, 1], vec![0.0]),
            electrifications: PropertyElectrificationValues::new(
                vec![0, 1],
                vec![PropertyElectrificationValue::NonElectrified],
            ),
            geometry: geos::geojson::Geometry::new(geos::geojson::Value::LineString(vec![vec![
                0.0, 0.0,
            ]])),
            operational_points: vec![OperationalPointOnPath::new_test("1", 0, "1")],
            zones: PropertyZoneValues::new(vec![0, 1], vec!["Zone 1".into()]),
            geom_projection,
        }
    }

    fn init_test_app() -> TestApp {
        let mut core = MockingClient::new();

        core.stub("/path_properties")
            .response(StatusCode::OK)
            .json(path_properties_response())
            .finish();

        test_app!().skip_authz().core_client(core.into()).build()
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn returns_all_path_properties() {
        let app = init_test_app();
        let infra = create_small_infra(&mut app.db_pool().get_ok()).await;
        let url = format!("/infra/{}/path_properties", infra.id);

        // Should succeed
        let response: PathProperties = app.post(&url).json(&json!(
            {"track_section_ranges": [{ "track_section": "TD0", "begin": 0, "end": 20000, "direction": "START_TO_STOP" }]})
        ).await.assert_status_ok().json();
        let path_properties_response = path_properties_response();
        assert_eq!(response.slopes, path_properties_response.slopes);
        assert_eq!(response.curves, path_properties_response.curves);
        assert_eq!(
            response.electrifications,
            path_properties_response.electrifications
        );
        assert_eq!(response.geometry, path_properties_response.geometry);
        assert_eq!(
            response.operational_points,
            path_properties_response.operational_points
        );
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn returns_only_requested_path_properties() {
        let app = init_test_app();
        let infra = create_small_infra(&mut app.db_pool().get_ok()).await;
        let url = format!("/infra/{}/path_properties", infra.id);

        // Should succeed
        let response: PathProperties = app.post(&url).json(&json!(
            {"track_section_ranges": [{ "track_section": "TD0", "begin": 0, "end": 20000, "direction": "START_TO_STOP" }]})
        ).await.assert_status_ok().json();
        let path_properties_response = path_properties_response();
        assert_eq!(response.slopes, path_properties_response.slopes);
        assert_eq!(response.curves, path_properties_response.curves);
        assert_eq!(
            response.electrifications,
            path_properties_response.electrifications
        );
        assert_eq!(response.geometry, path_properties_response.geometry);
        assert_eq!(
            response.operational_points,
            path_properties_response.operational_points
        );
    }
}
