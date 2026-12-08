use super::pagination::PaginatedList as _;
#[expect(deprecated, reason = "ViewError migration is ongoing")]
use crate::error::Result;
use crate::views::pagination::PaginationQueryParams;
use crate::views::pagination::PaginationStats;
use crate::views::path::projection::Intersection;
use crate::views::path::projection::PathProjection;
use authz::Role;
use axum::extract::Json;
use axum::extract::Path;
use axum::extract::Query;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::IntoResponse;
use database::DbConnectionPool;
use editoast_derive::EditoastError;

use models::WorkSchedule;
use models::WorkScheduleGroup;
use models::prelude::*;
use models::work_schedules::WorkScheduleType;
use models::work_schedules::WsGroupError;
use schemas::infra::Direction;
use schemas::infra::TrackRange;
use serde::Deserialize;
use serde::Serialize;
use serde::de::Error as SerdeError;
use std::result::Result as StdResult;
use std::sync::Arc;
use thiserror::Error;
use utoipa::IntoParams;
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(IntoParams, Deserialize)]
pub(in crate::views) struct WorkScheduleGroupIdParam {
    /// A work schedule group ID
    id: i64,
}

#[derive(Debug, Error, EditoastError, derive_more::From)]
#[editoast_error(base_id = "work_schedule")]
enum WorkScheduleError {
    #[error("Name '{name}' already used")]
    #[editoast_error(status = 400)]
    NameAlreadyUsed { name: String },
    #[error("Work schedule group '{id}' not found")]
    #[editoast_error(status = 404)]
    WorkScheduleGroupNotFound { id: i64 },
    #[error(transparent)]
    #[editoast_error(status = 500)]
    Database(models::Error),
}

impl From<WsGroupError> for WorkScheduleError {
    fn from(e: WsGroupError) -> Self {
        match e {
            WsGroupError::NameAlreadyUsed { name } => WorkScheduleError::NameAlreadyUsed { name },
            WsGroupError::Database(e) => WorkScheduleError::Database(e),
        }
    }
}

#[derive(Serialize, Deserialize, ToSchema)]
#[serde(remote = "Self")]
pub(in crate::views) struct WorkScheduleItemForm {
    pub start_date_time: jiff::Timestamp,
    pub end_date_time: jiff::Timestamp,
    pub track_ranges: Vec<TrackRange>,
    pub obj_id: String,
    #[schema(inline)]
    pub work_schedule_type: WorkScheduleType,
}

impl<'de> Deserialize<'de> for WorkScheduleItemForm {
    fn deserialize<D>(deserializer: D) -> StdResult<WorkScheduleItemForm, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let item_form = WorkScheduleItemForm::deserialize(deserializer)?;
        // Check dates
        if item_form.start_date_time >= item_form.end_date_time {
            return Err(SerdeError::custom(format!(
                "The work_schedule start date '{}' must be before the end date '{}'",
                item_form.start_date_time, item_form.end_date_time
            )));
        }
        Ok(item_form)
    }
}

impl Serialize for WorkScheduleItemForm {
    fn serialize<S>(&self, serializer: S) -> StdResult<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        WorkScheduleItemForm::serialize(self, serializer)
    }
}

impl WorkScheduleItemForm {
    pub fn into_work_schedule_changeset(
        self,
        work_schedule_group_id: i64,
    ) -> Changeset<WorkSchedule> {
        WorkSchedule::changeset()
            .start_date_time(self.start_date_time.into())
            .end_date_time(self.end_date_time.into())
            .track_ranges(self.track_ranges)
            .obj_id(self.obj_id)
            .work_schedule_type(self.work_schedule_type)
            .work_schedule_group_id(work_schedule_group_id)
    }
}

/// This structure is used by the post endpoint to create a work schedule
#[derive(Serialize, Deserialize, ToSchema)]
pub(in crate::views) struct WorkScheduleCreateForm {
    work_schedule_group_name: String,
    work_schedules: Vec<WorkScheduleItemForm>,
}

