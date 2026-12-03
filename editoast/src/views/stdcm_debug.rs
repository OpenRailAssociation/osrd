use authz::Role;
use axum::extract::Json;
use axum::extract::Path;
use axum::extract::State;
use common::geometry::GeoJsonLineString;
use editoast_derive::ViewError;
use geos::geojson::Geometry;
use jiff::Timestamp;
use object_store::GetOptions;
use object_store::ObjectStore as _;
use object_store::aws::AmazonS3;
use object_store::path::Path as ObjectStorePath;
use serde::Deserialize;
use serde::Serialize;
use thiserror::Error;
use utoipa::ToSchema;

use crate::AppState;
use crate::views::path::properties::PathProperties;
use crate::views::timetable::simulation::SimulationResponseSuccess;

#[derive(Debug, Error, ViewError)]
pub(in crate::views) enum StdcmDebugError {
    #[error("S3 is not configured")]
    #[view_error(status = SERVICE_UNAVAILABLE)]
    S3NotConfigured,
    #[error("S3 error fetching '{path}': {message}")]
    #[view_error(status = INTERNAL_SERVER_ERROR, context)]
    S3Error { path: String, message: String },
    #[error("Failed to parse JSON from S3 object '{path}': {message}")]
    #[view_error(status = INTERNAL_SERVER_ERROR, context)]
    JsonParseError { path: String, message: String },
}

#[derive(Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub(in crate::views) enum RequirementType {
    Train,
    WorkSchedule,
}

#[derive(Serialize, Deserialize, ToSchema)]
pub(in crate::views) struct RequirementId {
    id: String,
    #[serde(rename = "type")]
    requirement_type: RequirementType,
}

#[derive(Serialize, Deserialize, ToSchema)]
pub(in crate::views) struct SimDebugConflictReport {
    at: Timestamp,
    time_lost: f64,
    best_remaining_time: f64,
    current_travel_time: f64,
    source: Option<RequirementId>,
    lat: f64,
    lon: f64,
    #[serde(rename = "lastOPName")]
    last_op_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(value_type = GeoJsonLineString)]
    path_geometry: Option<Geometry>,
}

#[derive(Serialize, Deserialize, ToSchema)]
pub(in crate::views) struct SimDebugFailureReport {
    largest_conflicts: Vec<SimDebugConflictReport>,
    closest_conflicts: Vec<SimDebugConflictReport>,
}

#[derive(Serialize, Deserialize, ToSchema)]
pub(in crate::views) struct SimDebugTrainZoneRequirement {
    zone_name: String,
    begin_time: f64,
    end_time: f64,
    source: Option<RequirementId>,
}

#[derive(Serialize, Deserialize, ToSchema)]
pub(in crate::views) struct SimDebugZoneLocation {
    name: String,
    from: f64,
    to: f64,
}

#[derive(Serialize, Deserialize, ToSchema)]
pub(in crate::views) struct SimDebugEngineeringAllowanceRange {
    from: f64,
    to: f64,
    added_duration: f64,
}

#[derive(Serialize, Deserialize, ToSchema)]
pub(in crate::views) struct SimDebugData {
    sim_output: Option<SimulationResponseSuccess>,
    path_properties: PathProperties,
    other_requirements: Vec<SimDebugTrainZoneRequirement>,
    departure_time: Timestamp,
    engineering_allowances_ranges: Vec<SimDebugEngineeringAllowanceRange>,
    zone_locations: Vec<SimDebugZoneLocation>,
    train_times: Vec<f64>,
    train_positions: Vec<f64>,
}

#[derive(Serialize, Deserialize, ToSchema)]
pub(in crate::views) struct StdcmDebugDataResponse {
    failure: Option<SimDebugFailureReport>,
    simulation_data: Option<SimDebugData>,
}

#[editoast_derive::route(Role::DebugSTDCM)]
#[utoipa::path(
    get, path = "",
    tag = "stdcm",
    params(
        ("trace_id" = String, Path, description = "OpenTelemetry trace ID of the STDCM request")
    ),
    responses(
        (status = 200, body = inline(StdcmDebugDataResponse)),
        StdcmDebugError,
    )
)]
pub(in crate::views) async fn get_debug_data(
    State(AppState { s3_client, .. }): State<AppState>,
    Path(trace_id): Path<String>,
) -> Result<Json<StdcmDebugDataResponse>, StdcmDebugError> {
    let s3 = s3_client.as_ref().ok_or(StdcmDebugError::S3NotConfigured)?;

    let prefix = ObjectStorePath::from("stdcm/requests/").join(trace_id);
    let failure = fetch_optional_json::<SimDebugFailureReport>(
        s3.as_ref(),
        &prefix.clone().join("failure.json"),
    )
    .await?;
    let simulation_data = fetch_optional_json::<SimDebugData>(
        s3.as_ref(),
        &prefix.join("output_simulation_data.json"),
    )
    .await?;

    let response = StdcmDebugDataResponse {
        failure,
        simulation_data,
    };
    Ok(Json(response))
}

async fn fetch_optional_json<T: serde::de::DeserializeOwned>(
    s3: &AmazonS3,
    path: &ObjectStorePath,
) -> Result<Option<T>, StdcmDebugError> {
    match s3.get_opts(path, GetOptions::default()).await {
        Ok(result) => {
            let bytes = result.bytes().await.map_err(|e| StdcmDebugError::S3Error {
                path: path.to_string(),
                message: e.to_string(),
            })?;
            let value =
                serde_json::from_slice(&bytes).map_err(|e| StdcmDebugError::JsonParseError {
                    path: path.to_string(),
                    message: e.to_string(),
                })?;
            Ok(Some(value))
        }
        Err(object_store::Error::NotFound { .. }) => Ok(None),
        Err(e) => Err(StdcmDebugError::S3Error {
            path: path.to_string(),
            message: e.to_string(),
        }),
    }
}
