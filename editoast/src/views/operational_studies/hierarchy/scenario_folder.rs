use authz::Role;
use axum::Extension;
use axum::extract::Json;
use axum::extract::Path;
use axum::extract::Query;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::IntoResponse;
use derive_more::From;
use editoast_derive::ViewError;
use jiff::Timestamp;
use models::prelude::*;
use models::scenario_folder::ScenarioFolder;
use models::tags::Tags;
use schemas::primitives::NonBlankString;
use serde::Deserialize;
use serde::Serialize;
use serde_with::rust::double_option;
use thiserror::Error;
use utoipa::IntoParams;
use utoipa::ToSchema;

use super::project::ImageError;
use super::project::check_image_content;
use crate::AppState;
use crate::authentication;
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

#[derive(Serialize, Deserialize, ToSchema)]
pub(in crate::views) struct ScenarioFolderCreateForm {
    #[schema(value_type = String, min_length = 1, max_length = 255)]
    pub name: NonBlankString,
    #[serde(default)]
    pub tags: Tags,
    pub parent_id: Option<i64>,
    pub image_id: Option<i64>,
}

impl ScenarioFolderCreateForm {
    fn into_changeset(self) -> Changeset<ScenarioFolder> {
        ScenarioFolder::changeset()
            .name(self.name.0)
            .created_at(Timestamp::now())
            .tags(self.tags)
            .parent_id(self.parent_id)
            .image_id(self.image_id)
    }
}

