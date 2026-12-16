use authz;
use axum::extract::Json;
use axum::extract::Path;
use axum::extract::Query;
use axum::extract::State;
use axum::response::IntoResponse;
use database::DbConnection;
use database::DbConnectionPool;
use editoast_derive::ViewError;
use itertools::Itertools as _;
use schemas::rolling_stock::SubCategory;
use serde::Serialize;
use std::sync::Arc;
use thiserror::Error;
use utoipa::IntoParams;
use utoipa::ToSchema;

use crate::views::DatabaseError;
use crate::views::pagination::PaginatedList as _;
use crate::views::pagination::PaginationQueryParams;
use crate::views::pagination::PaginationStats;
use models::prelude::*;

#[derive(Debug, Error, ViewError, derive_more::From)]
#[view_error(path = sub_categories)]
pub(in crate::views) enum CreateSubCategoryError {
    #[error("Sub category '{code}', is already used")]
    #[view_error(status = BAD_REQUEST, context)]
    CodeAlreadyUsed { code: String },
    #[error(transparent)]
    #[from(database::DatabaseError, database::DatabasePoolError, models::Error)]
    Database(#[view_error] DatabaseError),
}

impl From<models::sub_category::Error> for CreateSubCategoryError {
    fn from(e: models::sub_category::Error) -> Self {
        match e {
            models::sub_category::Error::CodeAlreadyUsed { code } => Self::CodeAlreadyUsed { code },
            models::sub_category::Error::Database(error) => Self::from(error),
        }
    }
}

#[derive(Debug, Error, ViewError, derive_more::From)]
#[view_error(path = sub_categories)]
pub(in crate::views) enum DeleteSubCategoryError {
    #[error("Sub category '{code}', could not be found")]
    #[view_error(status = NOT_FOUND, context)]
    NotFound { code: String },
    #[error(transparent)]
    #[from(database::DatabaseError, database::DatabasePoolError, models::Error)]
    Database(#[view_error] DatabaseError),
}

#[derive(Debug, Serialize, ToSchema)]
#[cfg_attr(test, derive(serde::Deserialize))]
pub(in crate::views) struct SubCategoryPage {
    results: Vec<SubCategory>,
    #[serde(flatten)]
    stats: PaginationStats,
}

#[editoast_derive::route]
#[utoipa::path(
    get, path = "",
    tag = "sub_categories",
    params(PaginationQueryParams<1000>),
    responses(
        (status = 200, description = "The list of sub categories", body = SubCategoryPage),
        DatabaseError,
    ),
)]
pub(in crate::views) async fn get_sub_categories(
    State(db_pool): State<Arc<DbConnectionPool>>,
    Query(pagination): Query<PaginationQueryParams<1000>>,
) -> Result<Json<SubCategoryPage>, DatabaseError> {
    let mut conn = db_pool.get().await?;

    let (sub_categories, stats) = models::SubCategory::list_paginated(
        &mut conn,
        pagination
            .into_selection_settings()
            .order_by(move || models::SubCategory::ID.asc()),
    )
    .await?;

    Ok(Json(SubCategoryPage {
        results: sub_categories.into_iter().map_into().collect(),
        stats,
    }))
}

#[editoast_derive::route(authz::Role::Admin)]
#[utoipa::path(
    post, path = "",
    tag = "sub_categories",
    request_body = Vec<SubCategory>,
    responses(
        (status = 200, description = "Create sub categories", body = Vec<SubCategory>),
        CreateSubCategoryError
    ),
)]
pub(in crate::views) async fn create_sub_categories(
    State(db_pool): State<Arc<DbConnectionPool>>,
    Json(data): Json<Vec<SubCategory>>,
) -> Result<Json<Vec<SubCategory>>, CreateSubCategoryError> {
    let conn = &mut db_pool.get().await?;

    let sub_categories: Vec<Changeset<models::SubCategory>> = data.into_iter().map_into().collect();

    let sub_categories: Vec<_> = models::SubCategory::create_batch(conn, sub_categories).await?;

    let sub_categories = sub_categories.into_iter().map_into().collect();

    Ok(Json(sub_categories))
}

