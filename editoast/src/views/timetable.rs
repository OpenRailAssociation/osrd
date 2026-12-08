pub mod conflicts;
pub mod linkings;
mod occupancy_blocks;
pub mod similar_trains;
#[expect(deprecated, reason = "ViewError migration is ongoing")]
pub mod simulation;
#[expect(deprecated, reason = "ViewError migration is ongoing")]
pub mod stdcm;
mod track_occupancy;
pub mod train_schedule;
pub mod train_schedule_exceptions;

use std::collections::BTreeMap;
use std::collections::HashMap;
use std::collections::HashSet;
use std::sync::Arc;

use authz;
use authz::v2;
use axum::Extension;
use axum::extract::Json;
use axum::extract::Path;
use axum::extract::Query;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::IntoResponse;
use core_client::CoreClient;
use core_client::conflict_detection::TrainRequirements;
use core_client::conflict_detection::TrainRequirementsById;
use core_client::simulation::CompleteReportTrain;
use core_client::simulation::PhysicsConsist;
use core_client::simulation::RoutingRequirement;
use core_client::simulation::SpacingRequirement;
use database::DbConnectionPool;
use editoast_derive::EditoastError;
use editoast_derive::ViewError;
use itertools::Itertools as _;
use itertools::izip;
use jiff::SignedDuration;
use models::Infra;
use models::TimetableInheritance;
use models::TrainScheduleException;
use models::TrainScheduleSet;
use models::TrainScheduleSetWithTimetable;
use models::prelude::*;
use models::timetable::Timetable;
use models::train_schedule::OccurrenceId;
use models::train_schedule::TrainScheduleChangeset;
use models::train_schedule::train_schedule_schema_from_model;
use schemas::RollingStock;
use schemas::paced_train::TrainSchedule;
use schemas::primitives::NonBlankString;
use schemas::rolling_stock::EtcsBrakeParams;
use schemas::rolling_stock::LoadingGaugeType;
use schemas::rolling_stock::RollingResistanceRaw;
use schemas::rolling_stock::TowedRollingStock;
use schemas::timetable::InnerTimetable;
use schemas::timetable_type::TimetableType;
use schemas::train_schedule::OperationalPointReference;
use schemas::train_schedule::PathItemLocation;
use schemas::train_schedule::TrainScheduleLike as _;
use serde::Deserialize;
use serde::Serialize;
use serde_with::rust::double_option;
use simulation::train_simulation_ordered_batch;
use thiserror::Error;
use tokio::time::timeout;
use train_schedule::TrainScheduleResponse;
use unit_system::quantities::Acceleration;
use unit_system::quantities::Length;
use unit_system::quantities::Mass;
use unit_system::quantities::Offset;
use unit_system::quantities::Velocity;
use unit_system::units::millisecond;
use utoipa::IntoParams;
use utoipa::ToSchema;

use super::infra::InfraIdQueryParam;
use super::pagination::PaginatedList as _;
use super::pagination::PaginationQueryParams;
use super::pagination::PaginationStats;
use super::path::pathfinding::PathfindingResult;
use crate::AppState;
use crate::authentication;
#[expect(deprecated, reason = "ViewError migration is ongoing")]
use crate::error::Result;
use crate::views::AuthorizationError;
use crate::views::path::operational_point_cache::OperationalPointCache;
use crate::views::timetable::simulation::SimulationResponseSuccess;

#[derive(Debug, Error, EditoastError, derive_more::From)]
#[editoast_error(base_id = "timetable")]
enum TimetableError {
    #[error("Timetable '{timetable_id}', could not be found")]
    #[editoast_error(status = 404)]
    NotFound { timetable_id: i64 },
    #[error("Timetables {timetable_ids:?} could not be found")]
    #[editoast_error(status = 404)]
    BatchNotFound { timetable_ids: HashSet<i64> },
    #[error("Infra '{infra_id}', could not be found")]
    #[editoast_error(status = 404)]
    InfraNotFound { infra_id: i64 },
    #[error(transparent)]
    #[from(forward)]
    #[editoast_error(status = 500)]
    Database(models::Error),
    #[error("Failed to parse train_id '{train_id}'")]
    #[editoast_error(status = 500)]
    ParseError { train_id: String },
    #[error("{:?} train schedule set(s) could not be found", .ids)]
    #[editoast_error(status = 404)]
    TrainScheduleSetsNotFound { ids: HashSet<i64> },
    #[error("Request timed out")]
    #[editoast_error(status = 504)]
    Timeout,
    #[error("Hourly timetable period is '{timetable_period}' h but should be under 24h")]
    #[editoast_error(status = 422)]
    InvalidPeriod { timetable_period: i64 },
    #[error("Train schedule '{id}' could not be found")]
    #[editoast_error(status = 404)]
    TrainScheduleNotFound { id: i64 },
    #[error(
        "Timetables {inner_ids:?} cannot be included in timetable '{outer_id}': a timetable can only include train schedule sets of the same type"
    )]
    #[editoast_error(status = 422)]
    InvalidInners {
        inner_ids: HashSet<i64>,
        outer_id: i64,
    },
    #[error(
        "Timetable '{timetable_id}' is a train schedule set: it cannot include other timetables"
    )]
    #[editoast_error(status = 422)]
    InvalidOuter { timetable_id: i64 },
    #[error(
        "Train schedules at indices '{indices:?}' cannot be added to hourly timetable '{timetable_id}': they must be paced, with a start time within [0, interval) and an interval within (0, time window]"
    )]
    #[editoast_error(status = 422)]
    InvalidPaceInHourlyTimetable {
        indices: Vec<usize>,
        timetable_id: i64,
    },
    #[error("A timetable must have a name to have a catalog entry.")]
    #[editoast_error(status = 422)]
    MissingName,
    #[error("A timetable must have a catalog entry to be published.")]
    #[editoast_error(status = 422)]
    MissingCatalogEntry,
    #[error("A timetable must be a train schedule set to have a catalog entry.")]
    #[editoast_error(status = 422)]
    InvalidType,
}

#[derive(Debug, Error, ViewError)]
#[error("Timetable {timetable_id} could not be found")]
#[view_error(status = NOT_FOUND, context, path = timetable::not_found)]
pub(in crate::views) struct TimetableNotFound {
    pub timetable_id: i64,
}

/// A timetable with its data
#[derive(Debug, Default, Serialize, Deserialize, ToSchema)]
#[cfg_attr(test, derive(PartialEq))]
pub(in crate::views) struct TimetableResult {
    pub id: i64,
    #[serde(rename = "type")]
    pub timetable_type: TimetableType,
    pub is_train_schedule_set: bool,
    pub name: Option<String>,
    pub catalog_entry_id: Option<i64>,
    pub description: String,
    pub published: bool,
}

impl From<Timetable> for TimetableResult {
    fn from(timetable: Timetable) -> Self {
        Self {
            id: timetable.id,
            timetable_type: timetable.timetable_type.0,
            is_train_schedule_set: timetable.is_train_schedule_set,
            name: timetable.name,
            catalog_entry_id: timetable.catalog_entry_id,
            description: timetable.description,
            published: timetable.published,
        }
    }
}

#[derive(IntoParams, Deserialize)]
pub struct TimetableIdParam {
    /// A timetable ID
    pub id: i64,
}

#[derive(Serialize, Deserialize, ToSchema)]
pub(in crate::views) struct TimetableForm {
    #[serde(rename = "type")]
    timetable_type: schemas::timetable_type::TimetableType,
    #[serde(default)]
    is_train_schedule_set: bool,
    name: Option<String>,
    catalog_entry_id: Option<i64>,
    #[serde(default)]
    description: String,
    #[serde(default)]
    published: bool,
}

impl TimetableForm {
    pub fn into_changeset(self) -> Changeset<Timetable> {
        Timetable::changeset()
            .timetable_type(models::timetable_type::TimetableType(self.timetable_type))
            .is_train_schedule_set(self.is_train_schedule_set)
            .name(self.name)
            .catalog_entry_id(self.catalog_entry_id)
            .description(self.description)
            .published(self.published)
    }
}

/// Create a timetable
#[editoast_derive::route(authz::Role::OperationalStudies)]
#[utoipa::path(
    post, path = "",
    tag = "timetable",
    request_body = TimetableForm,
    responses(
        (status = 201, description = "The created timetable", body = TimetableResult),
    ),
)]
#[expect(deprecated, reason = "ViewError migration is ongoing")]
pub(in crate::views) async fn post(
    State(db_pool): State<Arc<DbConnectionPool>>,
    Json(timetable_form): Json<TimetableForm>,
) -> Result<impl IntoResponse> {
    match &timetable_form {
        TimetableForm {
            catalog_entry_id: Some(_),
            is_train_schedule_set: false,
            ..
        } => return Err(TimetableError::InvalidType.into()),
        TimetableForm {
            catalog_entry_id: Some(_),
            name: None,
            ..
        } => return Err(TimetableError::MissingName.into()),
        TimetableForm {
            catalog_entry_id: None,
            published: true,
            ..
        } => return Err(TimetableError::MissingCatalogEntry.into()),
        _ => {}
    }
    let conn = &mut db_pool.get().await?;

    let timetable = timetable_form.into_changeset().create(conn).await?;

    // TODO Remove with the train_schedule_set table
    if timetable.is_train_schedule_set {
        let train_schedule_set = TrainScheduleSet::changeset()
            .timetable_id(timetable.id)
            .create(conn)
            .await?;
        Timetable::changeset()
            .train_schedule_set_id(Some(train_schedule_set.id))
            .update(conn, timetable.id)
            .await?;
    }

    let response: TimetableResult = timetable.into();

    Ok((StatusCode::CREATED, Json(response)))
}

/// This structure is used by the patch endpoint to patch a timetable
///
/// The type of a timetable cannot be changed after its creation
#[derive(Serialize, Deserialize, Default, ToSchema, PartialEq)]
pub(in crate::views) struct TimetablePatchForm {
    #[serde(default, with = "double_option")]
    name: Option<Option<String>>,
    #[serde(default, with = "double_option")]
    catalog_entry_id: Option<Option<i64>>,
    description: Option<String>,
    published: Option<bool>,
}

impl TimetablePatchForm {
    pub fn into_changeset(self) -> Changeset<Timetable> {
        Timetable::changeset()
            .flat_name(self.name)
            .flat_catalog_entry_id(self.catalog_entry_id)
            .flat_description(self.description)
            .flat_published(self.published)
    }
}

/// Update a timetable
#[editoast_derive::route(authz::Role::OperationalStudies)]
#[utoipa::path(
    patch, path = "",
    tag = "timetable",
    params(TimetableIdParam),
    request_body = TimetablePatchForm,
    responses(
        (status = 200, description = "The updated timetable", body = TimetableResult),
    ),
)]
#[expect(deprecated, reason = "ViewError migration is ongoing")]
pub(in crate::views) async fn patch(
    State(db_pool): State<Arc<DbConnectionPool>>,
    Path(TimetableIdParam { id }): Path<TimetableIdParam>,
    Json(timetable_form): Json<TimetablePatchForm>,
) -> Result<impl IntoResponse> {
    let conn = &mut db_pool.get().await?;

    // Don't update if the changeset is empty
    let timetable = if timetable_form == TimetablePatchForm::default() {
        Timetable::retrieve_or_fail(conn.clone(), id, || TimetableError::NotFound {
            timetable_id: id,
        })
        .await?
    } else {
        timetable_form
            .into_changeset()
            .update_or_fail(conn, id, || TimetableError::NotFound { timetable_id: id })
            .await?
    };
    let response: TimetableResult = timetable.into();

    Ok(Json(response))
}

/// Delete a timetable
#[editoast_derive::route(authz::Role::OperationalStudies)]
#[utoipa::path(
    delete, path = "",
    tag = "timetable",
    params(TimetableIdParam),
    responses(
        (status = 204, description = "No content"),
        (status = 404, description = "Timetable not found"),
    ),
)]
#[expect(deprecated, reason = "ViewError migration is ongoing")]
pub(in crate::views) async fn delete(
    State(db_pool): State<Arc<DbConnectionPool>>,
    Path(TimetableIdParam { id: timetable_id }): Path<TimetableIdParam>,
) -> Result<impl IntoResponse> {
    let conn = &mut db_pool.get().await?;
    Timetable::delete_static_or_fail(conn, timetable_id, || TimetableError::NotFound {
        timetable_id,
    })
    .await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Debug, Serialize, ToSchema)]