#[derive(Debug, Error, ViewError, From)]
pub(in crate::views) enum CreateScenarioFolderError {
    #[error(transparent)]
    ParentNotFound(
        #[from]
        #[view_error]
        ScenarioFolderNotFound,
    ),
    #[error(transparent)]
    Image(
        #[from]
        #[view_error]
        ImageError,
    ),
    #[error(transparent)]
    #[from(forward)]
    Database(#[view_error] DatabaseError),
}

/// Create a scenario folder
#[editoast_derive::route(Role::OperationalStudies)]
#[utoipa::path(
    post, path = "",
    tag = "scenario_folders",
    request_body = ScenarioFolderCreateForm,
    responses(
        (status = 201, body = ScenarioFolderResponse, description = "The created folder"),
        CreateScenarioFolderError
    )
)]
pub(in crate::views) async fn create(
    State(AppState { db_pool, .. }): State<AppState>,
    Extension(authn_state): Extension<authentication::State>,
    Json(form): Json<ScenarioFolderCreateForm>,
) -> Result<impl IntoResponse, CreateScenarioFolderError> {
    let created_by = authn_state.user().map(|user| user.0);
    let response = db_pool
        .get()
        .await?
        .transaction(async move |mut conn| {
            if let Some(folder_id) = form.parent_id {
                ScenarioFolder::exists_or_fail(&mut conn, folder_id, || {
                    CreateScenarioFolderError::from(ScenarioFolderNotFound { folder_id })
                })
                .await?;
            }
            if let Some(image_id) = form.image_id {
                check_image_content(&mut conn, image_id).await?;
            }

            let scenario_folder = form
                .into_changeset()
                .created_by(created_by)
                .create(&mut conn)
                .await?;
            Ok::<_, CreateScenarioFolderError>(ScenarioFolderResponse {
                path: scenario_folder.path(&mut conn).await?,
                scenario_folder,
            })
        })
        .await?;

    Ok((StatusCode::CREATED, Json(response)))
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

#[derive(Serialize, Deserialize, Default, PartialEq, ToSchema)]
pub(in crate::views) struct ScenarioFolderPatchForm {
    #[schema(value_type = Option<String>, min_length = 1, max_length = 255)]
    pub name: Option<NonBlankString>,
    pub tags: Option<Tags>,
    #[serde(default, with = "double_option")]
    pub parent_id: Option<Option<i64>>,
    #[serde(default, with = "double_option")]
    pub image_id: Option<Option<i64>>,
}

impl ScenarioFolderPatchForm {
    fn into_changeset(self) -> Changeset<ScenarioFolder> {
        ScenarioFolder::changeset()
            .flat_name(self.name.map(|name| name.0))
            .flat_tags(self.tags)
            .flat_parent_id(self.parent_id)
            .flat_image_id(self.image_id)
    }
}

#[derive(Debug, Error, ViewError, From)]
#[view_error(path = scenario_folder)]
pub(in crate::views) enum PatchScenarioFolderError {
    #[error(transparent)]
    NotFound(
        #[from]
        #[view_error]
        ScenarioFolderNotFound,
    ),
    #[error("A folder cannot be its own ancestor")]
    #[view_error(status = CONFLICT, path = parent_cycle)]
    ParentCycle,
    #[error(transparent)]
    Image(
        #[from]
        #[view_error]
        ImageError,
    ),
    #[error(transparent)]
    #[from(forward)]
    Database(#[view_error] DatabaseError),
}

impl From<models::scenario_folder::Error> for PatchScenarioFolderError {
    fn from(e: models::scenario_folder::Error) -> Self {
        match e {
            models::scenario_folder::Error::ParentCycle => Self::ParentCycle,
            models::scenario_folder::Error::Database(e) => Self::from(e),
        }
    }
}

/// Update a scenario folder
#[editoast_derive::route(Role::OperationalStudies)]
#[utoipa::path(
    patch, path = "",
    tag = "scenario_folders",
    params(ScenarioFolderIdParam),
    request_body = ScenarioFolderPatchForm,
    responses(
        (status = 200, body = ScenarioFolderResponse, description = "The scenario folder was updated successfully"),
        PatchScenarioFolderError
    )
)]
pub(in crate::views) async fn patch(
    State(AppState { db_pool, .. }): State<AppState>,
    Path(ScenarioFolderIdParam { folder_id }): Path<ScenarioFolderIdParam>,
    Json(form): Json<ScenarioFolderPatchForm>,
) -> Result<Json<ScenarioFolderResponse>, PatchScenarioFolderError> {
    let response = db_pool
        .get()
        .await?
        .transaction(async move |mut conn| {
            if let Some(Some(folder_id)) = form.parent_id {
                ScenarioFolder::exists_or_fail(&mut conn, folder_id, || {
                    PatchScenarioFolderError::from(ScenarioFolderNotFound { folder_id })
                })
                .await?;
            }
            if let Some(Some(image_id)) = form.image_id {
                check_image_content(&mut conn, image_id).await?;
            }

            let not_found = || PatchScenarioFolderError::from(ScenarioFolderNotFound { folder_id });
            let scenario_folder = if form == ScenarioFolderPatchForm::default() {
                ScenarioFolder::retrieve_or_fail(conn.clone(), folder_id, not_found).await?
            } else {
                form.into_changeset()
                    .update_or_fail(&mut conn, folder_id, not_found)
                    .await?
            };

            Ok::<_, PatchScenarioFolderError>(ScenarioFolderResponse {
                path: scenario_folder.path(&mut conn).await?,
                scenario_folder,
            })
        })
        .await?;

    Ok(Json(response))
}

/// Delete a scenario folder and all its content
#[editoast_derive::route(Role::OperationalStudies)]
#[utoipa::path(
    delete, path = "",
    tag = "scenario_folders",
    params(ScenarioFolderIdParam),
    responses(
        (status = 204, description = "The scenario folder was deleted successfully"),
        ScenarioFolderError
    )
)]
pub(in crate::views) async fn delete(
    State(AppState { db_pool, .. }): State<AppState>,
    Path(ScenarioFolderIdParam { folder_id }): Path<ScenarioFolderIdParam>,
) -> Result<impl IntoResponse, ScenarioFolderError> {
    ScenarioFolder::delete_static_or_fail(&mut db_pool.get().await?, folder_id, || {
        ScenarioFolderError::from(ScenarioFolderNotFound { folder_id })
    })
    .await?;
    Ok(StatusCode::NO_CONTENT)
}

#[cfg(test)]
mod tests {
    use models::scenario::Scenario;
    use pretty_assertions::assert_eq;
    use rstest::rstest;
    use serde_json::json;

