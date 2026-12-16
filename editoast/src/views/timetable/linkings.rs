use std::collections::HashMap;

use super::AppState;
use axum::Json;
use axum::extract::Path;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::IntoResponse;
use derive_more::From;
use editoast_derive::ViewError;
use itertools::Itertools as _;
use models::Timetable;
use models::TrainSchedule;
use models::TrainScheduleLinking;
use models::prelude::*;
use models::train_schedule_linking::TrainScheduleLinkingChangeset;
use schemas::timetable_type::TimetableType;
use serde::Deserialize;
use serde::Serialize;
use thiserror::Error;
use utoipa::ToSchema;

use crate::views::DatabaseError;
use crate::views::timetable::TimetableIdParam;
use crate::views::timetable::TimetableNotFound;

#[editoast_derive::title_variants]
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize, ToSchema)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum LinkingOccurrenceId {
    Unique {
        train_schedule_id: i64,
        train_schedule_instance_index: Option<i64>,
    },
    PacedOccurrence {
        train_schedule_id: i64,
        occurrence_index: i64,
        train_schedule_instance_index: Option<i64>,
    },
    AddedException {
        train_schedule_id: i64,
        added_exception_id: i64,
        train_schedule_instance_index: Option<i64>,
    },
}

impl LinkingOccurrenceId {
    pub fn train_schedule_id(&self) -> i64 {
        match self {
            LinkingOccurrenceId::Unique {
                train_schedule_id, ..
            } => *train_schedule_id,
            LinkingOccurrenceId::PacedOccurrence {
                train_schedule_id, ..
            } => *train_schedule_id,
            LinkingOccurrenceId::AddedException {
                train_schedule_id, ..
            } => *train_schedule_id,
        }
    }
    pub fn train_schedule_instance_index(&self) -> Option<i64> {
        match self {
            LinkingOccurrenceId::Unique {
                train_schedule_instance_index,
                ..
            } => *train_schedule_instance_index,
            LinkingOccurrenceId::PacedOccurrence {
                train_schedule_instance_index,
                ..
            } => *train_schedule_instance_index,
            LinkingOccurrenceId::AddedException {
                train_schedule_instance_index,
                ..
            } => *train_schedule_instance_index,
        }
    }
    pub fn occurrence_index(&self) -> Option<i64> {
        match self {
            LinkingOccurrenceId::PacedOccurrence {
                occurrence_index, ..
            } => Some(*occurrence_index),
            _ => None,
        }
    }
    pub fn added_exception_id(&self) -> Option<i64> {
        match self {
            LinkingOccurrenceId::AddedException {
                added_exception_id, ..
            } => Some(*added_exception_id),
            _ => None,
        }
    }
}

fn get_linking_occurrence_id(
    train_schedule_id: i64,
    occurrence_index: Option<i64>,
    added_exception_id: Option<i64>,
    train_schedule_instance_index: Option<i64>,
) -> LinkingOccurrenceId {
    match (occurrence_index, added_exception_id) {
        (None, None) => LinkingOccurrenceId::Unique {
            train_schedule_id,
            train_schedule_instance_index,
        },
        (Some(occurrence_index), None) => LinkingOccurrenceId::PacedOccurrence {
            train_schedule_id,
            occurrence_index,
            train_schedule_instance_index,
        },
        (None, Some(added_exception_id)) => LinkingOccurrenceId::AddedException {
            train_schedule_id,
            added_exception_id,
            train_schedule_instance_index,
        },
        (Some(_), Some(_)) => {
            unreachable!("A train can't be both a regular occurrence and an added exception")
        }
    }
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize, ToSchema)]
pub struct LinkingResponse {
    pub id: i64,
    pub source: LinkingOccurrenceId,
    pub target: LinkingOccurrenceId,
}

impl From<TrainScheduleLinking> for LinkingResponse {
    fn from(linking: TrainScheduleLinking) -> Self {
        LinkingResponse {
            id: linking.id,
            source: get_linking_occurrence_id(
                linking.source_train_schedule_id,
                linking.source_occurrence_index,
                linking.source_added_exception_id,
                linking.source_train_schedule_instance_index,
            ),
            target: get_linking_occurrence_id(
                linking.target_train_schedule_id,
                linking.target_occurrence_index,
                linking.target_added_exception_id,
                linking.target_train_schedule_instance_index,
            ),
        }
    }
}

// Errors

