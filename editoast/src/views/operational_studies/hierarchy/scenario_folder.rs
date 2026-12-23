use authz::Role;
use axum::extract::Json;
use axum::extract::Path;
use axum::extract::State;
use derive_more::From;
use editoast_derive::ViewError;
use models::prelude::*;
use models::scenario_folder::ScenarioFolder;
use serde::Deserialize;
use serde::Serialize;
use thiserror::Error;
use utoipa::IntoParams;
use utoipa::ToSchema;

use crate::AppState;
use crate::views::DatabaseError;

#[derive(IntoParams, Deserialize)]
pub(in crate::views) struct ScenarioFolderIdParam {
    folder_id: i64,
}

#[derive(Debug, Error, ViewError)]
#[error("Folder '{folder_id}' could not be found")]
#[view_error(status = NOT_FOUND, context, path = scenario_folder::not_found)]
pub(in crate::views) struct ScenarioFolderNotFound {
    pub folder_id: i64,
}

#[derive(Debug, Clone, Deserialize, Serialize, ToSchema)]
pub struct ScenarioFolderResponse {
    #[serde(flatten)]
    pub scenario_folder: ScenarioFolder,
    pub path: String,
}

#[derive(Debug, Error, ViewError, From)]
pub(in crate::views) enum GetScenarioFolderError {
    #[error(transparent)]
    NotFound(
        #[from]
        #[view_error]
        ScenarioFolderNotFound,
    ),
    #[error(transparent)]
    #[from(forward)]
    Database(#[view_error] DatabaseError),
}

/// Return a specific folder
#[editoast_derive::route(Role::OperationalStudies)]
#[utoipa::path(
    get, path = "",
    tag = "scenario_folders",
    params(ScenarioFolderIdParam),
    responses(
        (status = 200, body = ScenarioFolderResponse, description = "The requested folder"),
        GetScenarioFolderError
    )
)]
pub(in crate::views) async fn get(
    State(AppState { db_pool, .. }): State<AppState>,
    Path(ScenarioFolderIdParam { folder_id }): Path<ScenarioFolderIdParam>,
) -> Result<Json<ScenarioFolderResponse>, GetScenarioFolderError> {
    let response = db_pool
        .get()
        .await?
        .transaction(async move |mut conn| {
            let scenario_folder = ScenarioFolder::retrieve_or_fail(conn.clone(), folder_id, || {
                GetScenarioFolderError::from(ScenarioFolderNotFound { folder_id })
            })
            .await?;
            Ok::<_, GetScenarioFolderError>(ScenarioFolderResponse {
                path: scenario_folder.path(&mut conn).await?,
                scenario_folder,
            })
        })
        .await?;

    Ok(Json(response))
}

#[cfg(test)]
mod tests {
    use pretty_assertions::assert_eq;

    use super::*;
    use crate::fixtures::create_scenario_folder;
    use crate::views::test_app;
    use crate::views::test_app::TestRequestExt as _;

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn scenario_folder_get() {
        let app = test_app!().build();
        let conn = &mut app.db_pool().get_ok();
        let root = create_scenario_folder(conn, "root", None).await;
        let child = create_scenario_folder(conn, "child", Some(root.id)).await;
        let folder = create_scenario_folder(conn, "folder", Some(child.id)).await;
        let user = app
            .user("user", "User")
            .with_roles([Role::OperationalStudies])
            .create()
            .await;

        let response: ScenarioFolderResponse = app
            .get(&format!("/scenario_folders/{}", folder.id))
            .by_user(user.as_ref())
            .await
            .assert_status_ok()
            .json();

        assert_eq!(response.scenario_folder, folder);
        assert_eq!(response.path, "/root/child/folder/");
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn scenario_folder_get_forbidden() {
        let app = test_app!().build();
        let folder = create_scenario_folder(&mut app.db_pool().get_ok(), "folder", None).await;
        let user = app.user("user", "User").create().await;

        app.get(&format!("/scenario_folders/{}", folder.id))
            .by_user(user.as_ref())
            .await
            .assert_status_forbidden();
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn scenario_folder_get_not_found() {
        let app = test_app!().build();
        let user = app
            .user("user", "User")
            .with_roles([Role::OperationalStudies])
            .create()
            .await;

        app.get("/scenario_folders/-1")
            .by_user(user.as_ref())
            .await
            .assert_status_not_found();
    }
}
