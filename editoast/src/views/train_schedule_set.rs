use axum::extract::Query;
use database::DbConnection;
use database::DbConnectionPool;
use derive_more::From;
use editoast_derive::ViewError;
use models::prelude::*;
use schemas::paced_train::TrainSchedule;
use thiserror::Error;
use utoipa::IntoParams;
use utoipa::ToSchema;

use crate::views::DatabaseError;
use crate::views::timetable::train_schedule::TrainScheduleResponse;
use axum::extract::Json;
use axum::extract::Path;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::IntoResponse;
use models::Timetable;
use models::TrainScheduleSet;
use models::TrainScheduleSetWithTimetable;
use models::train_schedule::TrainScheduleChangeset;
use serde::Deserialize;
use serde::Serialize;
use std::sync::Arc;

#[derive(Debug, Error, ViewError, From)]
pub enum TrainScheduleSetError {
    #[error("Train schedule set '{train_schedule_set_id}' could not be found")]
    #[view_error(status = NOT_FOUND, context)]
    NotFound { train_schedule_set_id: i64 },
    #[error(transparent)]
    #[from(forward)]
    Database(#[view_error] DatabaseError),
}

#[derive(Serialize, Deserialize, ToSchema, Debug, PartialEq)]
pub(in crate::views) struct TrainScheduleSetResponse {
    #[serde(flatten)]
    train_schedule_set: TrainScheduleSetWithTimetable,
    train_schedule_count: u64,
}

impl TrainScheduleSetResponse {
    pub async fn try_fetch(
        conn: &mut DbConnection,
        train_schedule_set: TrainScheduleSetWithTimetable,
    ) -> Result<Self, DatabaseError> {
        let train_schedule_count =
            TrainScheduleSet::train_schedule_count(train_schedule_set.id, conn).await? as u64;
        Ok(Self {
            train_schedule_set,
            train_schedule_count,
        })
    }
}
#[derive(Serialize, Deserialize, ToSchema)]
pub(in crate::views) struct TrainScheduleSetForm {
    catalog_entry_id: Option<i64>,
    name: Option<String>,
    description: String,
    published: bool,
    timetable_type: schemas::timetable_type::TimetableType,
}

impl TrainScheduleSetForm {
    pub fn into_changeset(self) -> Changeset<Timetable> {
        Timetable::changeset()
            .catalog_entry_id(self.catalog_entry_id)
            .name(self.name)
            .description(self.description)
            .published(self.published)
            .timetable_type(models::timetable_type::TimetableType(self.timetable_type))
    }
}

#[derive(IntoParams, Deserialize)]
pub(in crate::views) struct TrainScheduleSetIdParam {
    /// A train schedule set ID
    id: i64,
}

#[editoast_derive::route(authz::Role::OperationalStudies)]
#[utoipa::path(
    post, path = "",
    tag = "train_schedule_set",
    request_body = TrainScheduleSetForm,
    responses(
        (status = 201, description = "Train schedule set", body = TrainScheduleSetResponse),
        DatabaseError,
    ),
)]
pub(in crate::views) async fn post(
    State(db_pool): State<Arc<DbConnectionPool>>,
    Json(train_schedule_set_form): Json<TrainScheduleSetForm>,
) -> Result<impl IntoResponse, DatabaseError> {
    let conn = &mut db_pool.get().await?;
    let changeset = train_schedule_set_form.into_changeset();
    let train_schedule_set = TrainScheduleSet::create_with_timetable(conn, changeset).await?;

    Ok((
        StatusCode::CREATED,
        Json(TrainScheduleSetResponse {
            train_schedule_set,
            train_schedule_count: 0,
        }),
    ))
}

#[derive(IntoParams, Serialize, Deserialize, ToSchema)]
#[into_params(parameter_in = Query)]
pub(in crate::views) struct TrainScheduleSetQueryParams {
    catalog_entry_id: Option<i64>,
    published: Option<bool>,
    timetable_type: Option<schemas::timetable_type::TimetableType>,
}