#[derive(Debug, Error, ViewError, From)]
pub(in crate::views) enum ListLinkingsError {
    #[error(transparent)]
    TimetableNotFound(
        #[from]
        #[view_error]
        TimetableNotFound,
    ),
    #[error(transparent)]
    #[from(database::DatabaseError, database::DatabasePoolError, models::Error)]
    Database(#[view_error] DatabaseError),
}

#[derive(Debug, Error, ViewError, From)]
#[view_error(path = train_schedule_linking)]
pub(in crate::views) enum CreateLinkingsError {
    #[error(transparent)]
    TimetableNotFound(
        #[from]
        #[view_error]
        TimetableNotFound,
    ),
    #[error("Occurrence {occurrence} is already used as a source.")]
    #[view_error(status = CONFLICT, context)]
    SourceAlreadyUsed { occurrence: String },
    #[error("Occurrence {occurrence} is already used as a target.")]
    #[view_error(status = CONFLICT, context)]
    TargetAlreadyUsed { occurrence: String },
    #[error(
        "Timetable {timetable_id} has type {timetable_type}, so it can't have occurrences with train_schedule_instance_index"
    )]
    #[view_error(status = CONFLICT, context)]
    RequestIncompatibleWithTimetableType {
        timetable_id: i64,
        timetable_type: TimetableType,
    },
    #[error("Some train schedules could not be found")]
    #[view_error(status = NOT_FOUND, context)]
    TrainSchedulesNotFound { ids: Vec<i64> },
    #[error(
        "Train schedules {source_train_schedule_id} and {target_train_schedule_id} have different time windows, they can't be linked in an hourly timetable."
    )]
    #[view_error(status = CONFLICT, context)]
    DifferentPacedTrainTimeWindows {
        source_train_schedule_id: i64,
        target_train_schedule_id: i64,
    },
    #[error("{0}")]
    #[from(database::DatabaseError, database::DatabasePoolError)]
    Database(
        #[source]
        #[view_error]
        DatabaseError,
    ),
}

impl From<models::Error> for CreateLinkingsError {
    fn from(err: models::Error) -> Self {
        match err {
            models::Error::UniqueViolation {
                constraint, value, ..
            } if constraint == "unique_source" => Self::SourceAlreadyUsed {
                occurrence: format!(
                    "(timetable_id, train_schedule_id, occurrence_index, added_exception_id, train_schedule_instance_index) = ({value})"
                ),
            },
            models::Error::UniqueViolation {
                constraint, value, ..
            } if constraint == "unique_target" => Self::TargetAlreadyUsed {
                occurrence: format!(
                    "(timetable_id, train_schedule_id, occurrence_index, added_exception_id, train_schedule_instance_index) = ({value})"
                ),
            },
            err => Self::Database(err.into()),
        }
    }
}

#[derive(Debug, Error, ViewError, From)]
#[view_error(path = train_schedule_linking)]
pub(in crate::views) enum DeleteLinkingsError {
    #[error("{count} linking(s) could not be found")]
    #[view_error(status = NOT_FOUND, context)]
    NotFoundInBatch { count: usize },
    #[error(transparent)]
    #[from(database::DatabaseError, database::DatabasePoolError, models::Error)]
    Database(#[view_error] DatabaseError),
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize, ToSchema)]
pub struct ListLinkingsQuery {
    pub timetable_id: i64,
    #[schema(max_items = 200)]
    pub train_schedules: Vec<i64>,
}

/// List train schedule linkings whose target or source is part of the input train schedules
#[editoast_derive::route(authz::Role::OperationalStudies)]
#[utoipa::path(
    post, path = "",
    tag = "linkings",
    request_body = inline(ListLinkingsQuery),
    responses(
        (status = 200, description = "The linkings for a given timetable and given train schedules.", body = inline(Vec<LinkingResponse>)),
        ListLinkingsError
    ),
)]
pub(in crate::views) async fn list(
    State(AppState { db_pool, .. }): State<AppState>,
    Json(ListLinkingsQuery {
        timetable_id,
        train_schedules,
    }): Json<ListLinkingsQuery>,
) -> Result<Json<Vec<LinkingResponse>>, ListLinkingsError> {
    use database::tables::train_schedule_linking::dsl;
    use diesel::BoolExpressionMethods as _;
    use diesel::prelude::*;
    use models::prelude::*;

    let conn = &mut db_pool.get().await?;
    Timetable::exists_or_fail(conn, timetable_id, || {
        ListLinkingsError::from(TimetableNotFound { timetable_id })
    })
    .await?;

    let settings = SelectionSettings::new()
        .filter(move || TrainScheduleLinking::TIMETABLE_ID.eq(timetable_id))
        .filter(move || {
            FilterSetting::<TrainScheduleLinking>::new(
                dsl::source_train_schedule_id
                    .eq_any(train_schedules.clone())
                    .or(dsl::target_train_schedule_id.eq_any(train_schedules.clone())),
            )
        });
    let linkings = TrainScheduleLinking::list(conn, settings).await?;
    Ok(Json(linkings.into_iter().map_into().collect()))
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize, ToSchema)]
pub struct LinkingCreateForm {
    pub source: LinkingOccurrenceId,
    pub target: LinkingOccurrenceId,
}