#[derive(Serialize, Deserialize, ToSchema)]
pub(in crate::views) struct WorkScheduleCreateResponse {
    work_schedule_group_id: i64,
}

#[editoast_derive::route]
#[utoipa::path(
    post, path = "",
    tag = "work_schedules",
    request_body = inline(WorkScheduleCreateForm),
    responses(
        (status = 201, body = inline(WorkScheduleCreateResponse), description = "The id of the created work schedule group"),
    )
)]
#[expect(deprecated, reason = "ViewError migration is ongoing")]
pub(in crate::views) async fn create(
    State(db_pool): State<Arc<DbConnectionPool>>,
    Json(WorkScheduleCreateForm {
        work_schedule_group_name,
        work_schedules,
    }): Json<WorkScheduleCreateForm>,
) -> Result<impl IntoResponse> {
    // Create the group (using the method for the create group endpoint)
    let work_schedule_group = create_group(
        State(db_pool.clone()),
        Json(WorkScheduleGroupCreateForm {
            work_schedule_group_name: Some(work_schedule_group_name),
        }),
    )
    .await?;

    let conn = &mut db_pool.get().await?;

    // Create work schedules
    let work_schedules_changesets = work_schedules
        .into_iter()
        .map(|work_schedule| {
            work_schedule.into_work_schedule_changeset(work_schedule_group.work_schedule_group_id)
        })
        .collect::<Vec<_>>();
    let _work_schedules: Vec<_> =
        WorkSchedule::create_batch(conn, work_schedules_changesets).await?;

    Ok((
        StatusCode::CREATED,
        Json(WorkScheduleCreateResponse {
            work_schedule_group_id: work_schedule_group.work_schedule_group_id,
        }),
    ))
}

#[derive(Serialize, Deserialize, ToSchema)]
pub(in crate::views) struct WorkScheduleProjectForm {
    work_schedule_group_id: i64,
    path_track_ranges: Vec<core_client::pathfinding::TrackRange>,
}

/// Represents the projection of a work schedule on a path.
#[derive(Serialize, Deserialize, ToSchema, PartialEq, Debug)]
pub(in crate::views) struct WorkScheduleProjection {
    #[serde(rename = "type")]
    #[schema(inline)]
    /// The type of the work schedule.
    pub work_schedule_type: WorkScheduleType,
    /// The date and time when the work schedule takes effect.
    pub start_date_time: jiff::Timestamp,
    /// The date and time when the work schedule ends.
    pub end_date_time: jiff::Timestamp,
    /// a list of intervals `(a, b)` that represent the projections of the work schedule track ranges:
    /// - `a` is the distance from the beginning of the path to the beginning of the track range
    /// - `b` is the distance from the beginning of the path to the end of the track range
    pub path_position_ranges: Vec<Intersection>,
}

#[editoast_derive::route]
#[utoipa::path(
    post, path = "",
    tag = "work_schedules",
    request_body = inline(WorkScheduleProjectForm),
    responses(
        (
            status = 200,
            body = inline(Vec<WorkScheduleProjection>),
            description = "Returns a list of work schedules whose track ranges intersect the given path"
        ),
    )
)]
#[expect(deprecated, reason = "ViewError migration is ongoing")]
pub(in crate::views) async fn project_path(
    State(db_pool): State<Arc<DbConnectionPool>>,
    Json(WorkScheduleProjectForm {
        work_schedule_group_id,
        path_track_ranges,
    }): Json<WorkScheduleProjectForm>,
) -> Result<Json<Vec<WorkScheduleProjection>>> {
    // get all work_schedule of the group
    let conn = &mut db_pool.get().await?;
    let settings: SelectionSettings<WorkSchedule> = SelectionSettings::new()
        .filter(move || WorkSchedule::WORK_SCHEDULE_GROUP_ID.eq(work_schedule_group_id));
    let work_schedules = WorkSchedule::list(conn, settings).await?;

    let projections = work_schedules
        .into_iter()
        .map(|ws| {
            let ws_track_ranges: Vec<_> = ws
                .clone()
                .track_ranges
                .into_iter()
                .map(|tr| core_client::pathfinding::TrackRange {
                    track_section: tr.track,
                    begin: (tr.begin * 1000.0).round() as u64,
                    end: (tr.end * 1000.0).round() as u64,
                    direction: Direction::StartToStop,
                })
                .collect();

            let path_projection = PathProjection::new(&ws_track_ranges);
            // project this work_schedule on the path
            (ws, path_projection.get_intersections(&path_track_ranges))
        })
        .filter_map(|(ws, path_position_ranges)| {
            if path_position_ranges.is_empty() {
                None
            } else {
                Some(WorkScheduleProjection {
                    work_schedule_type: ws.work_schedule_type,
                    start_date_time: ws.start_date_time.into(),
                    end_date_time: ws.end_date_time.into(),
                    path_position_ranges,
                })
            }
        })
        .collect();
    Ok(Json(projections))
}

