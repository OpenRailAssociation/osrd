use std::collections::HashSet;
use std::sync::Arc;

use authz;
use axum::extract::Json;
use axum::extract::Path;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::IntoResponse;
use database::DbConnectionPool;
use derive_more::From;
use editoast_derive::ViewError;
use models::prelude::*;
use models::timetable::Timetable;
use models::train_schedule_exception::TrainScheduleExceptionChangeset;
use schemas::TrainScheduleException;
use schemas::TrainScheduleExceptionChangeGroups;
use schemas::primitives::duration::pg_interval_to_jiff_duration;
use serde::Deserialize;
use serde::Serialize;
use thiserror::Error;
use utoipa::IntoParams;
use utoipa::ToSchema;

use crate::views::DatabaseError;
use crate::views::timetable::TimetableNotFound;

#[derive(Debug, Error, ViewError)]
#[error(
    "The occurrence index '{occurrence_index}' is already used for another exception of the same train schedule"
)]
#[view_error(status = BAD_REQUEST, context, path=train_schedule_exception::occurrence_index_already_used)]
pub(in crate::views) struct OccurrenceIndexAlreadyUsed {
    occurrence_index: String,
}

#[derive(Debug, Error, ViewError)]
#[error(
    "Occurrence index '{occurrence_index}' is invalid for train schedule '{train_schedule_id}' with time window '{time_window}' and interval '{interval}'"
)]
#[view_error(status = BAD_REQUEST, context, path=train_schedule_exception::invalid_occurrence_index)]
pub(in crate::views) struct InvalidOccurrenceIndex {
    train_schedule_id: i64,
    occurrence_index: i64,
    time_window: String,
    interval: String,
}

#[derive(Debug, Error, ViewError)]
#[error("Train schedule '{train_schedule_id}', could not be found")]
#[view_error(status = NOT_FOUND, context, path = train_schedule_exception::train_schedule_not_found)]
pub(in crate::views) struct TrainScheduleNotFound {
    train_schedule_id: i64,
}

#[derive(Debug, Error, ViewError)]
#[error("Train schedule '{train_schedule_id}' is not a paced train")]
#[view_error(status = NOT_FOUND, context, path = train_schedule_exception::not_paced_train)]
pub(in crate::views) struct NotPacedTrain {
    train_schedule_id: i64,
}

#[derive(Debug, Error, ViewError, From)]
pub(in crate::views) enum CreateTrainScheduleExceptionError {
    #[error(transparent)]
    OccurrenceIndexAlreadyUsed(
        #[from]
        #[view_error]
        OccurrenceIndexAlreadyUsed,
    ),
    #[error(transparent)]
    TimetableNotFound(
        #[from]
        #[view_error]
        TimetableNotFound,
    ),
    #[error(transparent)]
    InvalidOccurrenceIndex(
        #[from]
        #[view_error]
        InvalidOccurrenceIndex,
    ),
    #[error(transparent)]
    TrainScheduleNotFound(
        #[from]
        #[view_error]
        TrainScheduleNotFound,
    ),
    #[error(transparent)]
    NotPacedTrain(
        #[from]
        #[view_error]
        NotPacedTrain,
    ),
    #[error("{0}")]
    #[from(database::DatabaseError, database::DatabasePoolError)]
    Database(
        #[source]
        #[view_error]
        DatabaseError,
    ),
}

impl From<models::Error> for CreateTrainScheduleExceptionError {
    fn from(e: models::Error) -> Self {
        match e {
            models::Error::UniqueViolation {
                constraint,
                column,
                value,
            } if constraint
                == "train_schedule_exception_timetable_id_train_schedule_id_occ_key"
                && column == "timetable_id, train_schedule_id, occurrence_index" =>
            {
                Self::from(OccurrenceIndexAlreadyUsed {
                    occurrence_index: value,
                })
            }
            e => Self::Database(e.into()),
        }
    }
}