#[cfg_attr(test, derive(Deserialize, PartialEq))]
pub(in crate::views) struct TimetableResponse {
    #[serde(flatten)]
    timetable: schemas::timetable::Timetable,
    inners: Vec<InnerTimetable>,
    train_schedules_count: u64,
}

#[editoast_derive::route(authz::Role::OperationalStudies)]
#[utoipa::path(
    get, path = "",
    tag = "timetable",
    params(TimetableIdParam),
    responses(
        (status = 200, description = "The timetable with its inner timetables", body = TimetableResponse),
        (status = 404, description = "Timetable not found"),
    ),
)]
#[expect(deprecated, reason = "ViewError migration is ongoing")]
pub(in crate::views) async fn get_by_id(
    State(db_pool): State<Arc<DbConnectionPool>>,
    Path(TimetableIdParam { id: timetable_id }): Path<TimetableIdParam>,
) -> Result<Json<TimetableResponse>> {
    let conn = &mut db_pool.get().await?;

    let outer_timetable = Timetable::retrieve_or_fail(conn.clone(), timetable_id, || {
        TimetableError::NotFound { timetable_id }
    })
    .await?;

    let inners = Timetable::list_inners_timetables_batch(conn, &[timetable_id])
        .await?
        .remove(&timetable_id)
        .unwrap_or_default();
    let train_schedules_count = Timetable::train_schedules_count_batch(conn, &[timetable_id])
        .await?
        .remove(&timetable_id)
        .unwrap_or_default();

    Ok(Json(TimetableResponse {
        timetable: outer_timetable.into(),
        inners,
        train_schedules_count,
    }))
}

#[derive(IntoParams, Deserialize)]
#[into_params(parameter_in = Query)]
pub(in crate::views) struct TimetableQueryParams {
    #[serde(rename = "type")]
    timetable_type: Option<schemas::timetable_type::TimetableType>,
    is_train_schedule_set: Option<bool>,
    catalog_entry_id: Option<i64>,
    published: Option<bool>,
}

#[derive(Serialize, ToSchema, Debug)]
#[cfg_attr(test, derive(Deserialize))]
pub(in crate::views) struct ListTimetablesResponse {
    results: Vec<TimetableResponse>,
    #[serde(flatten)]
    stats: PaginationStats,
}

#[editoast_derive::route(authz::Role::OperationalStudies)]
#[utoipa::path(
    get, path = "",
    tag = "timetable",
    params(TimetableQueryParams, PaginationQueryParams<100>),
    responses(
        (status = 200, description = "List of timetables", body = ListTimetablesResponse),
    ),
)]
#[expect(deprecated, reason = "ViewError migration is ongoing")]
pub(in crate::views) async fn list(
    State(db_pool): State<Arc<DbConnectionPool>>,
    Query(TimetableQueryParams {
        catalog_entry_id,
        published,
        timetable_type,
        is_train_schedule_set,
    }): Query<TimetableQueryParams>,
    Query(pagination_params): Query<PaginationQueryParams<100>>,
) -> Result<Json<ListTimetablesResponse>> {
    let conn = &mut db_pool.get().await?;

    let mut settings = pagination_params
        .into_selection_settings()
        .order_by(|| Timetable::ID.asc());

    if let Some(catalog_entry_id) = catalog_entry_id {
        settings = settings.filter(move || Timetable::CATALOG_ENTRY_ID.eq(Some(catalog_entry_id)));
    }

    if let Some(published) = published {
        settings = settings.filter(move || Timetable::PUBLISHED.eq(published));
    }

    if let Some(timetable_type) = timetable_type {
        settings = settings.filter(move || {
            Timetable::TIMETABLE_TYPE.eq(models::timetable_type::TimetableType(timetable_type))
        });
    }

    if let Some(is_train_schedule_set) = is_train_schedule_set {
        settings =
            settings.filter(move || Timetable::IS_TRAIN_SCHEDULE_SET.eq(is_train_schedule_set));
    }

    let (timetables, stats) = Timetable::list_paginated(conn, settings).await?;
    let timetable_ids = timetables
        .iter()
        .map(|timetable| timetable.id)
        .collect_vec();
    let mut inners = Timetable::list_inners_timetables_batch(conn, &timetable_ids).await?;
    let mut train_schedules_counts =
        Timetable::train_schedules_count_batch(conn, &timetable_ids).await?;

    let results = timetables
        .into_iter()
        .map(|timetable| TimetableResponse {
            inners: inners.remove(&timetable.id).unwrap_or_default(),
            train_schedules_count: train_schedules_counts
                .remove(&timetable.id)
                .unwrap_or_default(),
            timetable: timetable.into(),
        })
        .collect();

    Ok(Json(ListTimetablesResponse { results, stats }))
}

#[derive(Debug, IntoParams, Deserialize)]
pub(in crate::views) struct TrainScheduleIdParam {
    train_schedule_id: i64,
}

#[editoast_derive::route(authz::Role::OperationalStudies)]
#[utoipa::path(
    get, path = "",
    tags = ["timetable", "train_schedule"],
    params(TimetableIdParam, TrainScheduleIdParam),
    responses(
        (status = 200, description = "Train schedule", body = TrainScheduleResponse),
        (status = 404, description = "Timetable or train schedule not found"),
    ),
)]
#[expect(deprecated, reason = "ViewError migration is ongoing")]
pub(in crate::views) async fn get_train_schedule_by_id(
    State(db_pool): State<Arc<DbConnectionPool>>,
    Path(TimetableIdParam { id: timetable_id }): Path<TimetableIdParam>,
    Path(TrainScheduleIdParam { train_schedule_id }): Path<TrainScheduleIdParam>,
) -> Result<Json<TrainScheduleResponse>> {
    let conn = &mut db_pool.get().await?;

    let timetable_exists = Timetable::exists(conn, timetable_id).await?;
    if !timetable_exists {
        return Err(TimetableError::NotFound { timetable_id }.into());
    }

    let train_schedule =
        models::TrainSchedule::retrieve_or_fail(conn.clone(), train_schedule_id, || {
            TimetableError::TrainScheduleNotFound {
                id: train_schedule_id,
            }
        })
        .await?;

    let exceptions_settings = SelectionSettings::new()
        .filter(move || models::TrainScheduleException::TRAIN_SCHEDULE_ID.eq(train_schedule.id));

    let exceptions = models::TrainScheduleException::list(conn, exceptions_settings)
        .await?
        .into_iter()
        .map_into()
        .collect();

    Ok(Json(TrainScheduleResponse {
        id: train_schedule.id,
        timetable_id: train_schedule.timetable_id,
        train_schedule: train_schedule_schema_from_model(train_schedule, exceptions),
    }))
}

#[derive(Serialize, ToSchema, Debug)]
#[cfg_attr(test, derive(Deserialize))]
pub(in crate::views) struct ListTrainSchedulesResponse {
    #[schema(value_type = Vec<TrainScheduleResponse>)]
    results: Vec<TrainScheduleResponse>,
    #[serde(flatten)]
    stats: PaginationStats,
}

/// Return a specific timetable with its associated paced trains
#[editoast_derive::route(authz::Role::OperationalStudies)]
#[utoipa::path(
    get, path = "",
    tag = "timetable",
    params(TimetableIdParam, PaginationQueryParams<200>),
    responses(
        (status = 200, description = "Timetable with train schedule ids", body = inline(ListTrainSchedulesResponse)),
        (status = 404, description = "Timetable not found"),
    ),
)]
#[expect(deprecated, reason = "ViewError migration is ongoing")]
pub(in crate::views) async fn get_train_schedules(
    State(db_pool): State<Arc<DbConnectionPool>>,
    Path(TimetableIdParam { id: timetable_id }): Path<TimetableIdParam>,
    Query(pagination_params): Query<PaginationQueryParams<200>>,
) -> Result<Json<ListTrainSchedulesResponse>> {
    let conn = &mut db_pool.get().await?;

    let timetable_exists = Timetable::exists(conn, timetable_id).await?;
    if !timetable_exists {
        return Err(TimetableError::NotFound { timetable_id }.into());
    }

    let timetable_ids =
        TimetableInheritance::list_timetable_ids_from_root(conn, timetable_id).await?;

    let settings = pagination_params
        .into_selection_settings()
        .filter(move || models::TrainSchedule::TIMETABLE_ID.eq_any(timetable_ids.clone()))
        .order_by(move || models::TrainSchedule::ID.asc());

    let (paced_trains, stats) = models::TrainSchedule::list_paginated(conn, settings).await?;

    let paced_trains_ids = paced_trains.iter().map(|t| t.id).collect::<Vec<_>>();
    let exceptions_settings = SelectionSettings::new().filter(move || {
        models::TrainScheduleException::TRAIN_SCHEDULE_ID.eq_any(paced_trains_ids.clone())
    });

    let mut exceptions = models::TrainScheduleException::list(conn, exceptions_settings)
        .await?
        .into_iter()
        .into_group_map_by(|e| e.train_schedule_id);

    let results: Vec<TrainScheduleResponse> = paced_trains
        .into_iter()
        .map(|ts| {
            let id = ts.id;
            let timetable_id = ts.timetable_id;
            let exceptions = exceptions
                .remove(&id)
                .unwrap_or_default()
                .into_iter()
                .map_into()
                .collect();
            let train_schedule = train_schedule_schema_from_model(ts, exceptions);
            TrainScheduleResponse {
                id,
                timetable_id,
                train_schedule,
            }
        })
        .collect();

    Ok(Json(ListTrainSchedulesResponse { stats, results }))
}

/// Create train schedules by batch
#[editoast_derive::route(authz::Role::OperationalStudies)]
#[utoipa::path(
    post, path = "",
    tags = ["timetable", "train_schedule"],
    params(TimetableIdParam),
    request_body = Vec<TrainSchedule>,
    responses(
        (status = 201, description = "The created train schedules", body = Vec<TrainScheduleResponse>)
    )
)]
#[expect(deprecated, reason = "ViewError migration is ongoing")]
pub(in crate::views) async fn create_train_schedules(
    State(db_pool): State<Arc<DbConnectionPool>>,
    Path(TimetableIdParam { id: timetable_id }): Path<TimetableIdParam>,
    Json(train_schedules): Json<Vec<TrainSchedule>>,
) -> Result<impl IntoResponse> {
    let conn = &mut db_pool.get().await?;

    let timetable = Timetable::retrieve_or_fail(conn.clone(), timetable_id, || {
        TimetableError::NotFound { timetable_id }
    })
    .await?;

    if timetable.timetable_type.0 == TimetableType::Hourly {
        let invalid_train_schedules_indices = train_schedules
            .iter()
            .positions(|ts| !is_valid_for_hourly_timetables(ts))
            .collect_vec();

        if !invalid_train_schedules_indices.is_empty() {
            return Err(TimetableError::InvalidPaceInHourlyTimetable {
                indices: invalid_train_schedules_indices,
                timetable_id,
            }
            .into());
        }
    }

    let changesets = train_schedules
        .into_iter()
        .map(TrainScheduleChangeset::from)
        .map(|cs| cs.timetable_id(timetable_id))
        .collect::<Vec<_>>();

    // Create a batch of train schedules
    let train_schedules: Vec<_> = models::TrainSchedule::create_batch(conn, changesets).await?;
    let response: Vec<TrainScheduleResponse> = train_schedules
        .into_iter()
        .map(TrainScheduleResponse::from)
        .collect();

    Ok((StatusCode::CREATED, Json(response)))
}