#[editoast_derive::route(authz::Role::OperationalStudies)]
#[utoipa::path(
    get, path = "",
    tag = "train_schedule_set",
    params(TrainScheduleSetIdParam),
    responses(
        (status = 200, description = "Train schedule set", body = TrainScheduleSetResponse),
        TrainScheduleSetError,
    ),
)]
pub(in crate::views) async fn get_by_id(
    State(db_pool): State<Arc<DbConnectionPool>>,
    Path(TrainScheduleSetIdParam {
        id: train_schedule_set_id,
    }): Path<TrainScheduleSetIdParam>,
) -> Result<Json<TrainScheduleSetResponse>, TrainScheduleSetError> {
    let train_schedule_set =
        TrainScheduleSetWithTimetable::retrieve(&mut db_pool.get().await?, train_schedule_set_id)
            .await?
            .ok_or(TrainScheduleSetError::NotFound {
                train_schedule_set_id,
            })?;

    let train_schedule_set_response =
        TrainScheduleSetResponse::try_fetch(&mut db_pool.get().await?, train_schedule_set).await?;
    Ok(Json(train_schedule_set_response))
}

#[editoast_derive::route(authz::Role::OperationalStudies)]
#[utoipa::path(
    get, path = "",
    tag = "train_schedule_set",
    params(TrainScheduleSetQueryParams),
    responses(
        (status = 200, description = "list of train schedule sets", body = inline(Vec<TrainScheduleSetResponse>)),
        DatabaseError,
    ),
)]
pub(in crate::views) async fn get(
    State(db_pool): State<Arc<DbConnectionPool>>,
    Query(TrainScheduleSetQueryParams {
        catalog_entry_id,
        published,
        timetable_type,
    }): Query<TrainScheduleSetQueryParams>,
) -> Result<Json<Vec<TrainScheduleSetResponse>>, DatabaseError> {
    let conn = &mut db_pool.get().await?;

    let mut settings = SelectionSettings::new();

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

    let train_schedule_sets = TrainScheduleSetWithTimetable::list(conn, settings).await?;

    let results = train_schedule_sets
        .into_iter()
        .zip(db_pool.iter_conn())
        .map(|(train_schedule_set, conn)| async move {
            TrainScheduleSetResponse::try_fetch(&mut conn.await?, train_schedule_set).await
        });

    let results = futures::future::try_join_all(results).await?;
    Ok(Json(results))
}

#[derive(Serialize, Deserialize, ToSchema)]
pub(in crate::views) struct TrainScheduleSetUpdateForm {
    catalog_entry_id: Option<i64>,
    name: Option<String>,
    description: String,
    published: bool,
}

impl TrainScheduleSetUpdateForm {
    pub fn into_changeset(self) -> Changeset<Timetable> {
        Timetable::changeset()
            .catalog_entry_id(self.catalog_entry_id)
            .name(self.name)
            .description(self.description)
            .published(self.published)
    }
}
#[editoast_derive::route(authz::Role::OperationalStudies)]
#[utoipa::path(
    put, path = "",
    tag = "train_schedule_set",
    params(TrainScheduleSetIdParam),
    request_body = TrainScheduleSetUpdateForm,
    responses(
        (status = 200, description = "Train schedule set", body = TrainScheduleSetResponse),
        TrainScheduleSetError,
    ),
)]
pub(in crate::views) async fn put(
    State(db_pool): State<Arc<DbConnectionPool>>,
    Path(TrainScheduleSetIdParam {
        id: train_schedule_set_id,
    }): Path<TrainScheduleSetIdParam>,
    Json(train_schedule_set_form): Json<TrainScheduleSetUpdateForm>,
) -> Result<Json<TrainScheduleSetResponse>, TrainScheduleSetError> {
    let conn = &mut db_pool.get().await?;
    let changeset = train_schedule_set_form.into_changeset();
    let train_schedule_set =
        TrainScheduleSetWithTimetable::update(conn, train_schedule_set_id, changeset)
            .await?
            .ok_or(TrainScheduleSetError::NotFound {
                train_schedule_set_id,
            })?;

    let train_schedule_set_response =
        TrainScheduleSetResponse::try_fetch(&mut db_pool.get().await?, train_schedule_set).await?;

    Ok(Json(train_schedule_set_response))
}

#[editoast_derive::route(authz::Role::OperationalStudies)]
#[utoipa::path(
    delete, path = "",
        tag = "train_schedule_set",
    params(TrainScheduleSetIdParam),
    responses(
        (status = 204, description = "the train schedule set is deleted"),
        TrainScheduleSetError,
    ),
)]
pub(in crate::views) async fn delete(
    State(db_pool): State<Arc<DbConnectionPool>>,
    Path(TrainScheduleSetIdParam {
        id: train_schedule_set_id,
    }): Path<TrainScheduleSetIdParam>,
) -> Result<impl IntoResponse, TrainScheduleSetError> {
    TrainScheduleSet::delete_static_or_fail(
        &mut db_pool.get().await?,
        train_schedule_set_id,
        || TrainScheduleSetError::NotFound {
            train_schedule_set_id,
        },
    )
    .await?;

    Ok(StatusCode::NO_CONTENT)
}

