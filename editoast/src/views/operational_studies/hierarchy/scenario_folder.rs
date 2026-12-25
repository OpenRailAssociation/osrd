use authz::Role;
use axum::extract::Json;
use axum::extract::Path;
use axum::extract::Query;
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
use crate::views::pagination::PaginatedList as _;
use crate::views::pagination::PaginationQueryParams;
use crate::views::pagination::PaginationStats;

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
pub(in crate::views) enum ScenarioFolderError {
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
        ScenarioFolderError
    )
)]
pub(in crate::views) async fn get(
    State(AppState { db_pool, .. }): State<AppState>,
    Path(ScenarioFolderIdParam { folder_id }): Path<ScenarioFolderIdParam>,
) -> Result<Json<ScenarioFolderResponse>, ScenarioFolderError> {
    let response = db_pool
        .get()
        .await?
        .transaction(async move |mut conn| {
            let scenario_folder = ScenarioFolder::retrieve_or_fail(conn.clone(), folder_id, || {
                ScenarioFolderError::from(ScenarioFolderNotFound { folder_id })
            })
            .await?;
            Ok::<_, ScenarioFolderError>(ScenarioFolderResponse {
                path: scenario_folder.path(&mut conn).await?,
                scenario_folder,
            })
        })
        .await?;

    Ok(Json(response))
}

#[derive(Serialize, ToSchema)]
#[cfg_attr(test, derive(Deserialize))]
pub(in crate::views) struct ListScenarioFoldersResponse {
    #[serde(flatten)]
    stats: PaginationStats,
    results: Vec<ScenarioFolderResponse>,
}

#[derive(IntoParams, Deserialize)]
#[into_params(parameter_in = Query)]
pub(in crate::views) struct ListScenarioFoldersQueryParams {
    /// The id of the parent folder, root folders are returned if not provided
    parent_id: Option<i64>,
}

/// Return a list of folders
#[editoast_derive::route(Role::OperationalStudies)]
#[utoipa::path(
    get, path = "",
    tag = "scenario_folders",
    params(ListScenarioFoldersQueryParams, PaginationQueryParams<1000>),
    responses(
        (status = 200, description = "A paginated list of folders", body = inline(ListScenarioFoldersResponse)),
        ScenarioFolderError
    )
)]
pub(in crate::views) async fn list(
    State(AppState { db_pool, .. }): State<AppState>,
    Query(ListScenarioFoldersQueryParams { parent_id }): Query<ListScenarioFoldersQueryParams>,
    Query(pagination_params): Query<PaginationQueryParams<1000>>,
) -> Result<Json<ListScenarioFoldersResponse>, ScenarioFolderError> {
    use database::tables::scenario_folder::dsl;
    use diesel::ExpressionMethods as _;

    let conn = &mut db_pool.get().await?;

    let parent_path = match parent_id {
        Some(folder_id) => {
            ScenarioFolder::retrieve_or_fail(conn.clone(), folder_id, || {
                ScenarioFolderError::from(ScenarioFolderNotFound { folder_id })
            })
            .await?
            .path(conn)
            .await?
        }
        None => "/".to_owned(),
    };

    let settings = pagination_params
        .into_selection_settings()
        .filter(move || match parent_id {
            Some(_) => ScenarioFolder::PARENT_ID.eq(parent_id),
            None => FilterSetting::<ScenarioFolder>::new(dsl::parent_id.is_null()),
        })
        .order_by(|| ScenarioFolder::ID.asc());
    let (scenario_folders, stats) = ScenarioFolder::list_paginated(conn, settings).await?;

    let results = scenario_folders
        .into_iter()
        .map(|scenario_folder| ScenarioFolderResponse {
            path: format!("{parent_path}{}/", scenario_folder.name),
            scenario_folder,
        })
        .collect();

    Ok(Json(ListScenarioFoldersResponse { stats, results }))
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

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn scenario_folder_list_root() {
        let app = test_app!().build();
        let conn = &mut app.db_pool().get_ok();
        let root_1 = create_scenario_folder(conn, "root_1", None).await;
        let root_2 = create_scenario_folder(conn, "root_2", None).await;
        create_scenario_folder(conn, "child", Some(root_1.id)).await;
        let user = app
            .user("user", "User")
            .with_roles([Role::OperationalStudies])
            .create()
            .await;

        let response: ListScenarioFoldersResponse = app
            .get("/scenario_folders")
            .by_user(user.as_ref())
            .await
            .assert_status_ok()
            .json();

        let folders = response
            .results
            .into_iter()
            .map(|response| (response.scenario_folder, response.path))
            .collect::<Vec<_>>();
        assert_eq!(
            folders,
            vec![
                (root_1, "/root_1/".to_owned()),
                (root_2, "/root_2/".to_owned())
            ]
        );
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn scenario_folder_list_children() {
        let app = test_app!().build();
        let conn = &mut app.db_pool().get_ok();
        let root = create_scenario_folder(conn, "root", None).await;
        let child_1 = create_scenario_folder(conn, "child_1", Some(root.id)).await;
        let child_2 = create_scenario_folder(conn, "child_2", Some(root.id)).await;
        create_scenario_folder(conn, "grandchild", Some(child_1.id)).await;
        let user = app
            .user("user", "User")
            .with_roles([Role::OperationalStudies])
            .create()
            .await;

        let response: ListScenarioFoldersResponse = app
            .get("/scenario_folders")
            .by_user(user.as_ref())
            .add_query_param("parent_id", root.id)
            .await
            .assert_status_ok()
            .json();

        let folders = response
            .results
            .into_iter()
            .map(|response| (response.scenario_folder, response.path))
            .collect::<Vec<_>>();
        assert_eq!(
            folders,
            vec![
                (child_1, "/root/child_1/".to_owned()),
                (child_2, "/root/child_2/".to_owned())
            ]
        );
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn scenario_folder_list_pagination() {
        let app = test_app!().build();
        let conn = &mut app.db_pool().get_ok();
        let root = create_scenario_folder(conn, "root", None).await;
        create_scenario_folder(conn, "child_1", Some(root.id)).await;
        let child_2 = create_scenario_folder(conn, "child_2", Some(root.id)).await;
        let user = app
            .user("user", "User")
            .with_roles([Role::OperationalStudies])
            .create()
            .await;

        let response: ListScenarioFoldersResponse = app
            .get("/scenario_folders")
            .by_user(user.as_ref())
            .add_query_param("parent_id", root.id)
            .add_query_param("page", 2)
            .add_query_param("page_size", 1)
            .await
            .assert_status_ok()
            .json();

        assert_eq!(response.stats.count, 2);
        assert_eq!(response.results.len(), 1);
        assert_eq!(response.results[0].scenario_folder, child_2);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn scenario_folder_list_parent_not_found() {
        let app = test_app!().build();
        let user = app
            .user("user", "User")
            .with_roles([Role::OperationalStudies])
            .create()
            .await;

        app.get("/scenario_folders")
            .by_user(user.as_ref())
            .add_query_param("parent_id", -1)
            .await
            .assert_status_not_found();
    }
}