#[derive(IntoParams)]
#[expect(unused, reason = "only used as an OpenAPI schema")]
struct SubCategoryCodeParam {
    code: String,
}

#[editoast_derive::route(authz::Role::Admin)]
#[utoipa::path(
    delete, path = "",
    tag = "sub_categories",
    params(SubCategoryCodeParam),
    responses(
        (status = 204, description = "Delete a sub category"),
        DeleteSubCategoryError
    ),
)]
pub(in crate::views) async fn delete_sub_category(
    State(db_pool): State<Arc<DbConnectionPool>>,
    Path(code): Path<String>,
) -> Result<impl IntoResponse, DeleteSubCategoryError> {
    let conn = db_pool.get().await?;

    conn.transaction(|mut tx| {
        Box::pin(async move { delete_sub_category_and_fallback_to_main(&mut tx, code).await })
    })
    .await?;

    Ok(axum::http::StatusCode::NO_CONTENT)
}

#[tracing::instrument(skip(conn))]
async fn delete_sub_category_and_fallback_to_main(
    conn: &mut DbConnection,
    code: String,
) -> Result<(), DeleteSubCategoryError> {
    let sub_category = models::SubCategory::retrieve_or_fail(conn.clone(), code.clone(), || {
        DeleteSubCategoryError::NotFound { code: code.clone() }
    })
    .await?;

    let sub_category_code = Some(sub_category.code.clone());
    let paced_trains_ids: Vec<i64> = models::TrainSchedule::list(
        conn,
        SelectionSettings::new()
            .filter(move || models::TrainSchedule::SUB_CATEGORY.eq(sub_category_code.clone())),
    )
    .await?
    .into_iter()
    .map(|paced_train| paced_train.id)
    .collect();

    let _: (Vec<_>, _) = models::TrainSchedule::changeset()
        .main_category(Some(sub_category.main_category.clone()))
        .sub_category(None)
        .update_batch(conn, paced_trains_ids)
        .await?;

    sub_category.delete(conn).await?;
    Ok(())
}

#[cfg(test)]
pub mod tests {
    use models::rolling_stock::TrainMainCategory;
    use pretty_assertions::assert_eq;

    use schemas::rolling_stock::SubCategory;
    use serde_json::json;

