use std::sync::Arc;

use crate::views::DatabaseError;
use crate::views::pagination::PaginatedList as _;
use crate::views::pagination::PaginationQueryParams;
use crate::views::pagination::PaginationStats;
use authz::Role;
use axum::Json;
use axum::extract::Path;
use axum::extract::Query;
use axum::extract::State;
use axum::http::StatusCode;
use database::DbConnectionPool;
use derive_more::From;
use editoast_derive::ViewError;
use models::TowedRollingStock;
use models::prelude::*;
use serde::Deserialize;
use serde::Serialize;
use thiserror::Error;
use utoipa::IntoParams;
use utoipa::ToSchema;

use schemas::TowedRollingStock as TowedRollingStockForm;

#[derive(Debug, Error, ViewError)]
#[error("Towed rolling stock '{towed_rolling_stock_id}' could not be found")]
#[view_error(status = NOT_FOUND, context, path = towed_rolling_stocks::id_not_found)]
pub(in crate::views) struct IdNotFound {
    towed_rolling_stock_id: i64,
}

#[derive(Debug, Error, ViewError, From)]
pub(in crate::views) enum TowedRollingStocksError {
    #[error(transparent)]
    IdNotFound(
        #[from]
        #[view_error]
        IdNotFound,
    ),
    #[error(transparent)]
    #[from(database::DatabaseError, database::DatabasePoolError, models::Error)]
    Database(#[view_error] DatabaseError),
}

#[derive(Debug, Deserialize, IntoParams, ToSchema)]
#[into_params(parameter_in = Query)]
pub(in crate::views) struct PostTowedRollingStockQueryParams {
    #[serde(default)]
    locked: bool,
}

/// Create a towed rolling stock
#[editoast_derive::route(Role::OperationalStudies)]
#[utoipa::path(
    post, path = "",
    tag = "rolling_stock",
    params(PostTowedRollingStockQueryParams),
    request_body = TowedRollingStockForm,
    responses(
        (status = 200, description = "The created towed rolling stock", body = TowedRollingStock),
        DatabaseError
    )
)]
pub(in crate::views) async fn post(
    State(db_pool): State<Arc<DbConnectionPool>>,
    Query(query_params): Query<PostTowedRollingStockQueryParams>,
    Json(towed_rolling_stock_form): Json<TowedRollingStockForm>,
) -> Result<Json<TowedRollingStock>, DatabaseError> {
    let conn = &mut db_pool.get().await?;
    let rolling_stock_changeset: Changeset<TowedRollingStock> = towed_rolling_stock_form.into();

    let rolling_stock = rolling_stock_changeset
        .locked(query_params.locked)
        .version(0)
        .create(conn)
        .await?;

    Ok(Json(rolling_stock))
}

#[derive(Serialize, ToSchema)]
#[cfg_attr(test, derive(Deserialize))]
pub(in crate::views) struct TowedRollingStockCountList {
    results: Vec<TowedRollingStock>,
    #[serde(flatten)]
    stats: PaginationStats,
}

#[editoast_derive::route]
#[utoipa::path(
    get, path = "",
    tag = "rolling_stock",
    params(PaginationQueryParams<50>),
    responses(
        (status = 200, body = inline(TowedRollingStockCountList)),
        DatabaseError
    )
)]
pub(in crate::views) async fn get_list(
    State(db_pool): State<Arc<DbConnectionPool>>,
    Query(page_settings): Query<PaginationQueryParams<50>>,
) -> Result<Json<TowedRollingStockCountList>, DatabaseError> {
    let settings = page_settings
        .into_selection_settings()
        .order_by(|| TowedRollingStock::ID.asc());
    let (towed_rolling_stocks, stats) =
        TowedRollingStock::list_paginated(&mut db_pool.get().await?, settings).await?;

    Ok(Json(TowedRollingStockCountList {
        results: towed_rolling_stocks,
        stats,
    }))
}

#[derive(Debug, IntoParams, Deserialize)]
pub struct TowedRollingStockIdParam {
    towed_rolling_stock_id: i64,
}

#[editoast_derive::route]
#[utoipa::path(
    get, path = "",
    tag = "rolling_stock",
    params(TowedRollingStockIdParam),
    responses(
        (status = 200, body = TowedRollingStock, description = "The requested towed rolling stock"),
        TowedRollingStocksError
    )
)]
pub(in crate::views) async fn get_by_id(
    State(db_pool): State<Arc<DbConnectionPool>>,
    Path(TowedRollingStockIdParam {
        towed_rolling_stock_id,
    }): Path<TowedRollingStockIdParam>,
) -> Result<Json<TowedRollingStock>, TowedRollingStocksError> {
    let towed_rolling_stock =
        TowedRollingStock::retrieve_or_fail(db_pool.get().await?, towed_rolling_stock_id, || {
            TowedRollingStocksError::from(IdNotFound {
                towed_rolling_stock_id,
            })
        })
        .await?;
    Ok(Json(towed_rolling_stock))
}