fn is_valid_for_hourly_timetables(train_schedule: &TrainSchedule) -> bool {
    let Some(paced) = &train_schedule.paced else {
        return false;
    };

    let interval_ms = SignedDuration::from(paced.interval).as_millis() as i64;
    let time_window_ms = SignedDuration::from(paced.time_window).as_millis() as i64;
    let start_time_ms = millisecond::i64::from(train_schedule.train_occurrence.start_time);

    0 <= start_time_ms && start_time_ms < interval_ms && interval_ms <= time_window_ms
}

#[derive(Debug, Default, Clone, Serialize, Deserialize, IntoParams, ToSchema)]
#[into_params(parameter_in = Query)]
pub struct ElectricalProfileSetIdQueryParam {
    electrical_profile_set_id: Option<i64>,
}

/// Retrieve the list of requirements of the timetable (invalid trains are ignored)
#[editoast_derive::route]
#[utoipa::path(
    get, path = "",
    tag = "timetable",
    params(TimetableIdParam, PaginationQueryParams<200>, InfraIdQueryParam, ElectricalProfileSetIdQueryParam),
    responses(
        (status = 200, description = "The paginated list of timetable requirements", body = inline(TrainRequirementsPage)),
    ),
)]
// TODO test the endpoint
#[expect(deprecated, reason = "ViewError migration is ongoing")]
pub(in crate::views) async fn requirements(
    State(AppState {
        db_pool,
        valkey_client,
        config,
        ..
    }): State<AppState>,
    Extension(authn_state): Extension<authentication::State>,
    Extension(core_client): Extension<CoreClient>,
    Path(TimetableIdParam { id: timetable_id }): Path<TimetableIdParam>,
    Query(page_settings): Query<PaginationQueryParams<200>>,
    Query(InfraIdQueryParam { infra_id }): Query<InfraIdQueryParam>,
    Query(ElectricalProfileSetIdQueryParam {
        electrical_profile_set_id,
    }): Query<ElectricalProfileSetIdQueryParam>,
) -> Result<Json<TrainRequirementsPage>> {
    if !matches!(&authn_state, authentication::State::Skip) {
        return Err(AuthorizationError::Forbidden.into());
    }

    let conn = &mut db_pool.get().await?;

    let infra = Infra::retrieve_or_fail(conn.clone(), infra_id, || TimetableError::InfraNotFound {
        infra_id,
    })
    .await?;
    Timetable::exists_or_fail(conn, timetable_id, || TimetableError::NotFound {
        timetable_id,
    })
    .await?;

    let timetable_ids =
        TimetableInheritance::list_timetable_ids_from_root(conn, timetable_id).await?;

    // List trains and paced trains
    let (paced_trains, stats) = models::TrainSchedule::list_paginated(
        conn,
        page_settings
            .into_selection_settings()
            .filter(move || models::TrainSchedule::TIMETABLE_ID.eq_any(timetable_ids.clone()))
            .order_by(move || models::TrainSchedule::ID.asc()),
    )
    .await?;

    let mut exceptions = models::TrainScheduleException::retrieve_exceptions_by_train_schedules(
        conn,
        &paced_trains.iter().map(|pt| pt.id).collect_vec(),
    )
    .await?
    .into_iter()
    .into_group_map_by(|e| e.train_schedule_id);

    let (occurrence_ids, occurrences): (Vec<_>, Vec<_>) = paced_trains
        .iter()
        .flat_map(|train_schedule| {
            let exceptions = exceptions
                .remove(&train_schedule.id)
                .unwrap_or_default()
                .into_iter()
                .map_into()
                .collect_vec();
            train_schedule.iter_occurrences(&exceptions).collect_vec()
        })
        .unzip();

    let simulations = train_simulation_ordered_batch(
        conn,
        valkey_client.clone(),
        core_client.clone(),
        &occurrences,
        &infra,
        electrical_profile_set_id,
        config.app_version.as_deref(),
    )
    .await?
    .into_iter()
    .map(|(sim, _)| Arc::unwrap_or_clone(sim));

    let start_times = occurrences.iter().map(|ts| ts.start_time());
    let train_names = occurrences.iter().map(|ts| ts.train_name.clone());
    let results = build_trains_requirements(
        occurrence_ids.into_iter(),
        start_times,
        simulations,
        train_names,
    )
    .collect();

    Ok(Json(TrainRequirementsPage { results, stats }))
}

fn build_trains_requirements(
    train_ids: impl Iterator<Item = OccurrenceId>,
    start_times: impl Iterator<Item = Offset>,
    simulations: impl Iterator<Item = simulation::Response>,
    train_names: impl Iterator<Item = String>,
) -> impl Iterator<Item = TrainRequirementsById> {
    izip!(train_ids, start_times, simulations, train_names).filter_map(
        |(train_id, start_time, sim, train_name)| {
            let CompleteReportTrain {
                spacing_requirements,
                routing_requirements,
                ..
            } = match sim {
                simulation::Response::Success(SimulationResponseSuccess {
                    final_output, ..
                }) => Some(final_output),
                _ => None,
            }?;
            let train_requirements =
                make_requirements_absolute(start_time, spacing_requirements, routing_requirements);
            Some(TrainRequirementsById {
                train_id: train_id.to_string(),
                spacing_requirements: train_requirements.spacing_requirements,
                routing_requirements: train_requirements.routing_requirements,
                train_name,
            })
        },
    )
}

/// Add the start_time of the occurrence into every requirement time
fn make_requirements_absolute(
    start_time: Offset,
    spacing_requirements: Vec<SpacingRequirement>,
    routing_requirements: Vec<RoutingRequirement>,
) -> TrainRequirements {
    let start_ms = millisecond::i64::from(start_time) as u64;
    TrainRequirements {
        spacing_requirements: spacing_requirements
            .into_iter()
            .map(|mut requirement| {
                requirement.begin_time += start_ms;
                requirement.end_time += start_ms;
                requirement
            })
            .collect(),
        routing_requirements: routing_requirements
            .into_iter()
            .map(|mut requirement| {
                requirement.begin_time += start_ms;
                for zone in &mut requirement.zones {
                    zone.end_time += start_ms;
                }
                requirement
            })
            .collect(),
    }
}

#[derive(Deserialize, ToSchema, Eq, PartialEq)]
#[cfg_attr(test, derive(Serialize))]
pub(in crate::views) struct LocalTrackNamesForm {
    /// A list of key/operational point reference pairs for which local track names should be retrieved from the timetable train schedules paths. The key is an arbitrary string chosen by the client, that will be used in the response to return the corresponding local track names set.
    pub operational_point_references: HashMap<NonBlankString, OperationalPointReference>,
    pub infra_id: i64,
}

/// Retrieve list of local track names for each path step of each train schedule
/// that match the given operational point references list
///
/// TODO: this endpoint uses a HashMap for both its
/// request and response, instead of the ordered list convention used by our other
/// endpoints. This is an intentional experiment and depending on whether
/// this proves easier to work with on the frontend and in editoast, we'll either
/// migrate the other endpoints to this format for consistency or change back the current one to the previous convention.
#[editoast_derive::route]
#[utoipa::path(
    post, path = "",
    tag = "timetable",
    params(TimetableIdParam),
    request_body(
        content = inline(LocalTrackNamesForm),
        description = "The list of operational point references to match",
    ),
    responses(
        (status = 200, description = "For each requested operational point reference, returns under its client-provided key the set of local track names found in the timetable's train schedules path step inputs", body = inline(HashMap<String, HashSet<String>>)),
    ),
)]
#[expect(deprecated, reason = "ViewError migration is ongoing")]
pub(in crate::views) async fn get_local_track_names(
    State(AppState {
        db_pool, openfga, ..
    }): State<AppState>,
    Extension(authn_state): Extension<authentication::State>,
    Path(TimetableIdParam { id: timetable_id }): Path<TimetableIdParam>,
    Json(LocalTrackNamesForm {
        operational_point_references,
        infra_id,
    }): Json<LocalTrackNamesForm>,
) -> Result<Json<HashMap<NonBlankString, HashSet<NonBlankString>>>> {
    v2::infra_privilege_check(
        authz::Infra(infra_id),
        authz::InfraPrivilege::CanRestrictedRead,
    )
    .run::<AuthorizationError, _>(&authn_state.authorizer(&openfga))
    .await?;

    timeout(std::time::Duration::from_secs(240), async move {
        let conn = &mut db_pool.get().await?;

        Timetable::exists_or_fail(conn, timetable_id, || TimetableError::NotFound {
            timetable_id,
        })
        .await?;

        let timetable_ids =
            TimetableInheritance::list_timetable_ids_from_root(conn, timetable_id).await?;

        let train_schedules = models::TrainSchedule::list(
            conn,
            SelectionSettings::new()
                .filter(move || models::TrainSchedule::TIMETABLE_ID.eq_any(timetable_ids.clone())),
        )
        .await?;

        let train_ids = train_schedules.iter().map(|ts| ts.id).collect_vec();

        let mut exceptions =
            TrainScheduleException::retrieve_exceptions_by_train_schedules(conn, &train_ids)
                .await?
                .into_iter()
                // Only consider exceptions that have path and schedule changes,
                // as other types of changes don't impact local track names
                .filter(|e| e.change_groups.path_and_schedule.is_some())
                .map_into::<schemas::TrainScheduleException>()
                .into_group_map_by(|e| e.train_schedule_id);

        let train_occurrences: Vec<_> =
            train_schedules
                .iter()
                .flat_map(|train_schedule| {
                    let ts_exceptions = exceptions.remove(&train_schedule.id).unwrap_or_default();
                    std::iter::once(train_schedule.clone().into_train_occurrence())
                        .chain(ts_exceptions.iter().map(|exception| {
                            train_schedule.apply_train_schedule_exception(exception)
                        }))
                        .collect_vec()
                })
                .collect();

        // Collect local_track_names and deduplicated path locations from train occurrences.
        let local_track_names: HashMap<OperationalPointReference, HashSet<NonBlankString>> =
            train_occurrences
                .into_iter()
                .flat_map(|occurrence| occurrence.path)
                .filter_map(|path_item| match path_item.location {
                    PathItemLocation::OperationalPointPartReference(op_ref) => Some(op_ref),
                    // We ignore track offsets as they don't have associated local track names
                    PathItemLocation::TrackOffset(_) => None,
                })
                .filter_map(|op_ref| Some((op_ref.operational_point, op_ref.local_track_name?)))
                .into_grouping_map()
                .collect::<HashSet<_>>();
        let path_items: HashSet<PathItemLocation> = local_track_names
            .keys()
            .chain(
                // Also include the requested op_refs so the cache resolves them even if no train uses them.
                operational_point_references.values(),
            )
            .cloned()
            .map(|operational_point| {
                PathItemLocation::OperationalPointPartReference(
                    schemas::train_schedule::OperationalPointPartReference {
                        operational_point,
                        local_track_name: None,
                    },
                )
            })
            .collect();

        let op_cache = OperationalPointCache::load_path_items(
            db_pool.get().await?,
            infra_id,
            &path_items.iter().collect_vec(),
        )
        .await?;

        // Resolve op_ref to op id, merging sets when multiple refs point to the same OP.
        let op_id_to_local_track_names: HashMap<NonBlankString, HashSet<NonBlankString>> =
            local_track_names
                .iter()
                .filter_map(|(op_ref, names)| {
                    let op = op_cache.get_from_reference(op_ref)?;
                    Some((NonBlankString::from(&op.id.0), names.clone()))
                })
                .into_grouping_map()
                .reduce(|mut acc, _key, names| {
                    acc.extend(names);
                    acc
                });

        let result: HashMap<NonBlankString, HashSet<NonBlankString>> = operational_point_references
            .into_iter()
            .map(|(key, op_ref)| {
                let track_names = match op_cache.get_from_reference(&op_ref) {
                    Some(op) => op_id_to_local_track_names
                        .get(&op.id.0)
                        .cloned()
                        .unwrap_or_default(),
                    None => local_track_names.get(&op_ref).cloned().unwrap_or_default(),
                };
                (key, track_names)
            })
            .collect();

        #[expect(deprecated, reason = "ViewError migration is ongoing")]
        Ok::<_, crate::error::InternalError>(Json(result))
    })
    .await
    .map_err(|_| TimetableError::Timeout)?
}

