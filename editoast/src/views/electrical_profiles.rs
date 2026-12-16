use std::collections::HashMap;
use std::sync::Arc;

use authz::Role;
use axum::extract::Json;
use axum::extract::Path;
use axum::extract::Query;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::IntoResponse;
use database::DbConnectionPool;
use derive_more::From;
use editoast_derive::ViewError;
use schemas::infra::ElectricalProfileSetData;
use schemas::infra::LevelValues;
use serde::Deserialize;
use thiserror::Error;
use utoipa::IntoParams;

use crate::views::DatabaseError;
use models::ElectricalProfileSet;
use models::LightElectricalProfileSet;
use models::prelude::*;

#[derive(IntoParams)]
#[expect(unused, reason = "only used as an OpenAPI schema")]
pub struct ElectricalProfileSetId {
    electrical_profile_set_id: i64,
}

#[derive(Debug, thiserror::Error, ViewError)]
#[error("Electrical Profile Set '{electrical_profile_set_id}', could not be found")]
#[view_error(status = NOT_FOUND, context, path = electrical_profiles::not_found)]
pub(in crate::views) struct ElectricalProfileNotFound {
    electrical_profile_set_id: i64,
}

#[derive(Debug, Error, ViewError, From)]
pub(in crate::views) enum ElectricalProfilesError {
    #[error(transparent)]
    NotFound(
        #[from]
        #[view_error]
        ElectricalProfileNotFound,
    ),
    #[error(transparent)]
    #[from(database::DatabaseError, database::DatabasePoolError, models::Error)]
    Database(#[view_error] DatabaseError),
}

/// Retrieve the list of ids and names of electrical profile sets available
#[editoast_derive::route]
#[utoipa::path(
    get, path = "",
    tag = "electrical_profiles",
    responses(
        (status = 200, body = Vec<LightElectricalProfileSet>, description = "The list of ids and names of electrical profile sets available"),
        DatabaseError,
    )
)]
pub(in crate::views) async fn list(
    State(db_pool): State<Arc<DbConnectionPool>>,
) -> Result<Json<Vec<LightElectricalProfileSet>>, DatabaseError> {
    let mut conn = db_pool.get().await?;
    Ok(Json(ElectricalProfileSet::list_light(&mut conn).await?))
}

/// Return a specific set of electrical profiles
#[editoast_derive::route]
#[utoipa::path(
    get, path = "",
    tag = "electrical_profiles",
    params(ElectricalProfileSetId),
    responses(
        (status = 200, body = ElectricalProfileSetData, description = "The list of electrical profiles in the set"),
        ElectricalProfilesError
    )
)]
pub(in crate::views) async fn get(
    State(db_pool): State<Arc<DbConnectionPool>>,
    Path(electrical_profile_set_id): Path<i64>,
) -> Result<Json<ElectricalProfileSetData>, ElectricalProfilesError> {
    let ep_set = ElectricalProfileSet::retrieve_or_fail(
        db_pool.get().await?,
        electrical_profile_set_id,
        || {
            ElectricalProfilesError::NotFound(ElectricalProfileNotFound {
                electrical_profile_set_id,
            })
        },
    )
    .await?;
    Ok(Json(ep_set.data))
}

/// Return the electrical profile value order for this set
#[editoast_derive::route]
#[utoipa::path(
    get, path = "",
    tag = "electrical_profiles",
    params(ElectricalProfileSetId),
    responses(
        (status = 200,
            body = HashMap<String, LevelValues>,
            description = "A dictionary mapping electrification modes to a list of electrical profiles ordered by decreasing strength",
            example = json!({
                "1500V": ["A", "B", "C"],
                "25000V": ["25000V", "22500V", "20000V"]
            })
        ),
        ElectricalProfilesError
    )
)]
pub(in crate::views) async fn get_level_order(
    State(db_pool): State<Arc<DbConnectionPool>>,
    Path(electrical_profile_set_id): Path<i64>,
) -> Result<Json<HashMap<String, LevelValues>>, ElectricalProfilesError> {
    let ep_set = ElectricalProfileSet::retrieve_or_fail(
        db_pool.get().await?,
        electrical_profile_set_id,
        || {
            ElectricalProfilesError::NotFound(ElectricalProfileNotFound {
                electrical_profile_set_id,
            })
        },
    )
    .await?;
    Ok(Json(ep_set.data.level_order))
}