#[derive(Debug, Error, ViewError, From)]
#[view_error(path = train_schedule_exception)]
pub(in crate::views) enum UpdateTrainScheduleExceptionError {
    #[error("Train schedule exception '{exception_id}' could not be found")]
    #[view_error(status = NOT_FOUND, context)]
    NotFound { exception_id: i64 },
    #[error(transparent)]
    OccurrenceIndexAlreadyUsed(
        #[from]
        #[view_error]
        OccurrenceIndexAlreadyUsed,
    ),
    #[error(transparent)]
    TimetableNotFound(
        #[from]
        #[view_error]
        TimetableNotFound,
    ),
    #[error(transparent)]
    InvalidOccurrenceIndex(
        #[from]
        #[view_error]
        InvalidOccurrenceIndex,
    ),
    #[error(transparent)]
    TrainScheduleNotFound(
        #[from]
        #[view_error]
        TrainScheduleNotFound,
    ),
    #[error(transparent)]
    NotPacedTrain(
        #[from]
        #[view_error]
        NotPacedTrain,
    ),
    #[error("{0}")]
    #[from(database::DatabaseError, database::DatabasePoolError)]
    Database(
        #[source]
        #[view_error]
        DatabaseError,
    ),
}

impl From<models::Error> for UpdateTrainScheduleExceptionError {
    fn from(e: models::Error) -> Self {
        match e {
            models::Error::UniqueViolation {
                constraint,
                column,
                value,
            } if constraint
                == "train_schedule_exception_timetable_id_train_schedule_id_occ_key"
                && column == "timetable_id, train_schedule_id, occurrence_index" =>
            {
                Self::from(OccurrenceIndexAlreadyUsed {
                    occurrence_index: value,
                })
            }
            e => Self::Database(e.into()),
        }
    }
}

#[derive(Debug, Error, ViewError, From)]
#[view_error(path = train_schedule_exception)]
pub(in crate::views) enum DeleteTrainScheduleExceptionError {
    #[error("{count} train schedule exception(s) could not be found")]
    #[view_error(status = NOT_FOUND)]
    BatchNotFound { count: usize },
    #[error(transparent)]
    #[from(forward)]
    Database(#[view_error] DatabaseError),
}

#[derive(IntoParams, Deserialize)]
pub(in crate::views) struct TimetableIdParam {
    /// A timetable ID
    pub id: i64,
}

#[derive(IntoParams, Deserialize)]
pub(in crate::views) struct ExceptionIdParam {
    /// An exception ID
    pub id: i64,
}

#[derive(Debug, Deserialize, ToSchema)]
pub(in crate::views) struct ExceptionIdsParam {
    ids: HashSet<i64>,
}

#[derive(Debug, Deserialize, Serialize, ToSchema)]
pub(in crate::views) struct TrainScheduleExceptionForm {
    pub train_schedule_id: i64,
    pub occurrence_index: Option<i64>,
    pub disabled: bool,
    pub change_groups: TrainScheduleExceptionChangeGroups,
}

impl From<TrainScheduleExceptionForm> for TrainScheduleExceptionChangeset {
    fn from(train_schedule_exception_form: TrainScheduleExceptionForm) -> Self {
        models::TrainScheduleException::changeset()
            .train_schedule_id(train_schedule_exception_form.train_schedule_id)
            .occurrence_index(train_schedule_exception_form.occurrence_index)
            .disabled(train_schedule_exception_form.disabled)
            .change_groups(train_schedule_exception_form.change_groups)
    }
}

/// Create a train schedule exception
#[editoast_derive::route(authz::Role::OperationalStudies)]
#[utoipa::path(
    post, path = "",
    tags = ["train_schedule_exceptions"],
    params(TimetableIdParam),
    request_body = inline(TrainScheduleExceptionForm),
    responses(
        (status = 200, description = "The train schedule exception has been created", body = TrainScheduleException),
        CreateTrainScheduleExceptionError
    )
)]
pub(in crate::views) async fn create_train_schedule_exception(
    State(db_pool): State<Arc<DbConnectionPool>>,
    Path(TimetableIdParam { id: timetable_id }): Path<TimetableIdParam>,
    Json(train_schedule_exception_form): Json<TrainScheduleExceptionForm>,
) -> Result<impl IntoResponse, CreateTrainScheduleExceptionError> {
    let conn = &mut db_pool.get().await?;

    Timetable::exists_or_fail(conn, timetable_id, || {
        CreateTrainScheduleExceptionError::from(TimetableNotFound { timetable_id })
    })
    .await?;

    let train_schedule = models::TrainSchedule::retrieve_or_fail(
        conn.clone(),
        train_schedule_exception_form.train_schedule_id,
        || {
            CreateTrainScheduleExceptionError::from(TrainScheduleNotFound {
                train_schedule_id: train_schedule_exception_form.train_schedule_id,
            })
        },
    )
    .await?;

    if train_schedule.pace().is_none() {
        return Err(CreateTrainScheduleExceptionError::from(NotPacedTrain {
            train_schedule_id: train_schedule_exception_form.train_schedule_id,
        }));
    }

    if let Some(occurrence_index) = train_schedule_exception_form.occurrence_index
        && !train_schedule.is_exception_occurrence_index_valid(occurrence_index)
    {
        return Err(CreateTrainScheduleExceptionError::from(
            InvalidOccurrenceIndex {
                train_schedule_id: train_schedule_exception_form.train_schedule_id,
                occurrence_index,
                time_window: train_schedule
                    .time_window
                    .map(|t| pg_interval_to_jiff_duration(t).to_string())
                    .unwrap_or_else(|| "None".to_string()),
                interval: train_schedule
                    .interval
                    .map(|i| pg_interval_to_jiff_duration(i).to_string())
                    .unwrap_or_else(|| "None".to_string()),
            },
        ));
    }

    let train_schedule_exception_changeset: TrainScheduleExceptionChangeset =
        train_schedule_exception_form.into();
    let train_schedule_exception_changeset =
        train_schedule_exception_changeset.timetable_id(timetable_id);
    let train_schedule_exception: TrainScheduleException = train_schedule_exception_changeset
        .create(conn)
        .await
        .map_err(CreateTrainScheduleExceptionError::from)?
        .into();

    Ok(Json(train_schedule_exception))
}