#[derive(Serialize, ToSchema)]
#[cfg_attr(test, derive(Deserialize))]
pub(in crate::views) struct TrainRequirementsPage {
    #[schema(value_type = Vec<TrainRequirementsById>)]
    results: Vec<TrainRequirementsById>,
    #[serde(flatten)]
    stats: PaginationStats,
}

#[derive(Debug, Clone)]
pub struct PhysicsConsistParameters {
    pub total_mass: Option<Mass>,
    pub total_length: Option<Length>,
    pub max_speed: Option<Velocity>,
    pub speed_limit_tag: Option<String>,
    pub loading_gauge_type: Option<LoadingGaugeType>,
    pub towed_rolling_stock: Option<TowedRollingStock>,
    pub traction_engine: RollingStock<RollingResistanceRaw>,
}

impl PhysicsConsistParameters {
    pub fn from_traction_engine(traction_engine: RollingStock<RollingResistanceRaw>) -> Self {
        PhysicsConsistParameters {
            max_speed: None,
            total_length: None,
            total_mass: None,
            speed_limit_tag: None,
            loading_gauge_type: None,
            towed_rolling_stock: None,
            traction_engine,
        }
    }

    pub fn compute_length(&self) -> Length {
        let towed_rolling_stock_length = self
            .towed_rolling_stock
            .as_ref()
            .map(|trs| trs.length)
            .unwrap_or_default();

        self.total_length
            .unwrap_or(self.traction_engine.length + towed_rolling_stock_length)
    }

    pub fn compute_max_speed(&self) -> Velocity {
        let max_speeds = [
            self.max_speed,
            self.towed_rolling_stock
                .as_ref()
                .and_then(|towed| towed.max_speed),
            Some(self.traction_engine.max_speed),
        ];
        max_speeds
            .into_iter()
            .flatten()
            .reduce(Velocity::min)
            .unwrap_or(self.traction_engine.max_speed)
    }

    pub fn compute_startup_acceleration(&self) -> Acceleration {
        self.towed_rolling_stock
            .as_ref()
            .map(|towed_rolling_stock| {
                self.traction_engine
                    .startup_acceleration
                    .max(towed_rolling_stock.startup_acceleration)
            })
            .unwrap_or(self.traction_engine.startup_acceleration)
    }

    pub fn compute_comfort_acceleration(&self) -> Acceleration {
        self.towed_rolling_stock
            .as_ref()
            .map(|towed_rolling_stock| {
                self.traction_engine
                    .comfort_acceleration
                    .min(towed_rolling_stock.comfort_acceleration)
            })
            .unwrap_or(self.traction_engine.comfort_acceleration)
    }

    pub fn compute_inertia_coefficient(&self) -> f64 {
        if let (Some(towed_rolling_stock), Some(total_mass)) =
            (self.towed_rolling_stock.as_ref(), self.total_mass)
        {
            let towed_mass = total_mass - self.traction_engine.mass;
            let traction_engine_inertia =
                self.traction_engine.mass * self.traction_engine.inertia_coefficient;
            let towed_inertia = towed_mass * towed_rolling_stock.inertia_coefficient;
            ((traction_engine_inertia + towed_inertia) / total_mass).value
        } else {
            self.traction_engine.inertia_coefficient
        }
    }

    pub fn compute_mass(&self) -> Mass {
        let traction_engine_mass = self.traction_engine.mass;
        let towed_rolling_stock_mass = self
            .towed_rolling_stock
            .as_ref()
            .map(|trs| trs.mass)
            .unwrap_or_default();
        self.total_mass
            .unwrap_or(traction_engine_mass + towed_rolling_stock_mass)
    }

    pub fn compute_rolling_resistance(&self) -> RollingResistanceRaw {
        if let Some(towed_rolling_stock) = self.towed_rolling_stock.as_ref() {
            let traction_engine_rr = &self.traction_engine.rolling_resistance;
            let towed_rs_rr = &towed_rolling_stock.rolling_resistance;
            let traction_engine_mass = self.traction_engine.mass; // kg

            let towed_mass = match self.total_mass {
                Some(total_mass) => total_mass - traction_engine_mass,
                None => towed_rolling_stock.mass,
            }; // kg

            let traction_engine_solid_friction_a = traction_engine_rr.A; // N
            let traction_engine_viscosity_friction_b = traction_engine_rr.B; // N/(m/s)
            let traction_engine_aerodynamic_drag_c = traction_engine_rr.C; // N/(m/s)²

            let towed_solid_friction_a = towed_rs_rr.A * towed_mass; // N
            let towed_viscosity_friction_b = towed_rs_rr.B * towed_mass; // N/(m/s)
            let towed_aerodynamic_drag_c = towed_rs_rr.C * towed_mass; // N/(m/s)²

            let solid_friction_a = traction_engine_solid_friction_a + towed_solid_friction_a; // N
            let viscosity_friction_b =
                traction_engine_viscosity_friction_b + towed_viscosity_friction_b; // N/(m/s)
            let aerodynamic_drag_c = traction_engine_aerodynamic_drag_c + towed_aerodynamic_drag_c; // N/(m/s)²

            RollingResistanceRaw {
                rolling_resistance_type: traction_engine_rr.rolling_resistance_type.clone(),
                A: solid_friction_a,
                B: viscosity_friction_b,
                C: aerodynamic_drag_c,
            }
        } else {
            self.traction_engine.rolling_resistance.clone()
        }
    }

    pub fn compute_const_gamma(&self) -> Acceleration {
        self.towed_rolling_stock
            .as_ref()
            .map(|towed| Acceleration::min(towed.const_gamma, self.traction_engine.const_gamma))
            .unwrap_or_else(|| self.traction_engine.const_gamma)
    }

    pub fn compute_etcs_brake_params(&self) -> Option<&EtcsBrakeParams> {
        // TODO: handle towed rolling-stock when applying ERTMS to that case
        let etcs_brake_params = self.traction_engine.get_etcs_brake_params();
        assert!(
            etcs_brake_params.is_none() || self.towed_rolling_stock.is_none(),
            "ETCS is not handled (yet) for towed rolling-stock"
        );
        etcs_brake_params
    }

    pub fn compute_loading_gauge(&self) -> LoadingGaugeType {
        self.loading_gauge_type
            .unwrap_or(self.traction_engine.loading_gauge)
    }
}

impl From<PhysicsConsistParameters> for PhysicsConsist {
    fn from(params: PhysicsConsistParameters) -> Self {
        let length = params.compute_length();
        let max_speed = params.compute_max_speed();
        let startup_acceleration = params.compute_startup_acceleration();
        let comfort_acceleration = params.compute_comfort_acceleration();
        let inertia_coefficient = params.compute_inertia_coefficient();
        let mass = params.compute_mass();
        let rolling_resistance = params.compute_rolling_resistance();
        let const_gamma = params.compute_const_gamma();
        let etcs_brake_params = params.compute_etcs_brake_params().cloned();

        let traction_engine = params.traction_engine;

        Self {
            effort_curves: traction_engine.effort_curves,
            base_power_class: traction_engine.base_power_class,
            length,
            mass,
            max_speed,
            startup_time: traction_engine.startup_time,
            startup_acceleration,
            comfort_acceleration,
            const_gamma,
            etcs_brake_params,
            inertia_coefficient,
            rolling_resistance,
            power_restrictions: BTreeMap::from_iter(traction_engine.power_restrictions),
            electrical_power_startup_time: traction_engine.electrical_power_startup_time,
            raise_pantograph_time: traction_engine.raise_pantograph_time,
        }
    }
}

#[cfg_attr(test, derive(Serialize))]
#[derive(Deserialize, ToSchema)]
pub(in crate::views) struct TimetableInheritanceForm {
    inner_timetable_ids: HashSet<i64>,
}

/// Set the timetables included in another one
///
/// Replaces all the existing inclusions by the given ones.
///
/// Currently, only train schedule sets can be included so ranges are not supported yet.
#[editoast_derive::route(authz::Role::OperationalStudies)]
#[utoipa::path(
    put, path = "",
    tags = ["timetable"],
    params(TimetableIdParam),
    request_body(content = inline(TimetableInheritanceForm)),
    responses(
        (status = 204, description = "The inner timetables have been included in the outer timetable"),
    ),
)]
#[expect(deprecated, reason = "ViewError migration is ongoing")]
pub(in crate::views) async fn set_inner_timetables(
    State(db_pool): State<Arc<DbConnectionPool>>,
    Path(TimetableIdParam {
        id: outer_timetable_id,
    }): Path<TimetableIdParam>,
    Json(TimetableInheritanceForm {
        inner_timetable_ids,
    }): Json<TimetableInheritanceForm>,
) -> Result<impl IntoResponse> {
    let mut conn = db_pool.get().await?;

    let outer = Timetable::retrieve_or_fail(conn.clone(), outer_timetable_id, || {
        TimetableError::NotFound {
            timetable_id: outer_timetable_id,
        }
    })
    .await?;

    if outer.is_train_schedule_set {
        return Err(TimetableError::InvalidOuter {
            timetable_id: outer_timetable_id,
        }
        .into());
    }

    let inners: Vec<Timetable> = Timetable::retrieve_batch_or_fail(
        &mut conn,
        inner_timetable_ids.iter().copied(),
        |missing| TimetableError::BatchNotFound {
            timetable_ids: missing,
        },
    )
    .await?;

    let invalid_inner_ids: HashSet<i64> = inners
        .iter()
        .filter(|inner| {
            !inner.is_train_schedule_set || inner.timetable_type != outer.timetable_type
        })
        .map(|inner| inner.id)
        .collect();

    if !invalid_inner_ids.is_empty() {
        return Err(TimetableError::InvalidInners {
            inner_ids: invalid_inner_ids,
            outer_id: outer_timetable_id,
        }
        .into());
    }

    TimetableInheritance::set_inner_timetables(&mut conn, outer_timetable_id, inner_timetable_ids)
        .await?;

    Ok(StatusCode::NO_CONTENT)
}

/// Set links between a timetable and train schedule sets
/// If a link already exists, it is ignored
/// If a link exists and is not in the new list, it is removed
#[editoast_derive::route(authz::Role::OperationalStudies)]
#[utoipa::path(
    post, path = "",
    tags = ["timetable", "train_schedule_set"],
    params(TimetableIdParam),
    request_body(content = inline(TrainScheduleSetForm)),
    responses(
        (status = 204, description = "The train schedule set has been linked to the timetable"),
    ),
)]
#[expect(deprecated, reason = "ViewError migration is ongoing")]
pub(in crate::views) async fn set_included_train_schedule_sets(
    State(db_pool): State<Arc<DbConnectionPool>>,
    Path(TimetableIdParam { id: timetable_id }): Path<TimetableIdParam>,
    Json(TrainScheduleSetForm {
        train_schedule_set_ids,
    }): Json<TrainScheduleSetForm>,
) -> Result<impl IntoResponse> {
    let mut conn = db_pool.get().await?;

    Timetable::exists_or_fail(&mut conn, timetable_id, || TimetableError::NotFound {
        timetable_id,
    })
    .await?;

    let _: Vec<_> = TrainScheduleSet::retrieve_batch_or_fail(
        &mut conn,
        train_schedule_set_ids.clone(),
        |missing| TimetableError::TrainScheduleSetsNotFound { ids: missing },
    )
    .await?;

    // Transaction to ensure consistency of modifications
    Timetable::set_included_train_schedule_sets(timetable_id, train_schedule_set_ids, &mut conn)
        .await?;

    Ok(StatusCode::NO_CONTENT)
}