#[derive(Serialize, Deserialize, ToSchema)]
pub(in crate::views) struct WorkScheduleGroupCreateForm {
    work_schedule_group_name: Option<String>,
}

#[derive(Serialize, Deserialize, ToSchema)]
pub(in crate::views) struct WorkScheduleGroupCreateResponse {
    work_schedule_group_id: i64,
}

#[editoast_derive::route(Role::Stdcm)]
#[utoipa::path(
    post, path = "",
    tag = "work_schedules",
    request_body = inline(WorkScheduleGroupCreateForm),
    responses(
        (status = 200, body = inline(WorkScheduleGroupCreateResponse), description = "The id of the created work schedule group"),
    )
)]
#[expect(deprecated, reason = "ViewError migration is ongoing")]
pub(in crate::views) async fn create_group(
    State(db_pool): State<Arc<DbConnectionPool>>,
    Json(WorkScheduleGroupCreateForm {
        work_schedule_group_name,
    }): Json<WorkScheduleGroupCreateForm>,
) -> Result<Json<WorkScheduleGroupCreateResponse>> {
    let conn = &mut db_pool.get().await?;
    let group_name = work_schedule_group_name.unwrap_or(Uuid::new_v4().to_string());

    // Create the work_schedule_group
    let work_schedule_group = WorkScheduleGroup::changeset()
        .name(group_name.clone())
        .creation_date(models::Timestamp::now())
        .create(conn)
        .await
        .map_err(WorkScheduleError::from)?;

    Ok(Json(WorkScheduleGroupCreateResponse {
        work_schedule_group_id: work_schedule_group.id,
    }))
}

#[editoast_derive::route(Role::Stdcm)]
#[utoipa::path(
    delete, path = "",
    tag = "work_schedules",
    params(WorkScheduleGroupIdParam),
    responses(
        (status = 204, description = "The work schedule group has been deleted"),
        (status = 404, description = "The work schedule group does not exist"),
    )
)]
#[expect(deprecated, reason = "ViewError migration is ongoing")]
pub(in crate::views) async fn delete_group(
    State(db_pool): State<Arc<DbConnectionPool>>,
    Path(WorkScheduleGroupIdParam { id: group_id }): Path<WorkScheduleGroupIdParam>,
) -> Result<impl IntoResponse> {
    let conn = &mut db_pool.get().await?;
    WorkScheduleGroup::delete_static_or_fail(conn, group_id, || {
        WorkScheduleError::WorkScheduleGroupNotFound { id: group_id }
    })
    .await?;

    Ok(StatusCode::NO_CONTENT)
}

#[editoast_derive::route]
#[utoipa::path(
    get, path = "",
    tag = "work_schedules",
    responses(
        (status = 200, body = Vec<i64>, description = "The existing work schedule group ids"),
    )
)]
#[expect(deprecated, reason = "ViewError migration is ongoing")]
pub(in crate::views) async fn list_groups(
    State(db_pool): State<Arc<DbConnectionPool>>,
) -> Result<Json<Vec<i64>>> {
    let conn = &mut db_pool.get().await?;

    let selection_setting = SelectionSettings::new();
    let work_schedule_group_ids = WorkScheduleGroup::list(conn, selection_setting)
        .await?
        .iter()
        .map(|group| group.id)
        .collect::<Vec<i64>>();

    Ok(Json(work_schedule_group_ids))
}