#[derive(Debug, Error, ViewError, From)]
#[view_error(path = towed_rolling_stocks)]
pub(in crate::views) enum PutTowedRollingStocksError {
    #[error("Towed rolling stock '{towed_rolling_stock_id}' is locked")]
    #[view_error(status = CONFLICT, context)]
    IsLocked { towed_rolling_stock_id: i64 },
    #[error(transparent)]
    IdNotFound(
        #[from]
        #[view_error]
        IdNotFound,
    ),
    #[error(transparent)]
    #[from(database::DatabaseError, database::DatabasePoolError, models::Error)]
    Database(#[view_error] DatabaseError),
}

#[editoast_derive::route(Role::OperationalStudies)]
#[utoipa::path(
    put, path = "",
    tag = "rolling_stock",
    params(TowedRollingStockIdParam),
    request_body = TowedRollingStockForm,
    responses(
        (status = 200, description = "The modified towed rolling stock", body = TowedRollingStock),
        PutTowedRollingStocksError
    )
)]
pub(in crate::views) async fn put_by_id(
    State(db_pool): State<Arc<DbConnectionPool>>,
    Path(TowedRollingStockIdParam {
        towed_rolling_stock_id,
    }): Path<TowedRollingStockIdParam>,
    Json(towed_rolling_stock_form): Json<TowedRollingStockForm>,
) -> Result<Json<TowedRollingStock>, PutTowedRollingStocksError> {
    let new_towed_rolling_stock = db_pool
        .get()
        .await?
        .transaction::<_, PutTowedRollingStocksError, _, _>(async move |conn| {
            let existing_rolling_stock =
                TowedRollingStock::retrieve_or_fail(conn.clone(), towed_rolling_stock_id, || {
                    PutTowedRollingStocksError::from(IdNotFound {
                        towed_rolling_stock_id,
                    })
                })
                .await?;

            if existing_rolling_stock.locked {
                return Err(PutTowedRollingStocksError::IsLocked {
                    towed_rolling_stock_id,
                });
            }

            if towed_rolling_stock_form != existing_rolling_stock.clone().into() {
                let mut towed_rolling_stock_changeset: Changeset<TowedRollingStock> =
                    towed_rolling_stock_form.clone().into();
                towed_rolling_stock_changeset.version = Some(&existing_rolling_stock.version + 1);
                let new_towed_rolling_stock = towed_rolling_stock_changeset
                    .update(&mut conn.clone(), towed_rolling_stock_id)
                    .await?
                    .ok_or(PutTowedRollingStocksError::from(IdNotFound {
                        towed_rolling_stock_id,
                    }))?;
                Ok(new_towed_rolling_stock)
            } else {
                Ok(existing_rolling_stock)
            }
        })
        .await?;

    Ok(Json(new_towed_rolling_stock))
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(in crate::views) struct TowedRollingStockLockedForm {
    /// New locked value
    pub locked: bool,
}

#[editoast_derive::route(Role::OperationalStudies)]
#[utoipa::path(
    patch, path = "",
    tag = "rolling_stock",
    params(TowedRollingStockIdParam),
    request_body = TowedRollingStockLockedForm,
    responses(
        (status = 204, description = "No content when successful"),
        TowedRollingStocksError
    )
)]
pub(in crate::views) async fn patch_by_id_locked(
    State(db_pool): State<Arc<DbConnectionPool>>,
    Path(towed_rolling_stock_id): Path<i64>,
    Json(TowedRollingStockLockedForm { locked }): Json<TowedRollingStockLockedForm>,
) -> Result<StatusCode, TowedRollingStocksError> {
    let conn = &mut db_pool.get().await?;

    TowedRollingStock::changeset()
        .locked(locked)
        .update_or_fail(conn, towed_rolling_stock_id, || {
            TowedRollingStocksError::from(IdNotFound {
                towed_rolling_stock_id,
            })
        })
        .await?;

    Ok(StatusCode::NO_CONTENT)
}

#[cfg(test)]
mod tests {
    use super::TowedRollingStockCountList;
    use crate::views::test_app;
    use crate::views::test_app::TestApp;
    use models::TowedRollingStock;
    use unit_system::units;

    use serde_json::json;
    use uuid::Uuid;

    const LOCKED: bool = true;
    const UNLOCKED: bool = false;