/// Create train schedules by batch
#[editoast_derive::route(authz::Role::OperationalStudies)]
#[utoipa::path(
    post, path = "",
    tags = ["train_schedule_set", "train_schedule"],
    params(TrainScheduleSetIdParam),
    request_body = Vec<TrainSchedule>,
    responses(
        (status = 201, description = "The created train schedules", body = Vec<TrainScheduleResponse>),
        TrainScheduleSetError,
    )
)]
pub(in crate::views) async fn post_train_schedule(
    State(db_pool): State<Arc<DbConnectionPool>>,
    Path(TrainScheduleSetIdParam {
        id: train_schedule_set_id,
    }): Path<TrainScheduleSetIdParam>,
    Json(train_schedules): Json<Vec<TrainSchedule>>,
) -> Result<impl IntoResponse, TrainScheduleSetError> {
    let conn = &mut db_pool.get().await?;

    let train_schedule_set = TrainScheduleSetWithTimetable::retrieve(conn, train_schedule_set_id)
        .await?
        .ok_or(TrainScheduleSetError::NotFound {
            train_schedule_set_id,
        })?;

    let changesets = train_schedules
        .into_iter()
        .map(TrainScheduleChangeset::from)
        .map(|cs| cs.timetable_id(train_schedule_set.timetable_id))
        .collect::<Vec<_>>();

    // Create a batch of train schedules
    let train_schedules: Vec<_> = models::TrainSchedule::create_batch(conn, changesets).await?;
    let response: Vec<TrainScheduleResponse> = train_schedules
        .into_iter()
        .map(TrainScheduleResponse::from)
        .collect();

    Ok((StatusCode::CREATED, Json(response)))
}

/// List train schedules for a train schedule set
#[editoast_derive::route(authz::Role::OperationalStudies)]
#[utoipa::path(
    get, path = "",
    tags = ["train_schedule_set", "train_schedule"],
    params(TrainScheduleSetIdParam),
    responses(
        (status = 200, description = "The train schedules", body = Vec<TrainScheduleResponse>),
        TrainScheduleSetError,
    )
)]
pub(in crate::views) async fn get_train_schedules(
    State(db_pool): State<Arc<DbConnectionPool>>,
    Path(TrainScheduleSetIdParam {
        id: train_schedule_set_id,
    }): Path<TrainScheduleSetIdParam>,
) -> Result<Json<Vec<TrainScheduleResponse>>, TrainScheduleSetError> {
    let conn = &mut db_pool.get().await?;

    let train_schedule_set = TrainScheduleSetWithTimetable::retrieve(conn, train_schedule_set_id)
        .await?
        .ok_or(TrainScheduleSetError::NotFound {
            train_schedule_set_id,
        })?;
    let timetable_id = train_schedule_set.timetable_id;

    let settings = SelectionSettings::new()
        .filter(move || models::TrainSchedule::TIMETABLE_ID.eq(timetable_id));

    let train_schedules = models::TrainSchedule::list(conn, settings).await?;
    Ok(Json(
        train_schedules
            .into_iter()
            .map(TrainScheduleResponse::from)
            .collect(),
    ))
}

#[cfg(test)]
mod tests {

    use crate::fixtures::create_catalog_entry;
    use crate::fixtures::create_simple_paced_train;
    use crate::fixtures::create_train_schedule_set;
    use crate::fixtures::simple_paced_train_base;
    use crate::fixtures::simple_sub_category;
    use crate::views::test_app;
    use crate::views::timetable::train_schedule::TrainScheduleResponse;
    use crate::views::train_schedule_set::TrainScheduleSetForm;
    use crate::views::train_schedule_set::TrainScheduleSetResponse;
    use crate::views::train_schedule_set::TrainScheduleSetUpdateForm;
    use axum::http::StatusCode;
    use database::DbConnection;
    use jiff::SignedDuration;
    use models::CatalogEntry;
    use models::Timetable;
    use models::TrainScheduleSet;
    use models::TrainScheduleSetWithTimetable;
    use models::prelude::*;
    use models::rolling_stock::TrainMainCategory;
    use models::train_schedule::train_schedule_schema_from_model;
    use schemas::rolling_stock::TrainCategory;
    use serde_json::json;
    use unit_system::units::second;