    use crate::fixtures::create_train_schedule_set;
    use crate::fixtures::simple_paced_train_changeset;
    use crate::fixtures::simple_sub_category;
    use crate::views::sub_categories::SubCategoryPage;
    use crate::views::test_app;
    use models::prelude::*;

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn sub_category_post() {
        let app = test_app!().skip_authz().build();
        let db_pool = app.db_pool();

        let response: Vec<SubCategory> = app
            .post("/sub_category")
            .json(&json!([
                {
                    "code": "tjv",
                    "name": "TJV",
                    "main_category": schemas::rolling_stock::TrainMainCategory::HighSpeedTrain,
                    "color": "#FF0000",
                    "background_color": "#FF0000",
                    "hovered_color": "#FF0000",
                },
                {
                    "code": "ter",
                    "name": "TER",
                    "main_category": schemas::rolling_stock::TrainMainCategory::CommuterTrain,
                    "color": "#00FF00",
                    "background_color": "#00FF00",
                    "hovered_color": "#00FF00",
                }
            ]))
            .await
            .assert_status_ok()
            .json();
        let created_sub_category1 = response.first().unwrap();

        let sub_category_1 =
            models::SubCategory::retrieve(db_pool.get_ok(), created_sub_category1.code.clone())
                .await
                .expect("Failed to retrieve sub category")
                .expect("Sub category not found")
                .into();

        assert_eq!(created_sub_category1, &sub_category_1);

        let created_sub_category2 = &response[1];
        let sub_category_2 =
            models::SubCategory::retrieve(db_pool.get_ok(), created_sub_category2.code.clone())
                .await
                .expect("Failed to retrieve sub category")
                .expect("Sub category not found")
                .into();

        assert_eq!(created_sub_category2, &sub_category_2);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn sub_category_duplicated_post() {
        let app = test_app!().skip_authz().build();

        app.post("/sub_category")
            .json(&json!([
                {
                    "code": "tjv",
                    "name": "TJV",
                    "main_category": schemas::rolling_stock::TrainMainCategory::HighSpeedTrain,
                    "color": "#FF0000",
                    "background_color": "#FF0000",
                    "hovered_color": "#FF0000",
                },
                {
                    "code": "tjv",
                    "name": "TJV",
                    "main_category": schemas::rolling_stock::TrainMainCategory::CommuterTrain,
                    "color": "#00FF00",
                    "background_color": "#00FF00",
                    "hovered_color": "#00FF00",
                }
            ]))
            .await
            .assert_status_bad_request();
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn sub_category_get() {
        let app = test_app!().skip_authz().build();
        let db_pool = app.db_pool();

        let created_sub_category_1 = simple_sub_category(
            "tjv",
            TrainMainCategory(schemas::rolling_stock::TrainMainCategory::HighSpeedTrain),
        )
        .create(&mut db_pool.get_ok())
        .await
        .expect("Failed to create sub category");

        let created_sub_category_2 = simple_sub_category(
            "ter",
            TrainMainCategory(schemas::rolling_stock::TrainMainCategory::HighSpeedTrain),
        )
        .create(&mut db_pool.get_ok())
        .await
        .expect("Failed to create sub category");

        let response: SubCategoryPage = app.get("/sub_category").await.assert_status_ok().json();
        assert_eq!(
            response.results,
            vec![created_sub_category_1.into(), created_sub_category_2.into()]
        );
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn sub_category_delete() {
        let app = test_app!().skip_authz().build();
        let db_pool = app.db_pool();

        let created_sub_category = simple_sub_category(
            "tjv",
            TrainMainCategory(schemas::rolling_stock::TrainMainCategory::HighSpeedTrain),
        )
        .create(&mut db_pool.get_ok())
        .await
        .expect("Failed to create sub category");

        let train_schedule_set = create_train_schedule_set(&mut db_pool.get_ok()).await;

        let paced_train_1 = simple_paced_train_changeset(train_schedule_set.timetable_id)
            .main_category(None)
            .sub_category(Some(created_sub_category.code.clone()));
        let paced_train_1 = paced_train_1
            .create(&mut db_pool.get_ok())
            .await
            .expect("Failed to create paced train");

        let paced_train_2 = simple_paced_train_changeset(train_schedule_set.timetable_id)
            .main_category(None)
            .sub_category(Some(created_sub_category.code.clone()));
        let paced_train_2 = paced_train_2
            .create(&mut db_pool.get_ok())
            .await
            .expect("Failed to create paced train");

        app.delete(&format!(
            "/sub_category/{}",
            created_sub_category.code.clone()
        ))
        .await
        .assert_status_no_content();

        let paced_train_1 = models::TrainSchedule::retrieve(db_pool.get_ok(), paced_train_1.id)
            .await
            .expect("Failed to retrieve paced train")
            .expect("Paced train 1 not found");

        let paced_train_2 = models::TrainSchedule::retrieve(db_pool.get_ok(), paced_train_2.id)
            .await
            .expect("Failed to retrieve paced train")
            .expect("Paced train 2 not found");

        assert_eq!(paced_train_1.sub_category, None);
        assert_eq!(paced_train_2.sub_category, None);

        assert_eq!(
            paced_train_1.main_category,
            Some(TrainMainCategory(
                schemas::rolling_stock::TrainMainCategory::HighSpeedTrain
            ))
        );
        assert_eq!(
            paced_train_2.main_category,
            Some(TrainMainCategory(
                schemas::rolling_stock::TrainMainCategory::HighSpeedTrain
            ))
        );

        let exists =
            models::SubCategory::exists(&mut db_pool.get_ok(), created_sub_category.code.clone())
                .await
                .expect("Failed to retrieve sub category");

        assert!(!exists);
    }
}