/// Delete an electrical profile set
#[editoast_derive::route(Role::OperationalStudies)]
#[utoipa::path(
    delete, path = "",
    tag = "electrical_profiles",
    params(ElectricalProfileSetId),
    responses(
        (status = 204, description = "The electrical profile was deleted successfully"),
        DatabaseError
    )
)]
pub(in crate::views) async fn delete(
    State(db_pool): State<Arc<DbConnectionPool>>,
    Path(electrical_profile_set_id): Path<i64>,
) -> Result<impl IntoResponse, DatabaseError> {
    let conn = &mut db_pool.get().await?;
    let deleted = ElectricalProfileSet::delete_static(conn, electrical_profile_set_id).await?;
    if deleted {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Ok(StatusCode::NOT_FOUND)
    }
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub(in crate::views) struct ElectricalProfileQueryArgs {
    name: String,
}

/// import a new electrical profile set
#[editoast_derive::route(Role::OperationalStudies)]
#[utoipa::path(
    post, path = "",
    tag = "electrical_profiles",
    params(ElectricalProfileQueryArgs),
    request_body = ElectricalProfileSetData,
    responses(
        (status = 200, body = ElectricalProfileSet, description = "The list of ids and names of electrical profile sets available"),
        DatabaseError
    )
)]
pub(in crate::views) async fn post_electrical_profile(
    State(db_pool): State<Arc<DbConnectionPool>>,
    Query(ep_set_name): Query<ElectricalProfileQueryArgs>,
    Json(ep_data): Json<ElectricalProfileSetData>,
) -> Result<Json<ElectricalProfileSet>, DatabaseError> {
    let ep_set = ElectricalProfileSet::changeset()
        .name(ep_set_name.name)
        .data(ep_data);
    let conn = &mut db_pool.get().await?;
    Ok(Json(ep_set.create(conn).await?))
}

#[cfg(test)]
mod tests {
    use pretty_assertions::assert_eq;

    use super::*;
    use crate::fixtures::create_electrical_profile_set;
    use crate::views::test_app;
    use schemas::infra::ElectricalProfile;
    use schemas::infra::TrackRange;

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn get_electrical_profile_list() {
        let app = test_app!().skip_authz().build();
        let pool = app.db_pool();

        let _set_1 = create_electrical_profile_set(&mut pool.get_ok()).await;
        let _set_2 = create_electrical_profile_set(&mut pool.get_ok()).await;

        let response: Vec<LightElectricalProfileSet> = app
            .get("/electrical_profile_set")
            .await
            .assert_status_ok()
            .json();

        assert!(response.len() >= 2);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn get_unexisting_electrical_profile() {
        let app = test_app!().skip_authz().build();

        app.get("/electrical_profile_set/666")
            .await
            .assert_status_not_found();
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn get_electrical_profile() {
        let app = test_app!().skip_authz().build();
        let pool = app.db_pool();

        let electrical_profile_set = create_electrical_profile_set(&mut pool.get_ok()).await;

        app.get(&format!(
            "/electrical_profile_set/{}",
            electrical_profile_set.id
        ))
        .await
        .assert_status_ok();
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn get_unexisting_electrical_profile_level_order() {
        let app = test_app!().skip_authz().build();

        app.get("/electrical_profile_set/666/level_order")
            .await
            .assert_status_not_found();
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn get_level_order_some() {
        let app = test_app!().skip_authz().build();
        let pool = app.db_pool();

        let electrical_profile_set = create_electrical_profile_set(&mut pool.get_ok()).await;

        let level_order: HashMap<String, Vec<String>> = app
            .get(&format!(
                "/electrical_profile_set/{}/level_order",
                electrical_profile_set.id
            ))
            .await
            .assert_status_ok()
            .json();

        assert_eq!(level_order.len(), 1);
        assert_eq!(&level_order["25000V"], &vec!["25000V", "22500V", "20000V"]);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn delete_unexisting_electrical_profile() {
        let app = test_app!().skip_authz().build();
        app.delete("/electrical_profile_set/666")
            .await
            .assert_status_not_found();
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn delete_electrical_profile() {
        let app = test_app!().skip_authz().build();
        let pool = app.db_pool();

        let electrical_profile_set = create_electrical_profile_set(&mut pool.get_ok()).await;

        app.delete(&format!(
            "/electrical_profile_set/{}",
            electrical_profile_set.id
        ))
        .await
        .assert_status_no_content();

        let exists = ElectricalProfileSet::exists(&mut pool.get_ok(), electrical_profile_set.id)
            .await
            .expect("Failed to check if electrical profile set exists");

        assert!(!exists);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn post() {
        let app = test_app!().skip_authz().build();
        let pool = app.db_pool();

        let ep_set = ElectricalProfileSetData {
            levels: vec![ElectricalProfile {
                value: "A".to_string(),
                power_class: "1".to_string(),
                track_ranges: vec![TrackRange::default()],
            }],
            level_order: Default::default(),
        };

        let created_ep: ElectricalProfileSet = app
            .post("/electrical_profile_set/?name=elec")
            .json(&ep_set)
            .await
            .assert_status_ok()
            .json();

        let created_ep = ElectricalProfileSet::retrieve(pool.get_ok(), created_ep.id)
            .await
            .expect("Failed to retrieve created electrical profile set")
            .expect("Electrical profile set not found");

        assert_eq!(created_ep.name, "elec");
    }
}