    async fn create_towed_rolling_stock(
        app: &TestApp,
        name: &str,
        locked: bool,
    ) -> TowedRollingStock {
        let towed_rolling_stock_json = json!({
            "name": name,
            "label": name,
            "locked": locked,
            "mass": 42000,
            "length": 16500,
            "comfort_acceleration": 0.05,
            "startup_acceleration": 0.05,
            "inertia_coefficient": 1.0,
            "rolling_resistance": {
                "type": "yoda",
                "A": 1000.0,
                "B": 100.0,
                "C": 10.0,
            },
            "const_gamma": 1.0,
        });

        app.post("/towed_rolling_stock")
            .add_query_param("locked", locked)
            .json(&towed_rolling_stock_json)
            .await
            .assert_status_ok()
            .json()
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn create_and_list_towed_rolling_stock() {
        let app = test_app!().skip_authz().build();
        let name = Uuid::new_v4().to_string();
        let towed_rolling_stock = create_towed_rolling_stock(&app, &name, LOCKED).await;

        let towed_rolling_stocks: TowedRollingStockCountList = app
            .get("/towed_rolling_stock")
            .add_query_param("page_size", 50)
            .await
            .assert_status_ok()
            .json();

        assert!(
            towed_rolling_stocks
                .results
                .iter()
                .any(|trs| trs.id == towed_rolling_stock.id)
        );
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn get_unknown_towed_rolling_stock() {
        let app = test_app!().skip_authz().build();

        let id: i64 = rand::random();

        app.get(&format!("/towed_rolling_stock/{id}"))
            .await
            .assert_status_not_found();
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn create_and_get_towed_rolling_stock() {
        let app = test_app!().skip_authz().build();

        let name = Uuid::new_v4().to_string();
        let created_towed_rolling_stock = create_towed_rolling_stock(&app, &name, LOCKED).await;

        assert_eq!(created_towed_rolling_stock.name, name);

        let id = created_towed_rolling_stock.id;

        let get_towed_rolling_stock: TowedRollingStock = app
            .get(&format!("/towed_rolling_stock/{id}"))
            .await
            .assert_status_ok()
            .json();

        assert_eq!(get_towed_rolling_stock, created_towed_rolling_stock);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn modify_unknown_towed_rolling_stock() {
        let app = test_app!().skip_authz().build();

        let name = Uuid::new_v4().to_string();
        let towed_rolling_stock = create_towed_rolling_stock(&app, &name, UNLOCKED).await;

        let id: i64 = rand::random(); // <-- doesn't exist
        app.put(&format!("/towed_rolling_stock/{id}"))
            .json(&towed_rolling_stock)
            .await
            .assert_status_not_found();
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn modify_towed_rolling_stock() {
        let app = test_app!().skip_authz().build();

        let name = Uuid::new_v4().to_string();
        let mut towed_rolling_stock = create_towed_rolling_stock(&app, &name, UNLOCKED).await;

        let id = towed_rolling_stock.id;
        towed_rolling_stock.mass = units::kilogram::new(13000.0);
        let updated_towed_rolling_stock: TowedRollingStock = app
            .put(&format!("/towed_rolling_stock/{id}"))
            .json(&towed_rolling_stock)
            .await
            .assert_status_ok()
            .json();

        assert_eq!(updated_towed_rolling_stock.name, name);
        assert_eq!(
            updated_towed_rolling_stock.mass,
            units::kilogram::new(13000.0)
        );
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn modify_lock_on_unknown_towed_rolling_stock() {
        let app = test_app!().skip_authz().build();

        let id: i64 = rand::random(); // <-- doesn't exist
        app.patch(&format!("/towed_rolling_stock/{id}/locked"))
            .json(&json!({ "locked": false }))
            .await
            .assert_status_not_found();
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn modify_locked_towed_rolling_stock_fails() {
        let app = test_app!().skip_authz().build();

        let name = Uuid::new_v4().to_string();
        let mut towed_rolling_stock = create_towed_rolling_stock(&app, &name, LOCKED).await;

        let id = towed_rolling_stock.id;
        towed_rolling_stock.mass = units::kilogram::new(13000.0);
        app.put(&format!("/towed_rolling_stock/{id}"))
            .json(&towed_rolling_stock)
            .await
            .assert_status_conflict();
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn modify_locked_towed_rolling_stock_after_unlocked() {
        let app = test_app!().skip_authz().build();

        let name = Uuid::new_v4().to_string();
        let mut towed_rolling_stock = create_towed_rolling_stock(&app, &name, LOCKED).await;

        let id = towed_rolling_stock.id;
        towed_rolling_stock.mass = units::kilogram::new(13000.0);
        app.patch(&format!("/towed_rolling_stock/{id}/locked"))
            .json(&json!({ "locked": false }))
            .await
            .assert_status_no_content();
        app.put(&format!("/towed_rolling_stock/{id}"))
            .json(&towed_rolling_stock)
            .await
            .assert_status_ok();
    }
}