    use super::*;
    use crate::fixtures::create_scenario_fixtures_set;
    use crate::fixtures::create_scenario_folder;
    use crate::views::test_app;
    use crate::views::test_app::TestRequestExt as _;

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn scenario_folder_post() {
        let app = test_app!().build();
        let parent = create_scenario_folder(&mut app.db_pool().get_ok(), "parent", None).await;
        let user = app
            .user("user", "User")
            .with_roles([Role::OperationalStudies])
            .create()
            .await;

        let response: ScenarioFolderResponse = app
            .post("/scenario_folders")
            .by_user(user.as_ref())
            .json(&json!({
                "name": "folder",
                "tags": ["tag"],
                "parent_id": parent.id,
            }))
            .await
            .assert_status(StatusCode::CREATED)
            .json();

        let folder = ScenarioFolder::retrieve(app.db_pool().get_ok(), response.scenario_folder.id)
            .await
            .expect("Failed to retrieve folder")
            .expect("Folder not found");
        assert_eq!(response.scenario_folder, folder);
        assert_eq!(response.path, "/parent/folder/");
        assert_eq!(folder.name, "folder");
        assert_eq!(folder.tags, Tags::new(vec!["tag".to_owned()]));
        assert_eq!(folder.parent_id, Some(parent.id));
        assert_eq!(folder.created_by, Some(user.id));
    }