/// Delete train schedule exceptions
#[editoast_derive::route(authz::Role::OperationalStudies)]
#[utoipa::path(
    post, path = "",
    tags = ["train_schedule_exceptions"],
    request_body (
            content = inline(ExceptionIdsParam),
            description = "A set of train schedule exception IDs"
    ),
    responses(
        (status = 204, description = "The train schedule exception was deleted successfully"),
        DeleteTrainScheduleExceptionError,
    )
)]
pub(in crate::views) async fn delete(
    State(db_pool): State<Arc<DbConnectionPool>>,
    Json(ExceptionIdsParam { ids: exception_ids }): Json<ExceptionIdsParam>,
) -> Result<impl IntoResponse, DeleteTrainScheduleExceptionError> {
    let conn = &mut db_pool.get().await?;

    models::TrainScheduleException::delete_batch_or_fail(conn, exception_ids, |count| {
        DeleteTrainScheduleExceptionError::BatchNotFound { count }
    })
    .await?;

    Ok(StatusCode::NO_CONTENT)
}

/// Update a train schedule exception
#[editoast_derive::route(authz::Role::OperationalStudies)]
#[utoipa::path(
    put, path = "",
    tags = ["train_schedule_exceptions"],
    params(ExceptionIdParam),
    request_body = inline(TrainScheduleExceptionForm),
    responses(
        (status = 204, description = "The train schedule exception has been updated"),
        UpdateTrainScheduleExceptionError
    )
)]
pub(in crate::views) async fn update(
    State(db_pool): State<Arc<DbConnectionPool>>,
    Path(ExceptionIdParam { id: exception_id }): Path<ExceptionIdParam>,
    Json(train_schedule_exception_form): Json<TrainScheduleExceptionForm>,
) -> Result<impl IntoResponse, UpdateTrainScheduleExceptionError> {
    let conn = &mut db_pool.get().await?;

    let train_schedule_id = train_schedule_exception_form.train_schedule_id;

    let train_schedule = models::TrainSchedule::retrieve_or_fail(
        conn.clone(),
        train_schedule_exception_form.train_schedule_id,
        || UpdateTrainScheduleExceptionError::from(TrainScheduleNotFound { train_schedule_id }),
    )
    .await?;

    if train_schedule.pace().is_none() {
        return Err(UpdateTrainScheduleExceptionError::from(NotPacedTrain {
            train_schedule_id,
        }));
    }

    if let Some(occurrence_index) = train_schedule_exception_form.occurrence_index
        && !train_schedule.is_exception_occurrence_index_valid(occurrence_index)
    {
        return Err(UpdateTrainScheduleExceptionError::from(
            InvalidOccurrenceIndex {
                train_schedule_id: train_schedule_exception_form.train_schedule_id,
                occurrence_index,
                time_window: train_schedule
                    .time_window
                    .map(|t| pg_interval_to_jiff_duration(t).to_string())
                    .unwrap_or_else(|| "None".to_string()),
                interval: train_schedule
                    .interval
                    .map(|i| pg_interval_to_jiff_duration(i).to_string())
                    .unwrap_or_else(|| "None".to_string()),
            },
        ));
    }

    let changeset: TrainScheduleExceptionChangeset = train_schedule_exception_form.into();

    changeset
        .update_or_fail(conn, exception_id, || {
            UpdateTrainScheduleExceptionError::NotFound { exception_id }
        })
        .await?;

    Ok(axum::http::StatusCode::NO_CONTENT)
}