#[editoast_derive::route(Role::OperationalStudies)]
#[utoipa::path(
    put, path = "",
    tag = "work_schedules",
    request_body = Vec<WorkScheduleItemForm>,
    params(WorkScheduleGroupIdParam),
    responses(
        (status = 200, description = "The work schedules have been created", body = Vec<WorkSchedule>),
        (status = 404, description = "Work schedule group not found"),
    )
)]
#[expect(deprecated, reason = "ViewError migration is ongoing")]
pub(in crate::views) async fn put_in_group(
    State(db_pool): State<Arc<DbConnectionPool>>,
    Path(WorkScheduleGroupIdParam { id: group_id }): Path<WorkScheduleGroupIdParam>,
    Json(work_schedules): Json<Vec<WorkScheduleItemForm>>,
) -> Result<Json<Vec<WorkSchedule>>> {
    let conn = &mut db_pool.get().await?;

    conn.transaction(|conn| {
        Box::pin(async move {
            // Check that the group exists
            WorkScheduleGroup::retrieve_or_fail(conn.clone(), group_id, || {
                WorkScheduleError::WorkScheduleGroupNotFound { id: group_id }
            })
            .await?;

            // Create work schedules
            let work_schedules_changesets = work_schedules
                .into_iter()
                .map(|work_schedule| work_schedule.into_work_schedule_changeset(group_id))
                .collect::<Vec<_>>();
            let work_schedules =
                WorkSchedule::create_batch(&mut conn.clone(), work_schedules_changesets).await?;

            Ok(Json(work_schedules))
        })
    })
    .await
}

#[derive(Serialize, ToSchema)]
#[cfg_attr(test, derive(Deserialize))]
pub(in crate::views) struct GroupContentResponse {
    #[schema(value_type = Vec<WorkSchedule>)]
    results: Vec<WorkSchedule>,
    #[serde(flatten)]
    stats: PaginationStats,
}

#[editoast_derive::route]
#[utoipa::path(
    get, path = "",
    tag = "work_schedules",
    params(PaginationQueryParams<100>, WorkScheduleGroupIdParam),
    responses(
        (status = 200, description = "The work schedules in the group", body = inline(GroupContentResponse)),
        (status = 404, description = "Work schedule group not found"),
    )
)]
#[expect(deprecated, reason = "ViewError migration is ongoing")]
pub(in crate::views) async fn get_group(
    State(db_pool): State<Arc<DbConnectionPool>>,
    Path(WorkScheduleGroupIdParam { id: group_id }): Path<WorkScheduleGroupIdParam>,
    Query(pagination_params): Query<PaginationQueryParams<100>>,
) -> Result<Json<GroupContentResponse>> {
    let settings = pagination_params
        .into_selection_settings()
        .filter(move || WorkSchedule::WORK_SCHEDULE_GROUP_ID.eq(group_id))
        .order_by(move || WorkSchedule::ID.asc());

    let conn = &mut db_pool.get().await?;

    // Check that the group exists
    WorkScheduleGroup::retrieve_or_fail(conn.clone(), group_id, || {
        WorkScheduleError::WorkScheduleGroupNotFound { id: group_id }
    })
    .await?;

    let (work_schedules, stats) = WorkSchedule::list_paginated(conn, settings).await?;

    Ok(Json(GroupContentResponse {
        results: work_schedules,
        stats,
    }))
}

#[cfg(test)]
pub mod tests {
    use jiff::civil::DateTime;
    use jiff::tz::TimeZone;
    use pretty_assertions::assert_eq;
    use rstest::rstest;
    use serde_json::json;