/// Retrieve the list of train schedule sets linked to a timetable
#[editoast_derive::route]
#[utoipa::path(
    get, path = "",
    tags = ["timetable", "train_schedule_set"],
    params(TimetableIdParam),
    responses(
        (status = 200, description = "list of train_schedule_sets linked to a timetable", body = inline(Vec<TrainScheduleSetWithTimetable>)),
    ),
)]
#[expect(deprecated, reason = "ViewError migration is ongoing")]
pub(in crate::views) async fn get_train_schedule_sets_from_timetable(
    State(db_pool): State<Arc<DbConnectionPool>>,
    Path(TimetableIdParam { id: timetable_id }): Path<TimetableIdParam>,
) -> Result<Json<Vec<TrainScheduleSetWithTimetable>>> {
    Timetable::exists_or_fail(&mut db_pool.get().await?, timetable_id, || {
        TimetableError::NotFound { timetable_id }
    })
    .await?;

    let train_schedule_set_ids = Timetable::get_train_schedule_set_ids_from_timetable(
        timetable_id,
        &mut db_pool.get().await?,
    )
    .await?;

    let train_schedule_sets = TrainScheduleSetWithTimetable::retrieve_batch(
        &mut db_pool.get().await?,
        train_schedule_set_ids,
    )
    .await?;

    Ok(Json(train_schedule_sets))
}

#[cfg_attr(test, derive(Serialize))]
#[derive(IntoParams, Deserialize, ToSchema)]
pub(in crate::views) struct TrainScheduleSetForm {
    train_schedule_set_ids: HashSet<i64>,
}