impl From<LinkingCreateForm> for TrainScheduleLinkingChangeset {
    fn from(LinkingCreateForm { source, target }: LinkingCreateForm) -> Self {
        TrainScheduleLinking::changeset()
            .source_train_schedule_id(source.train_schedule_id())
            .source_occurrence_index(source.occurrence_index())
            .source_added_exception_id(source.added_exception_id())
            .source_train_schedule_instance_index(source.train_schedule_instance_index())
            .target_train_schedule_id(target.train_schedule_id())
            .target_occurrence_index(target.occurrence_index())
            .target_added_exception_id(target.added_exception_id())
            .target_train_schedule_instance_index(target.train_schedule_instance_index())
    }
}

/// Create linkings in batch
#[editoast_derive::route(authz::Role::OperationalStudies)]
#[utoipa::path(
    post, path = "",
    tag = "linkings",
    params(TimetableIdParam),
    request_body = Vec<LinkingCreateForm>,
    responses(
        (status = 201, description = "Linkings created", body = inline(Vec<LinkingResponse>)),
        CreateLinkingsError
    ),
)]
pub(in crate::views) async fn create(
    State(AppState { db_pool, .. }): State<AppState>,
    Path(TimetableIdParam { id: timetable_id }): Path<TimetableIdParam>,
    Json(linking_forms): Json<Vec<LinkingCreateForm>>,
) -> Result<impl IntoResponse, CreateLinkingsError> {
    let conn = &mut db_pool.get().await?;

    let timetable = Timetable::retrieve_or_fail(conn.clone(), timetable_id, || {
        CreateLinkingsError::from(TimetableNotFound { timetable_id })
    })
    .await?;

    if timetable.timetable_type.0 == TimetableType::Hourly
        || timetable.timetable_type.0 == TimetableType::Calendar
    {
        for linking in &linking_forms {
            if linking.source.train_schedule_instance_index().is_some()
                || linking.target.train_schedule_instance_index().is_some()
            {
                return Err(CreateLinkingsError::RequestIncompatibleWithTimetableType {
                    timetable_id: timetable.id,
                    timetable_type: *timetable.timetable_type,
                });
            }
        }
    }

    let train_schedule_ids =
        linking_forms
            .clone()
            .into_iter()
            .flat_map(|LinkingCreateForm { source, target }| {
                [source.train_schedule_id(), target.train_schedule_id()]
            });

    let train_schedules: HashMap<_, _> =
        TrainSchedule::retrieve_batch_with_key_or_fail(conn, train_schedule_ids, |missing| {
            CreateLinkingsError::TrainSchedulesNotFound {
                ids: missing.into_iter().collect(),
            }
        })
        .await?;

    // In an hourly timetable, throw an error if both missions have different time windows
    if timetable.timetable_type.0 == TimetableType::Hourly {
        for LinkingCreateForm { source, target } in &linking_forms {
            let source_train_schedule_id = source.train_schedule_id();
            let source_train_schedule = &train_schedules[&source_train_schedule_id];
            let target_train_schedule_id = target.train_schedule_id();
            let target_train_schedule = &train_schedules[&target_train_schedule_id];

            if source_train_schedule.time_window != target_train_schedule.time_window {
                return Err(CreateLinkingsError::DifferentPacedTrainTimeWindows {
                    source_train_schedule_id,
                    target_train_schedule_id,
                });
            }
        }
    }

    let changesets: Vec<TrainScheduleLinkingChangeset> = linking_forms
        .into_iter()
        .map_into()
        .map(|linking: TrainScheduleLinkingChangeset| linking.timetable_id(timetable_id))
        .collect();
    let linkings: Vec<TrainScheduleLinking> =
        TrainScheduleLinking::create_batch(conn, changesets).await?;
    let response: Vec<LinkingResponse> = linkings.into_iter().map_into().collect();
    Ok((StatusCode::CREATED, Json(response)))
}