#[cfg(test)]
mod tests {
    use models;
    use models::TrainScheduleException;
    use models::prelude::Retrieve as _;
    use models::prelude::*;
    use models::train_schedule_exception::TrainScheduleExceptionChangeset;
    use schemas::TrainScheduleExceptionChangeGroups;
    use schemas::paced_train::StartTimeChangeGroup;
    use schemas::paced_train::TrainNameChangeGroup;
    use serde_json::Value;
    use serde_json::json;
    use unit_system::units::millisecond;

    use crate::fixtures::create_timetable_with_simple_paced_train;
    use crate::fixtures::create_train_schedule_exception;
    use crate::views::test_app;
    use crate::views::timetable::train_schedule_exceptions::TrainScheduleExceptionForm;

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn train_schedule_exception_created_post() {
        let app = test_app!().skip_authz().build();
        let pool = app.db_pool();

        let mut conn = pool.get_ok();

        let (timetable, train_schedule) = create_timetable_with_simple_paced_train(&mut conn).await;

        let train_schedule_exception_form_change_groups = TrainScheduleExceptionChangeGroups {
            train_name: Some(TrainNameChangeGroup {
                value: "Created".to_string(),
            }),
            start_time: Some(StartTimeChangeGroup {
                value: millisecond::i64::new(0),
            }),
            ..Default::default()
        };

        let train_schedule_exception_form: TrainScheduleExceptionForm =
            TrainScheduleExceptionForm {
                train_schedule_id: train_schedule.id,
                occurrence_index: None,
                disabled: false,
                change_groups: train_schedule_exception_form_change_groups.clone(),
            };

        // Insert train schedule exception
        let response: schemas::TrainScheduleException = app
            .post(format!("/timetable/{}/train_schedule_exception", timetable.id).as_str())
            .json(&json!(&train_schedule_exception_form))
            .await
            .assert_status_ok()
            .json();

        assert_eq!(response.occurrence_index, None);
        assert_eq!(
            &response.change_groups,
            &train_schedule_exception_form_change_groups
        );
        assert_eq!(response.train_schedule_id, train_schedule.id);
        assert_eq!(response.timetable_id, timetable.id);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn train_schedule_exception_invalid_occurrence_index_post() {
        let app = test_app!().skip_authz().build();
        let pool = app.db_pool();

        let mut conn = pool.get_ok();

        let (timetable, train_schedule) = create_timetable_with_simple_paced_train(&mut conn).await;

        let train_schedule_exception_form: TrainScheduleExceptionForm =
            TrainScheduleExceptionForm {
                train_schedule_id: train_schedule.id,
                occurrence_index: Some(100),
                disabled: false,
                change_groups: TrainScheduleExceptionChangeGroups::fixture_modified(),
            };

        // Insert train schedule exception
        let response: Value = app
            .post(format!("/timetable/{}/train_schedule_exception", timetable.id).as_str())
            .json(&json!(&train_schedule_exception_form))
            .await
            .assert_status_bad_request()
            .json();

        assert_eq!(
            response["type"],
            "editoast:train_schedule_exception:invalid_occurrence_index"
        );
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn train_schedule_exception_duplicated_occurrence_index_post() {
        let app = test_app!().skip_authz().build();
        let pool = app.db_pool();

        let mut conn = pool.get_ok();

        let (timetable, train_schedule) = create_timetable_with_simple_paced_train(&mut conn).await;

        let _train_schedule_exception_1 = create_train_schedule_exception(
            &mut pool.get_ok(),
            timetable.id,
            train_schedule.id,
            Some(0),
            None,
            None,
        )
        .await;

        let train_schedule_exception_form: TrainScheduleExceptionForm =
            TrainScheduleExceptionForm {
                train_schedule_id: train_schedule.id,
                occurrence_index: Some(0),
                disabled: false,
                change_groups: TrainScheduleExceptionChangeGroups::fixture_modified(),
            };

        // Insert train schedule exception
        let response: Value = app
            .post(format!("/timetable/{}/train_schedule_exception", timetable.id).as_str())
            .json(&json!(&train_schedule_exception_form))
            .await
            .assert_status_bad_request()
            .json();

        assert_eq!(
            response["type"],
            "editoast:train_schedule_exception:occurrence_index_already_used"
        )
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn train_schedule_exception_deleted() {
        let app = test_app!().skip_authz().build();
        let pool = app.db_pool();

        let mut conn = pool.get_ok();

        let (timetable, train_schedule) = create_timetable_with_simple_paced_train(&mut conn).await;

        let payload = TrainScheduleExceptionChangeGroups {
            train_name: Some(TrainNameChangeGroup {
                value: "To be deleted".to_string(),
            }),
            ..Default::default()
        };

        let changeset: TrainScheduleExceptionChangeset = TrainScheduleException::changeset()
            .change_groups(payload)
            .train_schedule_id(train_schedule.id)
            .timetable_id(timetable.id);

        let train_schedule_exception: TrainScheduleException = changeset
            .create(&mut conn)
            .await
            .expect("Failed to create train schedule exception");

        let exists =
            TrainScheduleException::exists(&mut pool.get_ok(), train_schedule_exception.id)
                .await
                .expect("Failed to retrieve train schedule exception");
        assert!(exists);

        app.post("/train_schedule_exceptions/delete")
            .json(&json!({
                "ids": [train_schedule_exception.id]
            }))
            .await
            .assert_status_no_content();

        let exists =
            TrainScheduleException::exists(&mut pool.get_ok(), train_schedule_exception.id)
                .await
                .expect("Failed to retrieve train schedule exception");
        assert!(!exists);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn train_schedule_exception_update() {
        let app = test_app!().skip_authz().build();
        let pool = app.db_pool();

        let (timetable, train_schedule) =
            create_timetable_with_simple_paced_train(&mut pool.get_ok()).await;

        let train_schedule_exception = create_train_schedule_exception(
            &mut pool.get_ok(),
            timetable.id,
            train_schedule.id,
            Some(1),
            None,
            None,
        )
        .await;

        let train_schedule_exception_form_change_groups = TrainScheduleExceptionChangeGroups {
            train_name: Some(TrainNameChangeGroup {
                value: "Modified".to_string(),
            }),
            ..Default::default()
        };

        let train_schedule_exception_form: TrainScheduleExceptionForm =
            TrainScheduleExceptionForm {
                train_schedule_id: train_schedule.id,
                occurrence_index: Some(2),
                disabled: false,
                change_groups: train_schedule_exception_form_change_groups.clone(),
            };

        // Update train schedule exception
        app.put(format!("/train_schedule_exception/{}", train_schedule_exception.id).as_str())
            .json(&json!(&train_schedule_exception_form))
            .await
            .assert_status_no_content();

        let updated_exception =
            models::TrainScheduleException::retrieve(pool.get_ok(), train_schedule_exception.id)
                .await
                .expect("Failed to retrieve exception")
                .expect("Retrieved exception is absent");

        assert_eq!(updated_exception.occurrence_index, Some(2));
        assert_eq!(
            &updated_exception.change_groups,
            &train_schedule_exception_form_change_groups
        );
        assert_eq!(updated_exception.train_schedule_id, train_schedule.id);
        assert_eq!(updated_exception.timetable_id, timetable.id);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn train_schedule_exception_invalid_occurrence_index_update() {
        let app = test_app!().skip_authz().build();
        let pool = app.db_pool();

        let (timetable, train_schedule) =
            create_timetable_with_simple_paced_train(&mut pool.get_ok()).await;

        let train_schedule_exception = create_train_schedule_exception(
            &mut pool.get_ok(),
            timetable.id,
            train_schedule.id,
            Some(1),
            None,
            None,
        )
        .await;

        let train_schedule_exception_form_change_groups = TrainScheduleExceptionChangeGroups {
            train_name: Some(TrainNameChangeGroup {
                value: "Modified".to_string(),
            }),
            ..Default::default()
        };

        let train_schedule_exception_form: TrainScheduleExceptionForm =
            TrainScheduleExceptionForm {
                train_schedule_id: train_schedule.id,
                occurrence_index: Some(-100),
                disabled: false,
                change_groups: train_schedule_exception_form_change_groups.clone(),
            };

        // Update train schedule exception
        let response: Value = app
            .put(format!("/train_schedule_exception/{}", train_schedule_exception.id).as_str())
            .json(&json!(&train_schedule_exception_form))
            .await
            .assert_status_bad_request()
            .json();

        assert_eq!(
            response["type"],
            "editoast:train_schedule_exception:invalid_occurrence_index"
        )
    }
}
