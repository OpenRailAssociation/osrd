use axum::extract::Query;
use database::DbConnection;
use database::DbConnectionPool;
use models::prelude::*;

use utoipa::IntoParams;
use utoipa::ToSchema;

use crate::views::DatabaseError;
use axum::extract::Json;
use axum::extract::State;
use models::Timetable;
use models::TrainScheduleSet;
use models::TrainScheduleSetWithTimetable;
use serde::Deserialize;
use serde::Serialize;
use std::sync::Arc;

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

#[derive(IntoParams, Serialize, Deserialize, ToSchema)]
#[into_params(parameter_in = Query)]
pub(in crate::views) struct TrainScheduleSetQueryParams {
    catalog_entry_id: Option<i64>,
    published: Option<bool>,
    #[serde(rename = "type")]
    timetable_type: Option<schemas::timetable_type::TimetableType>,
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

#[cfg(test)]
mod tests {

    use crate::fixtures::create_catalog_entry;
    use crate::fixtures::create_train_schedule_set;
    use crate::views::test_app;
    use crate::views::train_schedule_set::TrainScheduleSetResponse;
    use database::DbConnection;
    use models::Timetable;
    use models::TrainScheduleSet;
    use models::TrainScheduleSetWithTimetable;
    use models::prelude::*;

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
            .get("/train_schedule_sets?type=HOURLY")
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
            .get("/train_schedule_sets?type=CALENDAR")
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
}