/// Delete linkings in batch
#[editoast_derive::route(authz::Role::OperationalStudies)]
#[utoipa::path(
    post, path = "",
    tag = "linkings",
    request_body = Vec<i64>,
    responses(
        (status = 204, description = "Linkings deleted"),
        DeleteLinkingsError
    ),
)]
pub(in crate::views) async fn delete(
    State(AppState { db_pool, .. }): State<AppState>,
    Json(linking_ids): Json<Vec<i64>>,
) -> Result<impl IntoResponse, DeleteLinkingsError> {
    let conn = &mut db_pool.get().await?;

    TrainScheduleLinking::delete_batch_or_fail(conn, linking_ids, |count| {
        DeleteLinkingsError::NotFoundInBatch { count }
    })
    .await?;

    Ok(StatusCode::NO_CONTENT)
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use authz::Role;
    use axum::http::StatusCode;
    use diesel::data_types::PgInterval;
    use jiff::SignedDuration;
    use serde_json::json;
    use unit_system::units::millisecond;

    #[expect(deprecated, reason = "ViewError migration is ongoing")]
    use crate::error::InternalError;
    use crate::fixtures::create_hourly_timetable_with_train_schedule_set;
    use crate::fixtures::create_simple_paced_train;
    use crate::fixtures::create_timetable;
    use crate::fixtures::create_timetable_with_train_schedule_set;
    use crate::fixtures::simple_paced_train_changeset;
    use crate::views::test_app;
    use crate::views::test_app::TestRequestExt as _;

    use super::*;

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn list() {
        let app = test_app!().build();
        let pool = app.db_pool();
        let conn = &mut pool.get_ok();

        let user = app
            .user("user", "User")
            .with_roles([Role::OperationalStudies])
            .create()
            .await;

        let (timetable, train_schedule_set) = create_timetable_with_train_schedule_set(conn).await;
        let train_schedule_1 =
            create_simple_paced_train(conn, train_schedule_set.timetable_id).await;
        let train_schedule_2 =
            create_simple_paced_train(conn, train_schedule_set.timetable_id).await;
        let linking_1 = TrainScheduleLinking::changeset()
            .timetable_id(timetable.id)
            .source_train_schedule_id(train_schedule_1.id)
            .source_occurrence_index(Some(1))
            .target_train_schedule_id(train_schedule_1.id)
            .target_occurrence_index(Some(2))
            .create(conn)
            .await
            .expect("Failed to create a linking");
        let linking_2 = TrainScheduleLinking::changeset()
            .timetable_id(timetable.id)
            .source_train_schedule_id(train_schedule_1.id)
            .source_occurrence_index(Some(2))
            .target_train_schedule_id(train_schedule_2.id)
            .target_occurrence_index(Some(1))
            .create(conn)
            .await
            .expect("Failed to create a linking");

        let other_timetable = create_timetable(conn).await;
        // Create another linking on an other timetable to make sure it doesn't appear in the requests
        TrainScheduleLinking::changeset()
            .timetable_id(other_timetable.id)
            .source_train_schedule_id(train_schedule_1.id)
            .source_occurrence_index(Some(0))
            .target_train_schedule_id(train_schedule_2.id)
            .target_occurrence_index(Some(0))
            .create(conn)
            .await
            .expect("Failed to create a linking");

        let request = ListLinkingsQuery {
            timetable_id: timetable.id,
            train_schedules: vec![train_schedule_1.id],
        };

        let response: Vec<LinkingResponse> = app
            .post("/train_schedules/linkings")
            .json(&json!(request))
            .by_user(user.as_ref())
            .await
            .assert_status(StatusCode::OK)
            .json();

        assert_eq!(
            response
                .into_iter()
                .map(|linking| linking.id)
                .collect::<HashSet<i64>>(),
            HashSet::from([linking_1.id, linking_2.id])
        );

        let request = ListLinkingsQuery {
            timetable_id: timetable.id,
            train_schedules: vec![train_schedule_2.id],
        };

        let response: Vec<LinkingResponse> = app
            .post("/train_schedules/linkings")
            .json(&json!(request))
            .by_user(user.as_ref())
            .await
            .assert_status(StatusCode::OK)
            .json();

        assert_eq!(
            response
                .into_iter()
                .map(|linking| linking.id)
                .collect::<Vec<i64>>(),
            vec![linking_2.id]
        );
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn create() {
        let app = test_app!().build();
        let pool = app.db_pool();
        let conn = &mut pool.get_ok();
        let user = app
            .user("user", "User")
            .with_roles([Role::OperationalStudies])
            .create()
            .await;

        let (timetable, train_schedule_set) = create_timetable_with_train_schedule_set(conn).await;
        let train_schedule_1 =
            create_simple_paced_train(conn, train_schedule_set.timetable_id).await;
        let train_schedule_2 =
            create_simple_paced_train(conn, train_schedule_set.timetable_id).await;

        let source = LinkingOccurrenceId::PacedOccurrence {
            train_schedule_id: train_schedule_1.id,
            occurrence_index: 0,
            train_schedule_instance_index: None,
        };
        let target = LinkingOccurrenceId::PacedOccurrence {
            train_schedule_id: train_schedule_2.id,
            occurrence_index: 0,
            train_schedule_instance_index: None,
        };
        let request = vec![LinkingCreateForm {
            source: source.clone(),
            target: target.clone(),
        }];

        let created_linkings: Vec<LinkingResponse> = app
            .post(format!("/timetable/{}/train_schedule_linkings", timetable.id).as_str())
            .json(&json!(request))
            .by_user(user.as_ref())
            .await
            .assert_status(StatusCode::CREATED)
            .json();

        assert_eq!(created_linkings.len(), 1);
        assert_eq!(created_linkings[0].source, source);
        assert_eq!(created_linkings[0].target, target);
    }

    #[rstest::rstest]
    #[case::train_schedules_not_found(
        ("editoast:train_schedule_linking:train_schedules_not_found", StatusCode::NOT_FOUND),
        false,
        Some(i64::MAX),
        None,
        (0, 0),
        2,
        false
    )]
    #[case::request_incompatible_with_timetable_type(
        ("editoast:train_schedule_linking:request_incompatible_with_timetable_type", StatusCode::CONFLICT),
        true,
        None,
        Some(0),
        (0, 0),
        2,
        false
    )]
    #[case::different_paced_train_time_windows(
        ("editoast:train_schedule_linking:different_paced_train_time_windows", StatusCode::CONFLICT),
        true,
        None,
        None,
        (0, 0),
        3,
        false
    )]
    #[case::source_already_used(
        ("editoast:train_schedule_linking:source_already_used", StatusCode::CONFLICT),
        false,
        None,
        None,
        (0, 1),
        2,
        true
    )]
    #[case::target_already_used(
        ("editoast:train_schedule_linking:target_already_used", StatusCode::CONFLICT),
        false,
        None,
        None,
        (1, 0),
        2,
        true
    )]
    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn create_errors(
        #[case] (expected_error_type, expected_status): (&str, StatusCode),
        #[case] is_hourly_timetable: bool,
        #[case] missing_target_train_schedule_id: Option<i64>,
        #[case] source_train_schedule_instance_index: Option<i64>,
        #[case] (source_occurrence_index, target_occurrence_index): (i64, i64),
        #[case] target_time_window_hours: i64,
        #[case] create_existing_linking: bool,
    ) {
        let app = test_app!().build();
        let pool = app.db_pool();
        let conn = &mut pool.get_ok();
        let user = app
            .user("user", "User")
            .with_roles([Role::OperationalStudies])
            .create()
            .await;

        let (timetable, train_schedule_set) = if is_hourly_timetable {
            create_hourly_timetable_with_train_schedule_set(conn).await
        } else {
            create_timetable_with_train_schedule_set(conn).await
        };
        let train_schedule_1 = simple_paced_train_changeset(train_schedule_set.timetable_id)
            .start_time(millisecond::i64::new(0))
            .create(conn)
            .await
            .expect("Failed to create paced train");
        let train_schedule_2 = simple_paced_train_changeset(train_schedule_set.timetable_id)
            .start_time(millisecond::i64::new(0))
            .time_window(Some(PgInterval::from_microseconds(
                SignedDuration::from_hours(target_time_window_hours).as_micros() as i64,
            )))
            .create(conn)
            .await
            .expect("Failed to create paced train");

        if create_existing_linking {
            TrainScheduleLinking::changeset()
                .timetable_id(timetable.id)
                .source_train_schedule_id(train_schedule_1.id)
                .source_occurrence_index(Some(0))
                .target_train_schedule_id(train_schedule_2.id)
                .target_occurrence_index(Some(0))
                .create(conn)
                .await
                .expect("Failed to create a linking");
        }

        #[expect(deprecated, reason = "ViewError migration is ongoing")]
        let response: InternalError = app
            .post(format!("/timetable/{}/train_schedule_linkings", timetable.id).as_str())
            .json(&json!(vec![LinkingCreateForm {
                source: LinkingOccurrenceId::PacedOccurrence {
                    train_schedule_id: train_schedule_1.id,
                    occurrence_index: source_occurrence_index,
                    train_schedule_instance_index: source_train_schedule_instance_index,
                },
                target: LinkingOccurrenceId::PacedOccurrence {
                    train_schedule_id: missing_target_train_schedule_id
                        .unwrap_or(train_schedule_2.id),
                    occurrence_index: target_occurrence_index,
                    train_schedule_instance_index: None,
                },
            }]))
            .by_user(user.as_ref())
            .await
            .assert_status(expected_status)
            .json();

        #[expect(deprecated, reason = "ViewError migration is ongoing")]
        let () = assert_eq!(&response.error_type, expected_error_type);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn delete() {
        let app = test_app!().build();
        let pool = app.db_pool();
        let conn = &mut pool.get_ok();

        let user = app
            .user("user", "User")
            .with_roles([Role::OperationalStudies])
            .create()
            .await;

        let (timetable, train_schedule_set) = create_timetable_with_train_schedule_set(conn).await;
        let train_schedule_1 =
            create_simple_paced_train(conn, train_schedule_set.timetable_id).await;
        let train_schedule_2 =
            create_simple_paced_train(conn, train_schedule_set.timetable_id).await;
        let linking_1 = TrainScheduleLinking::changeset()
            .timetable_id(timetable.id)
            .source_train_schedule_id(train_schedule_1.id)
            .source_occurrence_index(Some(1))
            .target_train_schedule_id(train_schedule_1.id)
            .target_occurrence_index(Some(2))
            .create(conn)
            .await
            .expect("Failed to create a linking");
        let linking_2 = TrainScheduleLinking::changeset()
            .timetable_id(timetable.id)
            .source_train_schedule_id(train_schedule_1.id)
            .source_occurrence_index(Some(2))
            .target_train_schedule_id(train_schedule_2.id)
            .target_occurrence_index(Some(1))
            .create(conn)
            .await
            .expect("Failed to create a linking");

        app.post("/train_schedules/linkings/delete")
            .json(&json!(vec![linking_1.id]))
            .by_user(user.as_ref())
            .await
            .assert_status(StatusCode::NO_CONTENT);

        let linkings = TrainScheduleLinking::list(conn, SelectionSettings::new())
            .await
            .expect("Failed to list all linkings");

        assert_eq!(linkings.len(), 1);
        assert_eq!(linkings[0].id, linking_2.id);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn not_found_in_batch() {
        let app = test_app!().build();
        let pool = app.db_pool();
        let conn = &mut pool.get_ok();
        let user = app
            .user("user", "User")
            .with_roles([Role::OperationalStudies])
            .create()
            .await;

        let (timetable, train_schedule_set) = create_timetable_with_train_schedule_set(conn).await;
        let train_schedule_1 =
            create_simple_paced_train(conn, train_schedule_set.timetable_id).await;
        let train_schedule_2 =
            create_simple_paced_train(conn, train_schedule_set.timetable_id).await;

        let linking = TrainScheduleLinking::changeset()
            .timetable_id(timetable.id)
            .source_train_schedule_id(train_schedule_1.id)
            .source_occurrence_index(Some(0))
            .target_train_schedule_id(train_schedule_2.id)
            .target_occurrence_index(Some(0))
            .create(conn)
            .await
            .expect("Failed to create a linking");

        #[expect(deprecated, reason = "ViewError migration is ongoing")]
        let response: InternalError = app
            .post("/train_schedules/linkings/delete")
            .json(&json!(vec![linking.id, linking.id + 1]))
            .by_user(user.as_ref())
            .await
            .assert_status(StatusCode::NOT_FOUND)
            .json();

        #[expect(deprecated, reason = "ViewError migration is ongoing")]
        let () = assert_eq!(
            &response.error_type,
            "editoast:train_schedule_linking:not_found_in_batch"
        );
        #[expect(deprecated, reason = "ViewError migration is ongoing")]
        let () = assert_eq!(&response.context["count"], 1);
    }
}