#[cfg(test)]
pub(in crate::views) fn simulation_empty_response(
    path_len: usize,
) -> core_client::simulation::Response {
    use core_client::simulation::CompleteReportTrain;
    use core_client::simulation::ElectricalProfiles;
    use core_client::simulation::ReportTrain;
    use core_client::simulation::SimulationSuccess;
    use core_client::simulation::SpeedLimitProperties;

    let path_item_times: Vec<u64> = (0..).take(path_len).collect();

    core_client::simulation::Response::Success(SimulationSuccess {
        base: ReportTrain {
            positions: vec![0, 500_000, 15_050_000],
            times: vec![0, 30_000, 100_000],
            speeds: vec![],
            energy_consumption: 0.0,
            path_item_times: path_item_times.clone(),
            driver_actions: Default::default(),
        },
        provisional: ReportTrain {
            positions: vec![0, 500_000, 15_050_000],
            times: vec![0, 30_000, 100_000],
            speeds: vec![],
            energy_consumption: 0.0,
            path_item_times: path_item_times.clone(),
            driver_actions: Default::default(),
        },
        final_output: CompleteReportTrain {
            report_train: ReportTrain {
                positions: vec![0, 500_000, 15_050_000],
                times: vec![0, 30_000, 100_000],
                speeds: vec![],
                energy_consumption: 0.0,
                path_item_times,
                driver_actions: Default::default(),
            },
            signal_critical_positions: vec![],
            zone_updates: vec![],
            spacing_requirements: vec![],
            routing_requirements: vec![],
        },
        mrsp: SpeedLimitProperties {
            boundaries: vec![],
            values: vec![],
        },
        electrical_profiles: ElectricalProfiles {
            boundaries: vec![],
            values: vec![],
        },
    })
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use approx::assert_relative_eq;
    use axum::http::StatusCode;
    use core_client::simulation::RoutingZoneRequirement;
    use database::DbConnection;
    use jiff::SignedDuration;
    use models::train_schedule::TrainScheduleChangeset;
    use pretty_assertions::assert_eq;
    use rstest::rstest;
    use schemas::fixtures::simple_rolling_stock;
    use schemas::fixtures::towed_rolling_stock;
    use schemas::rolling_stock::RollingResistanceRaw;
    use schemas::train_schedule::OperationalPointPartReference;
    use schemas::train_schedule::PathItem;
    use schemas::train_schedule::ScheduleItem;
    use serde_json::json;
    use unit_system::units;

    use super::*;
    #[expect(deprecated, reason = "ViewError migration is ongoing")]
    use crate::error::InternalError;
    use crate::fixtures::create_catalog_entry_with_name;
    use crate::fixtures::create_hourly_timetable;
    use crate::fixtures::create_hourly_train_schedule_set;
    use crate::fixtures::create_simple_paced_train;
    use crate::fixtures::create_small_infra;
    use crate::fixtures::create_timetable;
    use crate::fixtures::create_timetable_with_inner_and_trains;
    use crate::fixtures::create_timetable_with_simple_paced_train;
    use crate::fixtures::create_timetable_with_train_schedule_set;
    use crate::fixtures::create_train_schedule_exception;
    use crate::fixtures::create_train_schedule_set;
    use crate::fixtures::simple_paced_train_base;
    use crate::views::test_app;

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn get_unexisting_timetable() {
        let app = test_app!().skip_authz().build();
        app.get(&format!("/timetable/{}/train_schedules", 0))
            .await
            .assert_status_not_found();
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn timetable_post() {
        let app = test_app!().skip_authz().build();
        let pool = app.db_pool();

        let catalog_entry = create_catalog_entry_with_name(&mut pool.get_ok(), "catalog").await;

        // Insert timetable

        let created_timetable: TimetableResult = app
            .post("/timetable")
            .json(&TimetableForm {
                timetable_type: schemas::timetable_type::TimetableType::Hourly,
                is_train_schedule_set: true,
                name: Some("Name".into()),
                catalog_entry_id: Some(catalog_entry.id),
                description: "Description".into(),
                published: true,
            })
            .await
            .assert_status(StatusCode::CREATED)
            .json();

        let expected = TimetableResult {
            id: created_timetable.id,
            timetable_type: schemas::timetable_type::TimetableType::Hourly,
            is_train_schedule_set: true,
            name: Some("Name".into()),
            catalog_entry_id: Some(catalog_entry.id),
            description: "Description".into(),
            published: true,
        };
        assert_eq!(created_timetable, expected);

        let retrieved_timetable = Timetable::retrieve(pool.get_ok(), created_timetable.id)
            .await
            .expect("Failed to retrieve timetable")
            .expect("Timetable not found");
        assert_eq!(TimetableResult::from(retrieved_timetable), expected);
    }

    #[rstest]
    #[case::published_without_catalog_entry(
        json!({ "type": "CALENDAR", "is_train_schedule_set": true, "name": "Name", "published": true }),
        None,
        "editoast:timetable:MissingCatalogEntry")]
    #[case::catalog_entry_without_name(
        json!({ "type": "CALENDAR", "is_train_schedule_set": true }),
        Some("catalog"),
        "editoast:timetable:MissingName")]
    #[case::catalog_entry_without_train_schedule_set(
        json!({ "type": "CALENDAR", "is_train_schedule_set": false, "name": "Name" }),
        Some("catalog"),
        "editoast:timetable:InvalidType")]
    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn timetable_post_fails(
        #[case] mut form: serde_json::Value,
        #[case] catalog_entry_name: Option<&str>,
        #[case] expected_error_type: &str,
    ) {
        let app = test_app!().skip_authz().build();
        let pool = app.db_pool();

        let catalog_entry_id = match catalog_entry_name {
            Some(name) => Some(
                create_catalog_entry_with_name(&mut pool.get_ok(), name)
                    .await
                    .id,
            ),
            None => None,
        };
        form["catalog_entry_id"] = json!(catalog_entry_id);

        #[expect(deprecated, reason = "ViewError migration is ongoing")]
        let response: InternalError = app
            .post("/timetable")
            .json(&form)
            .await
            .assert_status(StatusCode::UNPROCESSABLE_ENTITY)
            .json();
        #[expect(deprecated, reason = "ViewError migration is ongoing")]
        let () = assert_eq!(&response.error_type, expected_error_type);
    }

    #[rstest]
    #[case::empty(json!({}), Some("Name"), "Description", true)]
    #[case::name_null(json!({ "name": null }), None, "Description", true)]
    #[case::all_fields(
        json!({ "name": "Updated name", "description": "Updated description", "published": false }),
        Some("Updated name"), "Updated description", false)]
    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn patch_timetable(
        #[case] patch: serde_json::Value,
        #[case] expected_name: Option<&str>,
        #[case] expected_description: &str,
        #[case] expected_published: bool,
    ) {
        let app = test_app!().skip_authz().build();
        let pool = app.db_pool();

        let initial_catalog_entry =
            create_catalog_entry_with_name(&mut pool.get_ok(), "initial").await;
        let timetable = Timetable::changeset()
            .name(Some("Name".to_owned()))
            .description("Description".to_owned())
            .published(true)
            .catalog_entry_id(Some(initial_catalog_entry.id))
            .create(&mut pool.get_ok())
            .await
            .expect("Failed to create timetable");

        let response: TimetableResult = app
            .patch(format!("/timetable/{}", timetable.id).as_str())
            .json(&patch)
            .await
            .assert_status(StatusCode::OK)
            .json();

        let expected = TimetableResult {
            id: timetable.id,
            timetable_type: timetable.timetable_type.0,
            is_train_schedule_set: timetable.is_train_schedule_set,
            name: expected_name.map(str::to_owned),
            catalog_entry_id: Some(initial_catalog_entry.id),
            description: expected_description.to_owned(),
            published: expected_published,
        };
        assert_eq!(response, expected);

        let updated_timetable = Timetable::retrieve(pool.get_ok(), timetable.id)
            .await
            .expect("Failed to retrieve timetable")
            .expect("Timetable not found");
        assert_eq!(TimetableResult::from(updated_timetable), expected);
    }

    #[rstest]
    #[case::replaced(Some("other"))]
    #[case::removed(None)]
    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn patch_timetable_catalog_entry(#[case] new_catalog_entry_name: Option<&str>) {
        let app = test_app!().skip_authz().build();
        let pool = app.db_pool();

        let initial_catalog_entry =
            create_catalog_entry_with_name(&mut pool.get_ok(), "initial").await;
        let timetable = Timetable::changeset()
            .catalog_entry_id(Some(initial_catalog_entry.id))
            .create(&mut pool.get_ok())
            .await
            .expect("Failed to create timetable");

        let new_catalog_entry_id = match new_catalog_entry_name {
            Some(name) => Some(
                create_catalog_entry_with_name(&mut pool.get_ok(), name)
                    .await
                    .id,
            ),
            None => None,
        };

        let response: TimetableResult = app
            .patch(format!("/timetable/{}", timetable.id).as_str())
            .json(&json!({ "catalog_entry_id": new_catalog_entry_id }))
            .await
            .assert_status(StatusCode::OK)
            .json();
        assert_eq!(response.catalog_entry_id, new_catalog_entry_id);

        let updated_timetable = Timetable::retrieve(pool.get_ok(), timetable.id)
            .await
            .expect("Failed to retrieve timetable")
            .expect("Timetable not found");
        assert_eq!(updated_timetable.catalog_entry_id, new_catalog_entry_id);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn timetable_delete() {
        let app = test_app!().skip_authz().build();
        let pool = app.db_pool();

        let timetable = create_timetable(&mut pool.get_ok()).await;

        app.delete(format!("/timetable/{}", timetable.id).as_str())
            .await
            .assert_status_no_content();

        let exists = Timetable::exists(&mut pool.get_ok(), timetable.id)
            .await
            .expect("Failed to check if timetable exists");

        assert!(!exists);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn get_timetable_train_schedules() {
        let app = test_app!().skip_authz().build();
        let pool = app.db_pool();

        // Setup timetable 1 data
        let (timetable1, train_schedule_set1) =
            create_timetable_with_train_schedule_set(&mut pool.get_ok()).await;

        let train_schedule_t1_1 = simple_paced_train_base();
        let mut train_schedule_t1_2 = simple_paced_train_base();
        train_schedule_t1_2.train_occurrence.start_time += units::millisecond::i64::new(12_000_000);
        train_schedule_t1_2.paced.as_mut().unwrap().time_window =
            SignedDuration::from_mins(120).try_into().unwrap();
        train_schedule_t1_2.paced.as_mut().unwrap().interval =
            SignedDuration::from_secs(30).try_into().unwrap();

        let train_schedules_bases_t1 = vec![train_schedule_t1_1, train_schedule_t1_2];
        let train_schedules_changesets_t1 = train_schedules_bases_t1
            .into_iter()
            .map(TrainScheduleChangeset::from)
            .map(|cs| cs.timetable_id(train_schedule_set1.timetable_id))
            .collect::<Vec<_>>();
        let train_schedules_t1: Vec<_> =
            models::TrainSchedule::create_batch(&mut pool.get_ok(), train_schedules_changesets_t1)
                .await
                .expect("Failed to create train schedules");
        let train_schedule_exception_t1_1 = create_train_schedule_exception(
            &mut pool.get_ok(),
            timetable1.id,
            train_schedules_t1.first().unwrap().id,
            None,
            None,
            None,
        )
        .await;

        let _train_schedule_exception_t1_2 = create_train_schedule_exception(
            &mut pool.get_ok(),
            timetable1.id,
            train_schedules_t1[1].id,
            None,
            None,
            None,
        )
        .await;

        // Setup timetable 2 data
        let (timetable2, train_schedule_set2) =
            create_timetable_with_train_schedule_set(&mut pool.get_ok()).await;
        let mut train_schedule_t2_1 = simple_paced_train_base();
        train_schedule_t2_1.train_occurrence.start_time += units::millisecond::i64::new(12_000_000);
        train_schedule_t2_1.paced.as_mut().unwrap().time_window =
            SignedDuration::from_mins(120).try_into().unwrap();
        train_schedule_t2_1.paced.as_mut().unwrap().interval =
            SignedDuration::from_secs(30).try_into().unwrap();
        let train_schedules_bases_t2 = vec![train_schedule_t2_1];
        let train_schedules_changesets_t2 = train_schedules_bases_t2
            .into_iter()
            .map(TrainScheduleChangeset::from)
            .map(|cs| cs.timetable_id(train_schedule_set2.timetable_id))
            .collect::<Vec<_>>();
        let train_schedules_t2: Vec<_> =
            models::TrainSchedule::create_batch(&mut pool.get_ok(), train_schedules_changesets_t2)
                .await
                .expect("Failed to create train schedules");
        let _train_schedule_exception_t2_1 = create_train_schedule_exception(
            &mut pool.get_ok(),
            timetable2.id,
            train_schedules_t2.first().unwrap().id,
            None,
            None,
            None,
        )
        .await;

        // A train schedule owned directly by the timetable
        let own_train_schedule = create_simple_paced_train(&mut pool.get_ok(), timetable1.id).await;

        let list: ListTrainSchedulesResponse = app
            .get(format!("/timetable/{}/train_schedules", timetable1.id).as_str())
            .await
            .assert_status_ok()
            .json();

        // Check if the timetable has its own train schedule and the two of its train schedule set
        assert_eq!(list.results.len(), 3);
        assert_eq!(
            list.results
                .iter()
                .filter(|result| result.timetable_id == train_schedule_set1.timetable_id)
                .count(),
            2
        );
        assert_eq!(
            list.results
                .iter()
                .filter(|result| result.id == own_train_schedule.id)
                .count(),
            1
        );

        // Check if the first train schedule contains only his own exception
        assert_eq!(
            list.results
                .first()
                .unwrap()
                .clone()
                .train_schedule
                .paced
                .unwrap()
                .exceptions
                .first()
                .unwrap()
                .id
                .unwrap(),
            train_schedule_exception_t1_1.id
        )
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn get_timetable_train_schedule_by_id() {
        let app = test_app!().skip_authz().build();
        let pool = app.db_pool();
        let (timetable, train_schedule_set) =
            create_timetable_with_train_schedule_set(&mut pool.get_ok()).await;
        let train_schedule =
            create_simple_paced_train(&mut pool.get_ok(), train_schedule_set.timetable_id).await;

        let response: TrainScheduleResponse = app
            .get(&format!(
                "/timetable/{}/train_schedules/{}",
                timetable.id, train_schedule.id
            ))
            .await
            .assert_status_ok()
            .json();

        assert_eq!(response.id, train_schedule.id);
        assert_eq!(response.timetable_id, train_schedule_set.timetable_id);
        app.get(&format!(
            "/timetable/{}/train_schedules/{}",
            timetable.id, 0
        ))
        .await
        .assert_status_not_found();
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn get_not_found_timetable_train_schedules() {
        let app = test_app!().skip_authz().build();
        #[expect(deprecated, reason = "ViewError migration is ongoing")]
        let response: InternalError = app
            .get(format!("/timetable/{}/train_schedules", 0).as_str())
            .await
            .assert_status_not_found()
            .json();
        #[expect(deprecated, reason = "ViewError migration is ongoing")]
        let () = assert_eq!(&response.error_type, "editoast:timetable:NotFound");
    }

    /// Build a train schedule
    fn train_schedule(start_time_min: i64, paced: Option<(i64, i64)>) -> TrainSchedule {
        let mut train_schedule = simple_paced_train_base();
        train_schedule.train_occurrence.start_time = units::second::i64::new(start_time_min * 60);
        match paced {
            Some((time_window_min, interval_min)) => {
                let paced = train_schedule.paced.as_mut().unwrap();
                paced.time_window = SignedDuration::from_mins(time_window_min)
                    .try_into()
                    .unwrap();
                paced.interval = SignedDuration::from_mins(interval_min).try_into().unwrap();
            }
            None => train_schedule.paced = None,
        }
        train_schedule
    }

    #[rstest]
    #[case::timetable_not_found(
        TestTimetable::Unknown,
        vec![train_schedule(0, Some((120, 30)))],
        StatusCode::NOT_FOUND,
        "editoast:timetable:NotFound")]
    #[case::unique_train_in_hourly_timetable(
        TestTimetable::Timetable(TimetableType::Hourly),
        vec![train_schedule(5, None)],
        StatusCode::UNPROCESSABLE_ENTITY,
        "editoast:timetable:InvalidPaceInHourlyTimetable")]
    #[case::start_time_out_of_hourly_window(
        TestTimetable::Timetable(TimetableType::Hourly),
        vec![train_schedule(121, Some((120, 30)))],
        StatusCode::UNPROCESSABLE_ENTITY,
        "editoast:timetable:InvalidPaceInHourlyTimetable")]
    #[case::interval_longer_than_time_window(
        TestTimetable::Timetable(TimetableType::Hourly),
        vec![train_schedule(0, Some((30, 60)))],
        StatusCode::UNPROCESSABLE_ENTITY,
        "editoast:timetable:InvalidPaceInHourlyTimetable")]
    #[case::negative_start_time(
        TestTimetable::Timetable(TimetableType::Hourly),
        vec![train_schedule(-60, Some((120, 30)))],
        StatusCode::UNPROCESSABLE_ENTITY,
        "editoast:timetable:InvalidPaceInHourlyTimetable")]
    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn create_train_schedules_fails(
        #[case] timetable: TestTimetable,
        #[case] train_schedules: Vec<TrainSchedule>,
        #[case] expected_status: StatusCode,
        #[case] expected_error: &str,
    ) {
        let app = test_app!().skip_authz().build();
        let pool = app.db_pool();

        let timetable_id = timetable.setup(&mut pool.get_ok()).await;

        #[expect(deprecated, reason = "ViewError migration is ongoing")]
        let response: InternalError = app
            .post(format!("/timetable/{timetable_id}/train_schedules").as_str())
            .json(&train_schedules)
            .await
            .assert_status(expected_status)
            .json();

        #[expect(deprecated, reason = "ViewError migration is ongoing")]
        let () = assert_eq!(&response.error_type, expected_error);
    }

    #[rstest]
    #[case::calendar(
        TimetableType::Calendar,
        vec![train_schedule(0, None), train_schedule(-60, Some((120, 15)))])]
    #[case::hourly(
        TimetableType::Hourly,
        vec![train_schedule(5, Some((120, 30))), train_schedule(5, Some((120, 15)))])]
    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn create_train_schedules_succeeds(
        #[case] timetable_type: TimetableType,
        #[case] train_schedules: Vec<TrainSchedule>,
    ) {
        let app = test_app!().skip_authz().build();
        let pool = app.db_pool();

        let timetable_id = TestTimetable::Timetable(timetable_type)
            .setup(&mut pool.get_ok())
            .await;

        let response: Vec<TrainScheduleResponse> = app
            .post(format!("/timetable/{timetable_id}/train_schedules").as_str())
            .json(&train_schedules)
            .await
            .assert_status(StatusCode::CREATED)
            .json();

        assert_eq!(response.len(), train_schedules.len());
        assert!(
            response
                .iter()
                .all(|train_schedule| train_schedule.timetable_id == timetable_id)
        );

        let settings = SelectionSettings::default()
            .filter(move || models::TrainSchedule::TIMETABLE_ID.eq(timetable_id));
        let list_result = models::TrainSchedule::list(&mut pool.get_ok(), settings)
            .await
            .expect("Failed to fetch train schedules");

        assert_eq!(list_result.len(), train_schedules.len());
    }

    #[test]
    fn make_requirements_absolute_works() {
        let start_time = millisecond::i64::new(30_000);

        let spacing_requirement = SpacingRequirement {
            zone: "ZONE_1".to_string(),
            begin_time: 0,
            end_time: 7,
        };
        let routing_requirement = RoutingRequirement {
            route: "ZONE_2".to_string(),
            begin_time: 12,
            zones: vec![RoutingZoneRequirement {
                zone: "ZONE_3".to_string(),
                entry_detector: "D_1".to_string(),
                exit_detector: "D_2".to_string(),
                switches: {
                    let mut map = HashMap::new();
                    map.insert("S_1".to_string(), "S_2".to_string());
                    map
                },
                end_time: 15,
            }],
        };

        let result = make_requirements_absolute(
            start_time,
            vec![spacing_requirement],
            vec![routing_requirement],
        );

        // Every time is shifted by 30_000 ms (30s).
        let spacing = &result.spacing_requirements[0];
        assert_eq!(spacing.begin_time, 30_000);
        assert_eq!(spacing.end_time, 30_007);

        let routing = &result.routing_requirements[0];
        assert_eq!(routing.begin_time, 30_012);
        assert_eq!(routing.zones[0].end_time, 30_015);
    }

    fn create_physics_consist() -> PhysicsConsistParameters {
        PhysicsConsistParameters {
            total_length: Some(units::meter::new(100.0)),
            total_mass: Some(units::kilogram::new(50000.0)),
            max_speed: Some(units::meter_per_second::new(22.0)),
            speed_limit_tag: None,
            loading_gauge_type: Some(simple_rolling_stock().loading_gauge),
            towed_rolling_stock: Some(towed_rolling_stock()),
            traction_engine: simple_rolling_stock(),
        }
    }

    #[test]
    fn physics_consist_compute_length() {
        let mut physics_consist = create_physics_consist();
        physics_consist.total_length = Some(units::meter::new(100.0));
        physics_consist.traction_engine.length = units::meter::new(40.0);

        // We always take total_length
        assert_eq!(
            physics_consist.compute_length(),
            units::millimeter::new(100000.)
        );

        physics_consist.total_length = None;
        // When no total_length we take towed length + traction_engine length
        assert_eq!(
            physics_consist.compute_length(),
            units::millimeter::new(70000.)
        );

        physics_consist.total_length = None;
        physics_consist.towed_rolling_stock = None;
        // When no user specified length and towed rolling stock, we take traction_engine length
        assert_eq!(
            physics_consist.compute_length(),
            units::millimeter::new(40000.)
        );
    }

    #[test]
    fn physics_consist_compute_mass() {
        let mut physics_consist = create_physics_consist();
        physics_consist.total_mass = Some(units::kilogram::new(50000.0));
        physics_consist.traction_engine.mass = units::kilogram::new(15000.0);

        // We always take total_mass
        assert_eq!(physics_consist.compute_mass(), units::kilogram::new(50000.));

        physics_consist.total_mass = None;
        // When no total_mass we take towed mass + traction_engine mass
        assert_eq!(physics_consist.compute_mass(), units::kilogram::new(65000.));

        physics_consist.total_mass = None;
        physics_consist.towed_rolling_stock = None;
        // When no user specified mass and towed rolling stock, we take traction_engine mass
        assert_eq!(physics_consist.compute_mass(), units::kilogram::new(15000.));
    }

    #[test]
    fn physics_consist_max_speed() {
        // Towed max speed 35
        let mut physics_consist = create_physics_consist();
        physics_consist.max_speed = Some(units::meter_per_second::new(20.0));
        physics_consist.traction_engine.max_speed = units::meter_per_second::new(22.0);

        // We take the smallest max speed
        assert_eq!(
            physics_consist.compute_max_speed(),
            units::meter_per_second::new(20.0)
        );

        physics_consist.max_speed = Some(units::meter_per_second::new(25.0));
        physics_consist.traction_engine.max_speed = units::meter_per_second::new(24.0);

        assert_eq!(
            physics_consist.compute_max_speed(),
            units::meter_per_second::new(24.0)
        );

        physics_consist.max_speed = None;
        assert_eq!(
            physics_consist.compute_max_speed(),
            units::meter_per_second::new(24.0)
        );

        physics_consist.traction_engine.max_speed = units::meter_per_second::new(40.0);
        assert_eq!(
            physics_consist.compute_max_speed(),
            units::meter_per_second::new(35.0)
        );

        physics_consist.towed_rolling_stock = None;
        assert_eq!(
            physics_consist.compute_max_speed(),
            units::meter_per_second::new(40.0)
        );
    }

    #[test]
    fn physics_consist_compute_startup_acceleration() {
        let mut physics_consist = create_physics_consist(); // 0.06

        // We take the biggest
        assert_eq!(
            physics_consist.compute_startup_acceleration(),
            units::meter_per_second_squared::new(0.06)
        );

        physics_consist.towed_rolling_stock = None;
        assert_eq!(
            physics_consist.compute_startup_acceleration(),
            units::meter_per_second_squared::new(0.04)
        );
    }

    #[test]
    fn physics_consist_compute_comfort_acceleration() {
        let mut physics_consist = create_physics_consist(); // 0.2

        // We take the smallest
        assert_eq!(
            physics_consist.compute_comfort_acceleration(),
            units::meter_per_second_squared::new(0.1)
        );

        physics_consist.towed_rolling_stock = None;
        assert_eq!(
            physics_consist.compute_comfort_acceleration(),
            units::meter_per_second_squared::new(0.1)
        );
    }

    #[test]
    fn physics_consist_compute_inertia_coefficient() {
        let mut physics_consist = create_physics_consist();

        assert_relative_eq!(physics_consist.compute_inertia_coefficient(), 1.065);

        physics_consist.towed_rolling_stock = None;
        assert_relative_eq!(physics_consist.compute_inertia_coefficient(), 1.10);
    }

    #[test]
    fn physics_consist_compute_rolling_resistance() {
        let mut physics_consist = create_physics_consist();

        assert_eq!(
            physics_consist.compute_rolling_resistance(),
            RollingResistanceRaw {
                rolling_resistance_type: "davis".to_string(),
                A: units::newton::new(1350.0),
                B: units::kilogram_per_second::new(47.0),
                C: units::kilogram_per_meter::new(2.7),
            }
        );

        physics_consist.towed_rolling_stock = None;
        assert_eq!(
            physics_consist.compute_rolling_resistance(),
            physics_consist.traction_engine.rolling_resistance,
        );
    }

    #[test]
    fn physics_consist_compute_gamma() {
        // Towed const gamma 0.5
        let mut physics_consist = create_physics_consist();
        physics_consist.traction_engine.const_gamma = units::meter_per_second_squared::new(0.4);

        assert_eq!(
            physics_consist.compute_const_gamma(),
            units::meter_per_second_squared::new(0.4)
        );

        physics_consist.traction_engine.const_gamma = units::meter_per_second_squared::new(0.6);
        assert_eq!(
            physics_consist.compute_const_gamma(),
            units::meter_per_second_squared::new(0.5)
        );

        physics_consist.towed_rolling_stock = None;
        assert_eq!(
            physics_consist.compute_const_gamma(),
            units::meter_per_second_squared::new(0.6)
        );
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn set_included_train_schedule_sets() {
        let app = test_app!().skip_authz().build();
        let db_pool = app.db_pool();

        let timetable = create_timetable(&mut db_pool.get().await.unwrap()).await;
        let train_schedule_set = create_train_schedule_set(&mut db_pool.get().await.unwrap()).await;
        let train_schedule_set_id = train_schedule_set.id;
        let train_schedule_set_form = TrainScheduleSetForm {
            train_schedule_set_ids: HashSet::from([train_schedule_set_id]),
        };
        app.post(format!("/timetable/{}/train_schedule_sets", timetable.id).as_str())
            .json(&train_schedule_set_form)
            .await
            .assert_status_no_content();

        let train_schedule_sets: Vec<TrainScheduleSetWithTimetable> = app
            .get(format!("/timetable/{}/train_schedule_sets", timetable.id).as_str())
            .await
            .assert_status_ok()
            .json();
        assert_eq!(train_schedule_sets, vec![train_schedule_set]);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn get_local_track_names_simple_train_schedule() {
        let app = test_app!().skip_authz().build();
        let db_pool = app.db_pool();

        let small_infra = create_small_infra(&mut db_pool.get_ok()).await;

        let (timetable, train_schedule) =
            create_timetable_with_simple_paced_train(&mut db_pool.get().await.unwrap()).await;

        // Paced train stopping at Mid_West_station on the given local track
        let train_schedule_base = |mid_west_track: &str| {
            let mut base = simple_paced_train_base();
            base.train_occurrence.path = vec![
                PathItem {
                    key: "Mid_West_station".into(),
                    location: PathItemLocation::OperationalPointPartReference(
                        OperationalPointPartReference {
                            operational_point: OperationalPointReference::Id {
                                operational_point: "Mid_West_station".into(),
                            },
                            local_track_name: Some(mid_west_track.into()),
                        },
                    ),
                },
                PathItem {
                    key: "Mid_East_station".into(),
                    location: PathItemLocation::OperationalPointPartReference(
                        OperationalPointPartReference {
                            operational_point: OperationalPointReference::Id {
                                operational_point: "Mid_East_station".into(),
                            },
                            local_track_name: Some("East_1".into()),
                        },
                    ),
                },
            ];
            base.train_occurrence.schedule = vec![ScheduleItem::new_with_stop(
                "Mid_West_station",
                SignedDuration::from_secs(0),
            )];
            base
        };

        Changeset::<models::TrainSchedule>::from(train_schedule_base("West_1"))
            .timetable_id(train_schedule.timetable_id)
            .create(&mut db_pool.get().await.unwrap())
            .await
            .expect("Failed to create paced train");
        // A train schedule owned directly by the timetable, at another track of Mid_West_station
        Changeset::<models::TrainSchedule>::from(train_schedule_base("West_2"))
            .timetable_id(timetable.id)
            .create(&mut db_pool.get().await.unwrap())
            .await
            .expect("Failed to create paced train");

        let form = LocalTrackNamesForm {
            operational_point_references: HashMap::from([
                (
                    "Mid_West_station".into(),
                    // MWS is the main code of Mid_West_station — tests cross-reference resolution
                    OperationalPointReference::Domestic {
                        country_code: "FR".into(),
                        main_code: "MWS".into(),
                        secondary_code: Some("BV".into()),
                    },
                ),
                (
                    "8711".into(),
                    // MES is the trigram of Mid_East_station
                    OperationalPointReference::Uic {
                        uic: 8711,
                        secondary_code: Some("BV".into()),
                    },
                ),
                (
                    "Mid_East_station".into(),
                    OperationalPointReference::Id {
                        operational_point: "Mid_East_station".into(),
                    },
                ),
            ]),
            infra_id: small_infra.id,
        };

        let response: HashMap<String, HashSet<String>> = app
            .post(format!("/timetable/{}/path_steps/local_track_names", timetable.id).as_str())
            .json(&form)
            .await
            .assert_status_ok()
            .json();

        assert_eq!(
            response.get("Mid_West_station"),
            Some(&HashSet::from(["West_1".to_string(), "West_2".to_string()]))
        );
        assert_eq!(response.get("8711"), Some(&HashSet::new()));
        assert_eq!(
            response.get("Mid_East_station"),
            Some(&HashSet::from(["East_1".to_string()]))
        );
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn set_included_train_schedule_sets_with_hourly_type() {
        let app = test_app!().skip_authz().build();
        let db_pool = app.db_pool();

        let mut conn = db_pool.get().await.unwrap();

        let timetable = Timetable::changeset()
            .timetable_type(models::timetable_type::TimetableType(
                schemas::timetable_type::TimetableType::Hourly,
            ))
            .create(&mut conn)
            .await
            .expect("Failed to create timetable");

        let train_schedule_set = TrainScheduleSet::create_with_timetable(
            &mut conn,
            Timetable::changeset().name(None).timetable_type(
                models::timetable_type::TimetableType(
                    schemas::timetable_type::TimetableType::Hourly,
                ),
            ),
        )
        .await
        .expect("Failed to create train schedule set");

        let train_schedule_set_id = train_schedule_set.id;
        let train_schedule_set_form = TrainScheduleSetForm {
            train_schedule_set_ids: HashSet::from([train_schedule_set_id]),
        };

        app.post(format!("/timetable/{}/train_schedule_sets", timetable.id).as_str())
            .json(&train_schedule_set_form)
            .await
            .assert_status(StatusCode::NO_CONTENT);

        let train_schedule_sets: Vec<TrainScheduleSetWithTimetable> = app
            .get(format!("/timetable/{}/train_schedule_sets", timetable.id).as_str())
            .await
            .assert_status_ok()
            .json();
        assert_eq!(train_schedule_sets, vec![train_schedule_set]);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn set_included_train_schedule_sets_with_type_mismatch() {
        let app = test_app!().skip_authz().build();
        let db_pool = app.db_pool();

        let mut conn = db_pool.get().await.unwrap();

        let hourly_timetable = Timetable::changeset()
            .timetable_type(models::timetable_type::TimetableType(
                schemas::timetable_type::TimetableType::Hourly,
            ))
            .create(&mut conn)
            .await
            .expect("Failed to create timetable");

        let train_schedule_set = TrainScheduleSet::create_with_timetable(
            &mut conn,
            Timetable::changeset().name(None).timetable_type(
                models::timetable_type::TimetableType(
                    schemas::timetable_type::TimetableType::Calendar,
                ),
            ),
        )
        .await
        .expect("Failed to create train schedule set");

        let train_schedule_set_id = train_schedule_set.id;
        let train_schedule_set_form = TrainScheduleSetForm {
            train_schedule_set_ids: HashSet::from([train_schedule_set_id]),
        };

        #[expect(deprecated, reason = "ViewError migration is ongoing")]
        let response: InternalError = app
            .post(format!("/timetable/{}/train_schedule_sets", hourly_timetable.id).as_str())
            .json(&train_schedule_set_form)
            .await
            .assert_status_internal_server_error()
            .json();

        #[expect(deprecated, reason = "ViewError migration is ongoing")]
        let () = assert_eq!(&response.error_type, "editoast:ModelError");
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn set_included_train_schedule_sets_replaces_the_inclusions() {
        let app = test_app!().skip_authz().build();
        let db_pool = app.db_pool();

        let timetable = create_timetable(&mut db_pool.get_ok()).await;
        let first = create_train_schedule_set(&mut db_pool.get_ok()).await;
        let second = create_train_schedule_set(&mut db_pool.get_ok()).await;
        let third = create_train_schedule_set(&mut db_pool.get_ok()).await;

        app.post(format!("/timetable/{}/train_schedule_sets", timetable.id).as_str())
            .json(&TrainScheduleSetForm {
                train_schedule_set_ids: HashSet::from([first.id, second.id]),
            })
            .await
            .assert_status_no_content();
        let train_schedule_sets: Vec<TrainScheduleSetWithTimetable> = app
            .get(format!("/timetable/{}/train_schedule_sets", timetable.id).as_str())
            .await
            .assert_status_ok()
            .json();
        assert_eq!(
            train_schedule_sets
                .into_iter()
                .map(|set| set.id)
                .collect::<HashSet<_>>(),
            HashSet::from([first.id, second.id])
        );

        // The missing train schedule sets are unlinked, the new ones are linked
        app.post(format!("/timetable/{}/train_schedule_sets", timetable.id).as_str())
            .json(&TrainScheduleSetForm {
                train_schedule_set_ids: HashSet::from([second.id, third.id]),
            })
            .await
            .assert_status_no_content();
        let train_schedule_sets: Vec<TrainScheduleSetWithTimetable> = app
            .get(format!("/timetable/{}/train_schedule_sets", timetable.id).as_str())
            .await
            .assert_status_ok()
            .json();
        assert_eq!(
            train_schedule_sets
                .into_iter()
                .map(|set| set.id)
                .collect::<HashSet<_>>(),
            HashSet::from([second.id, third.id])
        );
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn train_schedule_set_included_in_several_timetables() {
        let app = test_app!().skip_authz().build();
        let db_pool = app.db_pool();

        let timetable = create_timetable(&mut db_pool.get_ok()).await;
        let other_timetable = create_timetable(&mut db_pool.get_ok()).await;
        let train_schedule_set = create_train_schedule_set(&mut db_pool.get_ok()).await;

        app.post(format!("/timetable/{}/train_schedule_sets", timetable.id).as_str())
            .json(&TrainScheduleSetForm {
                train_schedule_set_ids: HashSet::from([train_schedule_set.id]),
            })
            .await
            .assert_status_no_content();
        app.post(format!("/timetable/{}/train_schedule_sets", other_timetable.id).as_str())
            .json(&TrainScheduleSetForm {
                train_schedule_set_ids: HashSet::from([train_schedule_set.id]),
            })
            .await
            .assert_status_no_content();
        // Unlinking it from a timetable keeps it linked to the other one
        app.post(format!("/timetable/{}/train_schedule_sets", timetable.id).as_str())
            .json(&TrainScheduleSetForm {
                train_schedule_set_ids: HashSet::new(),
            })
            .await
            .assert_status_no_content();

        let train_schedule_sets: Vec<TrainScheduleSetWithTimetable> = app
            .get(format!("/timetable/{}/train_schedule_sets", timetable.id).as_str())
            .await
            .assert_status_ok()
            .json();
        assert_eq!(train_schedule_sets, vec![]);
        let train_schedule_sets: Vec<TrainScheduleSetWithTimetable> = app
            .get(format!("/timetable/{}/train_schedule_sets", other_timetable.id).as_str())
            .await
            .assert_status_ok()
            .json();
        assert_eq!(train_schedule_sets, vec![train_schedule_set]);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn get_timetable_with_inners() {
        let app = test_app!().skip_authz().build();
        let db_pool = app.db_pool();

        let (timetable, inner_timetable) =
            create_timetable_with_inner_and_trains(&mut db_pool.get_ok()).await;

        let response: TimetableResponse = app
            .get(format!("/timetable/{}", timetable.id).as_str())
            .await
            .assert_status_ok()
            .json();

        assert_eq!(
            response,
            TimetableResponse {
                timetable: timetable.into(),
                inners: vec![schemas::timetable::InnerTimetable {
                    timetable: inner_timetable.into(),
                    ranges: None,
                }],
                // 1 own train + 2 inherited trains
                train_schedules_count: 3,
            }
        );
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn get_timetable_without_inners() {
        let app = test_app!().skip_authz().build();
        let db_pool = app.db_pool();

        let timetable = create_timetable(&mut db_pool.get_ok()).await;
        create_simple_paced_train(&mut db_pool.get_ok(), timetable.id).await;
        // Another timetable with its own inner and trains, which must not be returned nor counted
        create_timetable_with_inner_and_trains(&mut db_pool.get_ok()).await;

        let response: TimetableResponse = app
            .get(format!("/timetable/{}", timetable.id).as_str())
            .await
            .assert_status_ok()
            .json();

        assert_eq!(
            response,
            TimetableResponse {
                timetable: timetable.into(),
                inners: vec![],
                train_schedules_count: 1,
            }
        );
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn get_timetable_not_found() {
        let app = test_app!().skip_authz().build();

        app.get("/timetable/0").await.assert_status_not_found();
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn list_timetables() {
        let app = test_app!().skip_authz().build();
        let db_pool = app.db_pool();
        let (outer_timetable, inner_timetable) =
            create_timetable_with_inner_and_trains(&mut db_pool.get_ok()).await;

        let response: ListTimetablesResponse =
            app.get("/timetable").await.assert_status_ok().json();

        assert_eq!(response.stats.count, 2);
        assert_eq!(
            response.results,
            vec![
                TimetableResponse {
                    timetable: outer_timetable.into(),
                    inners: vec![schemas::timetable::InnerTimetable {
                        timetable: inner_timetable.clone().into(),
                        ranges: None,
                    }],
                    // 1 own train + 2 inherited trains
                    train_schedules_count: 3,
                },
                TimetableResponse {
                    timetable: inner_timetable.into(),
                    inners: vec![],
                    train_schedules_count: 2,
                },
            ]
        );
    }

    #[rstest]
    #[case::train_schedule_sets("is_train_schedule_set=true", vec!["inner"])]
    #[case::not_train_schedule_sets("is_train_schedule_set=false", vec!["outer"])]
    #[case::published("published=true", vec![])]
    #[case::other_timetable_type("type=HOURLY", vec![])]
    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn list_timetables_filtered(#[case] query: &str, #[case] expected_names: Vec<&str>) {
        let app = test_app!().skip_authz().build();
        let db_pool = app.db_pool();
        create_timetable_with_inner_and_trains(&mut db_pool.get_ok()).await;

        let response: ListTimetablesResponse = app
            .get(format!("/timetable?{query}").as_str())
            .await
            .assert_status_ok()
            .json();

        let names = response
            .results
            .iter()
            .map(|result| result.timetable.name.as_deref().unwrap_or_default())
            .collect_vec();
        assert_eq!(names, expected_names);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn list_timetables_paginated() {
        let app = test_app!().skip_authz().build();
        let db_pool = app.db_pool();
        let (outer_timetable, inner_timetable) =
            create_timetable_with_inner_and_trains(&mut db_pool.get_ok()).await;

        let response: ListTimetablesResponse = app
            .get("/timetable?page=2&page_size=1")
            .await
            .assert_status_ok()
            .json();

        assert_eq!(
            response.stats,
            PaginationStats {
                count: 2,
                page_size: 1,
                page_count: 2,
                current: 2,
                previous: Some(1),
                next: None,
            }
        );
        assert_eq!(response.results.len(), 1);
        // Timetables are sorted by id, so the second page holds the highest one
        assert_eq!(
            response.results[0].timetable.id,
            outer_timetable.id.max(inner_timetable.id)
        );
    }

    const UNKNOWN_TIMETABLE_ID: i64 = -1;

    /// Timetable to set up for a test case
    #[derive(Debug, Clone, Copy)]
    enum TestTimetable {
        /// A timetable id that does not exist in database
        Unknown,
        Timetable(TimetableType),
        TrainScheduleSet(TimetableType),
    }

    impl TestTimetable {
        /// Creates the timetable in database and returns its id
        async fn setup(self, conn: &mut DbConnection) -> i64 {
            match self {
                Self::Unknown => UNKNOWN_TIMETABLE_ID,
                Self::Timetable(TimetableType::Calendar) => create_timetable(conn).await.id,
                Self::Timetable(TimetableType::Hourly) => create_hourly_timetable(conn).await.id,
                Self::TrainScheduleSet(TimetableType::Calendar) => {
                    create_train_schedule_set(conn).await.timetable_id
                }
                Self::TrainScheduleSet(TimetableType::Hourly) => {
                    create_hourly_train_schedule_set(conn).await.timetable_id
                }
            }
        }
    }

    #[rstest]
    #[case::outer_not_found(
        TestTimetable::Unknown,
        TestTimetable::TrainScheduleSet(TimetableType::Calendar),
        StatusCode::NOT_FOUND,
        "editoast:timetable:NotFound"
    )]
    #[case::inner_not_found(
        TestTimetable::Timetable(TimetableType::Calendar),
        TestTimetable::Unknown,
        StatusCode::NOT_FOUND,
        "editoast:timetable:BatchNotFound"
    )]
    #[case::outer_is_train_schedule_set(
        TestTimetable::TrainScheduleSet(TimetableType::Calendar),
        TestTimetable::TrainScheduleSet(TimetableType::Calendar),
        StatusCode::UNPROCESSABLE_ENTITY,
        "editoast:timetable:InvalidOuter"
    )]
    #[case::inner_is_not_train_schedule_set(
        TestTimetable::Timetable(TimetableType::Calendar),
        TestTimetable::Timetable(TimetableType::Calendar),
        StatusCode::UNPROCESSABLE_ENTITY,
        "editoast:timetable:InvalidInners"
    )]
    #[case::calendar_outer_hourly_inner(
        TestTimetable::Timetable(TimetableType::Calendar),
        TestTimetable::TrainScheduleSet(TimetableType::Hourly),
        StatusCode::UNPROCESSABLE_ENTITY,
        "editoast:timetable:InvalidInners"
    )]
    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn set_inner_timetables_fails(
        #[case] outer: TestTimetable,
        #[case] inner: TestTimetable,
        #[case] expected_status: StatusCode,
        #[case] expected_error_type: &str,
    ) {
        let app = test_app!().skip_authz().build();
        let mut conn = app.db_pool().get_ok();
        let outer_timetable_id = outer.setup(&mut conn).await;
        let inner_timetable_id = inner.setup(&mut conn).await;

        #[expect(deprecated, reason = "ViewError migration is ongoing")]
        let response: InternalError = app
            .put(format!("/timetable/{outer_timetable_id}/inners").as_str())
            .json(&TimetableInheritanceForm {
                inner_timetable_ids: HashSet::from([inner_timetable_id]),
            })
            .await
            .assert_status(expected_status)
            .json();
        #[expect(deprecated, reason = "ViewError migration is ongoing")]
        let () = assert_eq!(&response.error_type, expected_error_type);

        let included_timetables = Timetable::list_inners_timetables_batch(
            &mut app.db_pool().get_ok(),
            &[outer_timetable_id],
        )
        .await
        .expect("Failed to retrieve inner timetables")
        .remove(&outer_timetable_id)
        .unwrap_or_default();
        assert!(
            included_timetables.is_empty(),
            "nothing must have been included"
        );
    }

    #[rstest]
    #[case::first_inclusions(&[], &[0, 1])]
    #[case::replace_inclusions(&[0, 1], &[1, 2])]
    #[case::same_inclusion(&[0, 1], &[0, 1])]
    #[case::remove_all_inclusions(&[0, 1], &[])]
    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn set_inner_timetables_succeeds(#[case] initial: &[usize], #[case] new: &[usize]) {
        let app = test_app!().skip_authz().build();
        let mut conn = app.db_pool().get_ok();

        let outer_timetable_id = create_timetable(&mut conn).await.id;
        let train_schedule_set_timetable_ids = [
            create_train_schedule_set(&mut conn).await.timetable_id,
            create_train_schedule_set(&mut conn).await.timetable_id,
            create_train_schedule_set(&mut conn).await.timetable_id,
        ];
        let select = |indexes: &[usize]| {
            indexes
                .iter()
                .map(|index| train_schedule_set_timetable_ids[*index])
                .collect()
        };

        for inners in [initial, new] {
            app.put(format!("/timetable/{outer_timetable_id}/inners").as_str())
                .json(&TimetableInheritanceForm {
                    inner_timetable_ids: select(inners),
                })
                .await
                .assert_status_no_content();

            let included_timetables: HashSet<i64> =
                Timetable::list_inners_timetables_batch(&mut conn, &[outer_timetable_id])
                    .await
                    .expect("Failed to retrieve inner timetables")
                    .remove(&outer_timetable_id)
                    .unwrap_or_default()
                    .into_iter()
                    .map(|inner| inner.timetable.id)
                    .collect();
            assert_eq!(included_timetables, select(inners));
        }
    }
}