    async fn create_train_schedule_set_linked_to_catalog_entry(
        conn: &mut DbConnection,
    ) -> (TrainScheduleSetWithTimetable, CatalogEntry) {
        let catalog_entry = create_catalog_entry(conn).await;
        let train_schedule_set = TrainScheduleSet::create_with_timetable(
            conn,
            Timetable::changeset()
                .catalog_entry_id(Some(catalog_entry.id))
                .name(Some("test_with_catalog_entry".into())),
        )
        .await
        .expect("Failed to create train schedule set");
        (train_schedule_set, catalog_entry)
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn create_train_schedule() {
        let app = test_app!().skip_authz().build();
        let pool = app.db_pool();

        let train_schedule_set = create_train_schedule_set(&mut pool.get_ok()).await;
        let train_schedule_1 = simple_paced_train_base();
        let mut train_schedule_2 = simple_paced_train_base();
        train_schedule_2.paced.as_mut().unwrap().time_window =
            SignedDuration::from_mins(120).try_into().unwrap();
        train_schedule_2.paced.as_mut().unwrap().interval =
            SignedDuration::from_secs(30).try_into().unwrap();

        let train_schedules = vec![train_schedule_1, train_schedule_2.clone()];

        let response: Vec<TrainScheduleResponse> = app
            .post(
                format!(
                    "/train_schedule_sets/{}/train_schedules",
                    train_schedule_set.id
                )
                .as_str(),
            )
            .json(&train_schedules)
            .await
            .assert_status(StatusCode::CREATED)
            .json();

        assert!(response.len() == 2);

        let timetable_id = train_schedule_set.timetable_id;
        let settings = SelectionSettings::default()
            .filter(move || models::TrainSchedule::TIMETABLE_ID.eq(timetable_id))
            .limit(25)
            .offset(0);

        let list_result = models::TrainSchedule::list(&mut pool.get_ok(), settings)
            .await
            .expect("Failed to fetch train schedules");

        assert!(list_result.len() == 2);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn create_train_schedule_in_hourly_train_schedule_set() {
        let app = test_app!().skip_authz().build();
        let pool = app.db_pool();

        let train_schedule_set = TrainScheduleSet::create_with_timetable(
            &mut pool.get_ok(),
            Timetable::changeset()
                .name(Some("hourly_train_schedule_set".into()))
                .timetable_type(models::timetable_type::TimetableType(
                    schemas::timetable_type::TimetableType::Hourly,
                )),
        )
        .await
        .expect("Failed to create train schedule set");
        let mut train_schedule_1 = simple_paced_train_base();
        let mut train_schedule_2 = simple_paced_train_base();
        train_schedule_1.train_occurrence.start_time = second::i64::new(5 * 60);
        train_schedule_2.train_occurrence.start_time = second::i64::new(5 * 60);
        train_schedule_1.paced.as_mut().unwrap().time_window =
            SignedDuration::from_mins(120).try_into().unwrap();
        train_schedule_1.paced.as_mut().unwrap().interval =
            SignedDuration::from_mins(30).try_into().unwrap();
        train_schedule_2.paced.as_mut().unwrap().time_window =
            SignedDuration::from_mins(120).try_into().unwrap();
        train_schedule_2.paced.as_mut().unwrap().interval =
            SignedDuration::from_mins(15).try_into().unwrap();

        let train_schedules = vec![train_schedule_1, train_schedule_2.clone()];

        let response: Vec<TrainScheduleResponse> = app
            .post(
                format!(
                    "/train_schedule_sets/{}/train_schedules",
                    train_schedule_set.id
                )
                .as_str(),
            )
            .json(&train_schedules)
            .await
            .assert_status(StatusCode::CREATED)
            .json();

        assert!(response.len() == 2);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn create_unique_train_schedule_in_hourly_train_schedule_set() {
        let app = test_app!().skip_authz().build();
        let pool = app.db_pool();

        let train_schedule_set = TrainScheduleSet::create_with_timetable(
            &mut pool.get_ok(),
            Timetable::changeset()
                .name(Some("hourly_train_schedule_set".into()))
                .timetable_type(models::timetable_type::TimetableType(
                    schemas::timetable_type::TimetableType::Hourly,
                )),
        )
        .await
        .expect("Failed to create train schedule set");
        let mut train_schedule_1 = simple_paced_train_base();
        let mut train_schedule_2 = simple_paced_train_base();
        train_schedule_1.train_occurrence.start_time = second::i64::new(5 * 60);
        train_schedule_2.train_occurrence.start_time = second::i64::new(5 * 60);
        train_schedule_1.paced = None;
        train_schedule_2.paced.as_mut().unwrap().time_window =
            SignedDuration::from_mins(120).try_into().unwrap();
        train_schedule_2.paced.as_mut().unwrap().interval =
            SignedDuration::from_mins(30).try_into().unwrap();

        let train_schedules = vec![train_schedule_1, train_schedule_2.clone()];

        app.post(
            format!(
                "/train_schedule_sets/{}/train_schedules",
                train_schedule_set.id
            )
            .as_str(),
        )
        .json(&train_schedules)
        .await
        .assert_status_internal_server_error();
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn create_invalid_start_time_train_schedule_in_hourly_train_schedule_set() {
        let app = test_app!().skip_authz().build();
        let pool = app.db_pool();

        let train_schedule_set = TrainScheduleSet::create_with_timetable(
            &mut pool.get_ok(),
            Timetable::changeset()
                .name(Some("hourly_train_schedule_set".into()))
                .timetable_type(models::timetable_type::TimetableType(
                    schemas::timetable_type::TimetableType::Hourly,
                )),
        )
        .await
        .expect("Failed to create train schedule set");
        let mut train_schedule_1 = simple_paced_train_base();
        train_schedule_1.train_occurrence.start_time = second::i64::new(121 * 60);
        train_schedule_1.paced.as_mut().unwrap().time_window =
            SignedDuration::from_mins(120).try_into().unwrap();
        train_schedule_1.paced.as_mut().unwrap().interval =
            SignedDuration::from_mins(30).try_into().unwrap();

        let train_schedules = vec![train_schedule_1.clone()];

        app.post(
            format!(
                "/train_schedule_sets/{}/train_schedules",
                train_schedule_set.id
            )
            .as_str(),
        )
        .json(&train_schedules)
        .await
        .assert_status_internal_server_error();
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn get_paced_trains_for_train_schedule_set() {
        let app = test_app!().skip_authz().build();
        let pool = app.db_pool();

        let train_schedule_set = create_train_schedule_set(&mut pool.get_ok()).await;
        // A train schedule of another train schedule set, which must not be listed
        let other_train_schedule_set = create_train_schedule_set(&mut pool.get_ok()).await;
        create_simple_paced_train(&mut pool.get_ok(), other_train_schedule_set.timetable_id).await;
        let train_schedule_1 = simple_paced_train_base();
        let mut train_schedule_2 = simple_paced_train_base();
        train_schedule_2.paced.as_mut().unwrap().time_window =
            SignedDuration::from_mins(90).try_into().unwrap();
        train_schedule_2.paced.as_mut().unwrap().interval =
            SignedDuration::from_secs(45).try_into().unwrap();

        let _: Vec<TrainScheduleResponse> = app
            .post(
                format!(
                    "/train_schedule_sets/{}/train_schedules",
                    train_schedule_set.id
                )
                .as_str(),
            )
            .json(&vec![train_schedule_1, train_schedule_2])
            .await
            .assert_status(StatusCode::CREATED)
            .json();

        let response: Vec<TrainScheduleResponse> = app
            .get(
                format!(
                    "/train_schedule_sets/{}/train_schedules",
                    train_schedule_set.id
                )
                .as_str(),
            )
            .await
            .assert_status_ok()
            .json();

        assert_eq!(response.len(), 2);
        assert!(
            response.iter().all(
                |train_schedule| train_schedule.timetable_id == train_schedule_set.timetable_id
            )
        );
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn create_train_schedule_set_without_catalog_entry() {
        let app = test_app!().skip_authz().build();
        let train_schedule_set_form = TrainScheduleSetForm {
            catalog_entry_id: None,
            name: Some("test".to_string()),
            description: String::default(),
            published: false,
            timetable_type: schemas::timetable_type::TimetableType::Calendar,
        };
        let response: TrainScheduleSetResponse = app
            .post("/train_schedule_sets")
            .json(&train_schedule_set_form)
            .await
            .assert_status(StatusCode::CREATED)
            .json();

        let expected_response = TrainScheduleSetWithTimetable {
            id: 1,
            catalog_entry_id: None,
            name: Some("test".to_string()),
            description: String::default(),
            published: false,
            timetable_type: Default::default(),
            timetable_id: response.train_schedule_set.timetable_id,
        };

        assert_eq!(
            response,
            TrainScheduleSetResponse {
                train_schedule_set: expected_response,
                train_schedule_count: 0
            }
        );
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn train_schedule_post() {
        let app = test_app!().skip_authz().build();
        let pool = app.db_pool();

        let train_schedule_set = create_train_schedule_set(&mut pool.get_ok()).await;
        let train_schedule = simple_paced_train_base();
        // Insert train schedule

        let response: Vec<TrainScheduleResponse> = app
            .post(
                format!(
                    "/train_schedule_sets/{}/train_schedules",
                    train_schedule_set.id
                )
                .as_str(),
            )
            .json(&json!(vec![train_schedule]))
            .await
            .assert_status(StatusCode::CREATED)
            .json();
        assert_eq!(response.len(), 1);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn train_schedule_with_sub_category() {
        let app = test_app!().skip_authz().build();
        let pool = app.db_pool();

        let created_sub_category = simple_sub_category(
            "tjv",
            TrainMainCategory(schemas::rolling_stock::TrainMainCategory::HighSpeedTrain),
        )
        .create(&mut pool.get_ok())
        .await
        .expect("Failed to create sub category");

        let train_schedule_set = create_train_schedule_set(&mut pool.get_ok()).await;
        let mut train_schedule = simple_paced_train_base();
        train_schedule.train_occurrence.category = Some(TrainCategory::Sub {
            sub_category_code: created_sub_category.code.clone(),
        });

        // Insert train schedule

        let response: Vec<TrainScheduleResponse> = app
            .post(
                format!(
                    "/train_schedule_sets/{}/train_schedules",
                    train_schedule_set.id
                )
                .as_str(),
            )
            .json(&json!(vec![train_schedule]))
            .await
            .assert_status(StatusCode::CREATED)
            .json();

        assert_eq!(response.len(), 1);

        let created_paced_train =
            models::TrainSchedule::retrieve(pool.get_ok(), response.first().unwrap().id)
                .await
                .expect("Failed to retrieve updated paced train")
                .expect("Updated paced train not found");

        assert_eq!(
            created_paced_train.sub_category,
            Some(created_sub_category.code.clone())
        );
        let created_paced_train: schemas::paced_train::TrainSchedule =
            train_schedule_schema_from_model(created_paced_train, vec![]);

        assert_eq!(
            created_paced_train.train_occurrence.category,
            Some(TrainCategory::Sub {
                sub_category_code: created_sub_category.code.clone()
            })
        );
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn create_train_schedule_set_with_catalog_entry() {
        let app = test_app!().skip_authz().build();
        let db_pool = app.db_pool();
        let catalog_entry = create_catalog_entry(&mut db_pool.get().await.unwrap()).await;
        let catalog_entry_id = catalog_entry.id;
        let train_schedule_set_form = TrainScheduleSetForm {
            catalog_entry_id: Some(catalog_entry_id),
            name: Some("test".to_string()),
            description: String::default(),
            published: false,
            timetable_type: schemas::timetable_type::TimetableType::Calendar,
        };
        let response: TrainScheduleSetResponse = app
            .post("/train_schedule_sets")
            .json(&train_schedule_set_form)
            .await
            .assert_status(StatusCode::CREATED)
            .json();

        let expected_response = TrainScheduleSetWithTimetable {
            id: 1,
            catalog_entry_id: Some(catalog_entry_id),
            name: Some("test".to_string()),
            description: String::default(),
            published: false,
            timetable_type: models::timetable_type::TimetableType(
                schemas::timetable_type::TimetableType::Calendar,
            ),
            timetable_id: response.train_schedule_set.timetable_id,
        };

        assert_eq!(
            response,
            TrainScheduleSetResponse {
                train_schedule_set: expected_response,
                train_schedule_count: 0
            }
        );
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn get_train_schedule_set() {
        let app = test_app!().skip_authz().build();

        let db_pool = app.db_pool();
        let train_schedule_set = create_train_schedule_set(&mut db_pool.get().await.unwrap()).await;

        let response: TrainScheduleSetResponse = app
            .get(&format!("/train_schedule_sets/{}", train_schedule_set.id))
            .await
            .assert_status_ok()
            .json();

        assert_eq!(
            response,
            TrainScheduleSetResponse {
                train_schedule_set: TrainScheduleSetWithTimetable {
                    id: 1,
                    catalog_entry_id: None,
                    name: None,
                    description: String::default(),
                    published: false,
                    timetable_type: Default::default(),
                    timetable_id: response.train_schedule_set.timetable_id,
                },
                train_schedule_count: 0
            }
        );
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn get_train_schedule_set_counts_its_train_schedules() {
        let app = test_app!().skip_authz().build();
        let db_pool = app.db_pool();

        let train_schedule_set = create_train_schedule_set(&mut db_pool.get_ok()).await;
        create_simple_paced_train(&mut db_pool.get_ok(), train_schedule_set.timetable_id).await;
        create_simple_paced_train(&mut db_pool.get_ok(), train_schedule_set.timetable_id).await;
        // A train schedule of another train schedule set, which must not be counted
        let other_train_schedule_set = create_train_schedule_set(&mut db_pool.get_ok()).await;
        create_simple_paced_train(&mut db_pool.get_ok(), other_train_schedule_set.timetable_id)
            .await;

        let response: TrainScheduleSetResponse = app
            .get(&format!("/train_schedule_sets/{}", train_schedule_set.id))
            .await
            .assert_status_ok()
            .json();

        assert_eq!(response.train_schedule_count, 2);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn get_train_schedule_set_with_catalog_entry() {
        let app = test_app!().skip_authz().build();

        let db_pool = app.db_pool();
        let (train_schedule_set, catalog_entry) =
            create_train_schedule_set_linked_to_catalog_entry(&mut db_pool.get().await.unwrap())
                .await;

        let response: TrainScheduleSetResponse = app
            .get(&format!("/train_schedule_sets/{}", train_schedule_set.id))
            .await
            .assert_status_ok()
            .json();

        assert_eq!(
            response,
            TrainScheduleSetResponse {
                train_schedule_set: TrainScheduleSetWithTimetable {
                    id: 1,
                    catalog_entry_id: Some(catalog_entry.id),
                    name: Some("test_with_catalog_entry".into()),
                    description: String::default(),
                    published: false,
                    timetable_type: Default::default(),
                    timetable_id: response.train_schedule_set.timetable_id,
                },
                train_schedule_count: 0
            }
        );
    }

    async fn create_train_schedule_set_published(
        conn: &mut DbConnection,
    ) -> TrainScheduleSetWithTimetable {
        let catalog_entry = create_catalog_entry(conn).await;
        TrainScheduleSet::create_with_timetable(
            conn,
            Timetable::changeset()
                .catalog_entry_id(Some(catalog_entry.id))
                .name(Some("test".to_string()))
                .description(String::default())
                .published(true),
        )
        .await
        .expect("Failed to create train schedule set")
    }

    async fn create_train_schedule_set_with_timetable_type(
        conn: &mut DbConnection,
        timetable_type: models::timetable_type::TimetableType,
    ) -> TrainScheduleSetWithTimetable {
        let catalog_entry = create_catalog_entry(conn).await;
        TrainScheduleSet::create_with_timetable(
            conn,
            Timetable::changeset()
                .catalog_entry_id(Some(catalog_entry.id))
                .name(Some("test".to_string()))
                .description(String::default())
                .timetable_type(timetable_type.clone()),
        )
        .await
        .expect("Failed to create train schedule set")
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn get_train_schedule_sets_with_timetable_type() {
        let app = test_app!().skip_authz().build();
        let db_pool = app.db_pool();
        let train_schedule_set_1 =
            create_train_schedule_set(&mut db_pool.get().await.unwrap()).await;
        let train_schedule_set_2 = create_train_schedule_set_with_timetable_type(
            &mut db_pool.get().await.unwrap(),
            models::timetable_type::TimetableType(schemas::timetable_type::TimetableType::Hourly),
        )
        .await;
        let response: Vec<TrainScheduleSetResponse> = app
            .get("/train_schedule_sets?timetable_type=HOURLY")
            .await
            .assert_status_ok()
            .json();
        assert_eq!(response.len(), 1);
        assert_eq!(
            response,
            vec![TrainScheduleSetResponse {
                train_schedule_set: train_schedule_set_2,
                train_schedule_count: 0,
            }]
        );

        let response: Vec<TrainScheduleSetResponse> = app
            .get("/train_schedule_sets?timetable_type=CALENDAR")
            .await
            .assert_status_ok()
            .json();
        assert_eq!(response.len(), 1);
        assert_eq!(
            response,
            vec![TrainScheduleSetResponse {
                train_schedule_set: train_schedule_set_1.clone(),
                train_schedule_count: 0,
            }]
        );
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn get_train_schedule_sets() {
        let app = test_app!().skip_authz().build();
        let db_pool = app.db_pool();
        let train_schedule_set_1 =
            create_train_schedule_set(&mut db_pool.get().await.unwrap()).await;
        let train_schedule_set_2 =
            create_train_schedule_set_published(&mut db_pool.get().await.unwrap()).await;
        let response: Vec<TrainScheduleSetResponse> = app
            .get("/train_schedule_sets?published=false")
            .await
            .assert_status_ok()
            .json();
        assert_eq!(response.len(), 1);
        assert_eq!(
            response,
            vec![TrainScheduleSetResponse {
                train_schedule_set: train_schedule_set_1,
                train_schedule_count: 0,
            }]
        );

        let response: Vec<TrainScheduleSetResponse> = app
            .get("/train_schedule_sets?published=true")
            .await
            .assert_status_ok()
            .json();
        assert_eq!(response.len(), 1);
        assert_eq!(
            response,
            vec![TrainScheduleSetResponse {
                train_schedule_set: train_schedule_set_2.clone(),
                train_schedule_count: 0,
            }]
        );

        let response: Vec<TrainScheduleSetResponse> = app
            .get("/train_schedule_sets?catalog_entry_id=1")
            .await
            .assert_status_ok()
            .json();
        assert_eq!(response.len(), 1);
        assert_eq!(
            response,
            vec![TrainScheduleSetResponse {
                train_schedule_set: train_schedule_set_2,
                train_schedule_count: 0,
            }]
        );
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn delete_train_schedule_set() {
        let app = test_app!().skip_authz().build();

        let db_pool = app.db_pool();
        let train_schedule_set = create_train_schedule_set(&mut db_pool.get().await.unwrap()).await;
        let train_schedule_set_id = train_schedule_set.id;
        let train_schedule =
            create_simple_paced_train(&mut db_pool.get_ok(), train_schedule_set.timetable_id).await;
        app.delete(&format!("/train_schedule_sets/{}", train_schedule_set_id))
            .await
            .assert_status_no_content();

        assert!(
            !TrainScheduleSet::exists(&mut db_pool.get().await.unwrap(), train_schedule_set_id)
                .await
                .unwrap()
        );
        // Its train schedules are deleted along with it
        assert!(
            !models::TrainSchedule::exists(&mut db_pool.get_ok(), train_schedule.id)
                .await
                .unwrap()
        );
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn put_train_schedule_set() {
        let app = test_app!().skip_authz().build();

        let db_pool = app.db_pool();
        let train_schedule_set = create_train_schedule_set(&mut db_pool.get().await.unwrap()).await;
        let train_schedule_set_id = train_schedule_set.id;
        let train_schedule_set_form = TrainScheduleSetUpdateForm {
            catalog_entry_id: None,
            name: Some("test_updated".to_string()),
            description: "test description".to_string(),
            published: false,
        };
        let response: TrainScheduleSetResponse = app
            .put(&format!("/train_schedule_sets/{}", train_schedule_set_id))
            .json(&train_schedule_set_form)
            .await
            .assert_status_ok()
            .json();

        assert_eq!(
            response,
            TrainScheduleSetResponse {
                train_schedule_set: TrainScheduleSetWithTimetable {
                    id: train_schedule_set_id,
                    catalog_entry_id: None,
                    name: Some("test_updated".to_string()),
                    description: "test description".to_string(),
                    published: false,
                    timetable_type: models::timetable_type::TimetableType(
                        schemas::timetable_type::TimetableType::Calendar
                    ),
                    timetable_id: response.train_schedule_set.timetable_id,
                },
                train_schedule_count: 0
            }
        );
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn put_train_schedule_set_with_catalog_entry() {
        let app = test_app!().skip_authz().build();

        let db_pool = app.db_pool();
        let catalog_entry = create_catalog_entry(&mut db_pool.get().await.unwrap()).await;
        let train_schedule_set = create_train_schedule_set(&mut db_pool.get().await.unwrap()).await;
        let train_schedule_set_id = train_schedule_set.id;
        let train_schedule_set_form = TrainScheduleSetUpdateForm {
            catalog_entry_id: Some(catalog_entry.id),
            name: Some("test_updated".to_string()),
            description: "test description".to_string(),
            published: true,
        };
        let response: TrainScheduleSetResponse = app
            .put(&format!("/train_schedule_sets/{}", train_schedule_set_id))
            .json(&train_schedule_set_form)
            .await
            .assert_status_ok()
            .json();

        assert_eq!(
            response,
            TrainScheduleSetResponse {
                train_schedule_set: TrainScheduleSetWithTimetable {
                    id: train_schedule_set_id,
                    catalog_entry_id: Some(catalog_entry.id),
                    name: Some("test_updated".to_string()),
                    description: "test description".to_string(),
                    published: true,
                    timetable_type: Default::default(),
                    timetable_id: response.train_schedule_set.timetable_id,
                },
                train_schedule_count: 0
            }
        );
    }
}