    use super::*;
    use crate::fixtures::create_work_schedules_fixture_set;
    use crate::views::test_app;

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn work_schedule_create() {
        // GIVEN
        let app = test_app!().skip_authz().build();
        let pool = app.db_pool();

        let work_schedule_response = app
            .post("/work_schedules")
            .json(&json!({
                "work_schedule_group_name": "work schedule group name",
                "work_schedules": [{
                    "start_date_time": "2024-01-01T08:00:00Z",
                    "end_date_time": "2024-01-01T09:00:00Z",
                    "track_ranges": [],
                    "obj_id": "work_schedule_obj_id",
                    "work_schedule_type": "CATENARY"
                }]
            }))
            .await
            .assert_status(StatusCode::CREATED)
            .json::<WorkScheduleCreateResponse>();

        // THEN
        let created_group = WorkScheduleGroup::retrieve(
            pool.get_ok(),
            work_schedule_response.work_schedule_group_id,
        )
        .await
        .expect("Failed to retrieve work schedule group");
        assert!(created_group.is_some());
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn work_schedule_create_fail_start_date_after_end_date() {
        let app = test_app!().skip_authz().build();

        app.post("/work_schedules")
            .json(&json!({
                "work_schedule_group_name": "work schedule group name",
                "work_schedules": [{
                    "start_date_time": "2024-01-01T08:00:00Z",
                    "end_date_time": "2024-01-01T07:00:00Z",
                    "track_ranges": [],
                    "obj_id": "work_schedule_obj_id",
                    "work_schedule_type": "CATENARY"
                }]
            }))
            .await
            .assert_status_unprocessable_entity();
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn work_schedule_create_fail_name_already_used() {
        // GIVEN
        let app = test_app!().skip_authz().build();
        let pool = app.db_pool();

        WorkScheduleGroup::changeset()
            .name("duplicated work schedule group name".to_string())
            .creation_date(models::Timestamp::now())
            .create(&mut pool.get_ok())
            .await
            .expect("Failed to create work schedule group");

        #[expect(deprecated, reason = "ViewError migration is ongoing")]
        let work_schedule_response = app
            .post("/work_schedules")
            .json(&json!({
                "work_schedule_group_name": "duplicated work schedule group name",
                "work_schedules": [{
                    "start_date_time": "2024-01-01T08:00:00Z",
                    "end_date_time": "2024-01-01T09:00:00Z",
                    "track_ranges": [],
                    "obj_id": "work_schedule_obj_id",
                    "work_schedule_type": "CATENARY"
                }]
            }))
            .await
            .assert_status_bad_request()
            .json::<crate::error::InternalError>();

        #[expect(deprecated, reason = "ViewError migration is ongoing")]
        let () = assert_eq!(
            &work_schedule_response.error_type,
            "editoast:work_schedule:NameAlreadyUsed"
        );
    }

    #[rstest]
    #[case::one_work_schedule_with_two_track_ranges(
        vec![
            vec![
                TrackRange::new("a", 0.0, 100.0),
                TrackRange::new("b", 0.0, 50.0),
            ]
        ],
        vec![
            vec![(0, 150000)],
        ]
    )]
    #[case::one_work_schedule_with_two_disjoint_track_ranges(
        vec![
            vec![
                TrackRange::new("a", 0.0, 100.0),
                TrackRange::new("d", 0.0, 100.0),
            ]
        ],
        vec![
            vec![(0, 100000), (300000, 400000)],
        ]
    )]
    #[case::one_work_schedule_but_no_intersection(
        vec![
            vec![
                TrackRange::new("d", 100.0, 150.0),
            ]
        ],
        vec![]
    )]
    #[case::two_work_schedules(
        vec![
            vec![
                TrackRange::new("a", 0.0, 100.0),
                TrackRange::new("c", 50.0, 100.0),
            ],
            vec![TrackRange::new("d", 50.0, 100.0)],
        ],
        vec![
            vec![(0, 100000), (250000, 300000)],
            vec![(350000, 400000)]
        ],
    )]
    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn work_schedule_project_path_on_ws_group(
        #[case] work_schedule_track_ranges: Vec<Vec<TrackRange>>,
        #[case] expected_path_position_ranges: Vec<Vec<(u64, u64)>>,
    ) {
        // GIVEN
        let app = test_app!().skip_authz().build();
        let pool = app.db_pool();
        let conn = &mut pool.get_ok();

        // create work schedules
        let working_schedules_changeset = work_schedule_track_ranges
            .into_iter()
            .enumerate()
            .map(|(index, track_ranges)| {
                let start_date_time =
                    DateTime::new(2024, 1, (index + 1).try_into().unwrap(), 0, 0, 0, 0)
                        .unwrap()
                        .to_zoned_datetime(TimeZone::UTC)
                        .unwrap()
                        .timestamp()
                        .into();
                let end_date_time =
                    DateTime::new(2024, 1, (index + 2).try_into().unwrap(), 0, 0, 0, 0)
                        .unwrap()
                        .to_zoned_datetime(TimeZone::UTC)
                        .unwrap()
                        .timestamp()
                        .into();
                WorkSchedule::changeset()
                    .start_date_time(start_date_time)
                    .end_date_time(end_date_time)
                    .track_ranges(track_ranges)
                    .obj_id(format!("work_schedule_{index}"))
                    .work_schedule_type(WorkScheduleType::Track)
            })
            .collect();

        let (work_schedule_group, work_schedules) =
            create_work_schedules_fixture_set(conn, working_schedules_changeset).await;

        let work_schedule_project_response = app
            .post("/work_schedules/project_path")
            .json(&json!({
                "work_schedule_group_id": work_schedule_group.id,
                "path_track_ranges": [
                    {
                        "track_section": "a",
                        "begin": 0,
                        "end": 100000,
                        "direction": "START_TO_STOP"
                    },
                    {
                        "track_section": "b",
                        "begin": 0,
                        "end": 100000,
                        "direction": "START_TO_STOP"
                    },
                    {
                        "track_section": "c",
                        "begin": 0,
                        "end": 100000,
                        "direction": "START_TO_STOP"
                    },
                    {
                        "track_section": "d",
                        "begin": 0,
                        "end": 100000,
                        "direction": "START_TO_STOP"
                    }
                ]
            }))
            .await
            .assert_status_ok()
            .json::<Vec<WorkScheduleProjection>>();

        // THEN
        let expected: Vec<WorkScheduleProjection> = expected_path_position_ranges
            .into_iter()
            .enumerate()
            .map(|(index, position_ranges)| WorkScheduleProjection {
                work_schedule_type: work_schedules[index].work_schedule_type,
                start_date_time: work_schedules[index].start_date_time.into(),
                end_date_time: work_schedules[index].end_date_time.into(),
                path_position_ranges: position_ranges
                    .into_iter()
                    .map(Intersection::from)
                    .collect(),
            })
            .collect();

        assert_eq!(work_schedule_project_response, expected);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn work_schedule_endpoints_workflow() {
        let app = test_app!().skip_authz().build();

        // Create a new group
        let create_group_request = app.post("/work_schedules/group").json(&json!({}));
        let group_creation_response = (create_group_request)
            .await
            .assert_status_ok()
            .json::<WorkScheduleGroupCreateResponse>();
        let group_id = group_creation_response.work_schedule_group_id;
        let work_schedule_url = format!("/work_schedules/group/{group_id}");

        // Add a work schedule
        let ref_obj_id = Uuid::new_v4().to_string();
        app.put(&work_schedule_url)
            .json(&json!([{
                    "start_date_time": "2024-01-01T08:00:00Z",
                    "end_date_time": "2024-01-01T09:00:00Z",
                    "track_ranges": [],
                    "obj_id": ref_obj_id,
                    "work_schedule_type": "CATENARY"
                }]
            ))
            .await
            .assert_status_ok();

        // Get the content of the group
        let response = app
            .get(&work_schedule_url)
            .await
            .assert_status_ok()
            .json::<GroupContentResponse>();
        let work_schedules = response.results;
        assert_eq!(1, work_schedules.len());
        assert_eq!(ref_obj_id, work_schedules[0].obj_id);

        // Delete it
        app.delete(&work_schedule_url)
            .await
            .assert_status_no_content();

        // Try to access it
        app.get(&work_schedule_url).await.assert_status_not_found();
    }
}