    #[rstest]
    #[case::blank_name(json!({ "name": "" }), StatusCode::UNPROCESSABLE_ENTITY)]
    #[case::parent_not_found(json!({ "name": "folder", "parent_id": -1 }), StatusCode::NOT_FOUND)]
    #[case::image_not_found(json!({ "name": "folder", "image_id": -1 }), StatusCode::NOT_FOUND)]
    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn scenario_folder_post_failure(
        #[case] body: serde_json::Value,
        #[case] expected_status: StatusCode,
    ) {
        let app = test_app!().build();
        let user = app
            .user("user", "User")
            .with_roles([Role::OperationalStudies])
            .create()
            .await;

        app.post("/scenario_folders")
            .by_user(user.as_ref())
            .json(&body)
            .await
            .assert_status(expected_status);
    }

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

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn scenario_folder_patch() {
        let app = test_app!().build();
        let conn = &mut app.db_pool().get_ok();
        let parent = create_scenario_folder(conn, "parent", None).await;
        let folder = create_scenario_folder(conn, "folder", None).await;
        let user = app
            .user("user", "User")
            .with_roles([Role::OperationalStudies])
            .create()
            .await;

        let response: ScenarioFolderResponse = app
            .patch(&format!("/scenario_folders/{}", folder.id))
            .by_user(user.as_ref())
            .json(&json!({
                "name": "renamed",
                "tags": ["tag"],
                "parent_id": parent.id,
            }))
            .await
            .assert_status_ok()
            .json();

        let updated = ScenarioFolder::retrieve(app.db_pool().get_ok(), folder.id)
            .await
            .expect("Failed to retrieve folder")
            .expect("Folder not found");
        assert_eq!(response.scenario_folder, updated);
        assert_eq!(response.path, "/parent/renamed/");
        assert_eq!(
            updated,
            ScenarioFolder {
                name: "renamed".to_owned(),
                tags: Tags::new(vec!["tag".to_owned()]),
                parent_id: Some(parent.id),
                ..folder
            }
        );
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn scenario_folder_patch_move_to_root() {
        let app = test_app!().build();
        let conn = &mut app.db_pool().get_ok();
        let parent = create_scenario_folder(conn, "parent", None).await;
        let folder = create_scenario_folder(conn, "folder", Some(parent.id)).await;
        let user = app
            .user("user", "User")
            .with_roles([Role::OperationalStudies])
            .create()
            .await;

        let response: ScenarioFolderResponse = app
            .patch(&format!("/scenario_folders/{}", folder.id))
            .by_user(user.as_ref())
            .json(&json!({ "parent_id": null }))
            .await
            .assert_status_ok()
            .json();

        assert_eq!(response.scenario_folder.parent_id, None);
        assert_eq!(response.path, "/folder/");
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn scenario_folder_patch_empty_form() {
        let app = test_app!().build();
        let folder = create_scenario_folder(&mut app.db_pool().get_ok(), "folder", None).await;
        let user = app
            .user("user", "User")
            .with_roles([Role::OperationalStudies])
            .create()
            .await;

        let response: ScenarioFolderResponse = app
            .patch(&format!("/scenario_folders/{}", folder.id))
            .by_user(user.as_ref())
            .json(&json!({}))
            .await
            .assert_status_ok()
            .json();

        assert_eq!(response.scenario_folder, folder);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn scenario_folder_patch_parent_cycle() {
        let app = test_app!().build();
        let conn = &mut app.db_pool().get_ok();
        let parent = create_scenario_folder(conn, "parent", None).await;
        let child = create_scenario_folder(conn, "child", Some(parent.id)).await;
        let user = app
            .user("user", "User")
            .with_roles([Role::OperationalStudies])
            .create()
            .await;

        for parent_id in [parent.id, child.id] {
            app.patch(&format!("/scenario_folders/{}", parent.id))
                .by_user(user.as_ref())
                .json(&json!({ "parent_id": parent_id }))
                .await
                .assert_status(StatusCode::CONFLICT);
        }
    }

    #[rstest]
    #[case::blank_name(json!({ "name": "" }), StatusCode::UNPROCESSABLE_ENTITY)]
    #[case::parent_not_found(json!({ "parent_id": -1 }), StatusCode::NOT_FOUND)]
    #[case::image_not_found(json!({ "image_id": -1 }), StatusCode::NOT_FOUND)]
    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn scenario_folder_patch_failure(
        #[case] body: serde_json::Value,
        #[case] expected_status: StatusCode,
    ) {
        let app = test_app!().build();
        let folder = create_scenario_folder(&mut app.db_pool().get_ok(), "folder", None).await;
        let user = app
            .user("user", "User")
            .with_roles([Role::OperationalStudies])
            .create()
            .await;

        app.patch(&format!("/scenario_folders/{}", folder.id))
            .by_user(user.as_ref())
            .json(&body)
            .await
            .assert_status(expected_status);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn scenario_folder_patch_not_found() {
        let app = test_app!().build();
        let user = app
            .user("user", "User")
            .with_roles([Role::OperationalStudies])
            .create()
            .await;

        app.patch("/scenario_folders/-1")
            .by_user(user.as_ref())
            .json(&json!({ "name": "renamed" }))
            .await
            .assert_status_not_found();
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn scenario_folder_delete() {
        let app = test_app!().build();
        let conn = &mut app.db_pool().get_ok();
        let parent = create_scenario_folder(conn, "parent", None).await;
        let folder = create_scenario_folder(conn, "folder", Some(parent.id)).await;
        let child = create_scenario_folder(conn, "child", Some(folder.id)).await;
        let scenario = create_scenario_fixtures_set(conn, "scenario")
            .await
            .scenario;
        Scenario::changeset()
            .study_id(None)
            .folder_id(Some(child.id))
            .update(conn, scenario.id)
            .await
            .expect("Failed to move scenario");
        let user = app
            .user("user", "User")
            .with_roles([Role::OperationalStudies])
            .create()
            .await;

        app.delete(&format!("/scenario_folders/{}", folder.id))
            .by_user(user.as_ref())
            .await
            .assert_status_no_content();

        assert!(ScenarioFolder::exists(conn, parent.id).await.unwrap());
        assert!(!ScenarioFolder::exists(conn, folder.id).await.unwrap());
        assert!(!ScenarioFolder::exists(conn, child.id).await.unwrap());
        assert!(!Scenario::exists(conn, scenario.id).await.unwrap());
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn scenario_folder_delete_not_found() {
        let app = test_app!().build();
        let user = app
            .user("user", "User")
            .with_roles([Role::OperationalStudies])
            .create()
            .await;

        app.delete("/scenario_folders/-1")
            .by_user(user.as_ref())
            .await
            .assert_status_not_found();
    }
}
