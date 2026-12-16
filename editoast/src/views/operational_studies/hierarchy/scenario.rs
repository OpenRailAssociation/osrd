pub mod events;

use authz::ProjectPrivilege;
use authz::Role;
use authz::v2::project_privilege_check;
use axum::Extension;
use axum::extract::Json;
use axum::extract::Path;
use axum::extract::Query;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::IntoResponse;
use database::DbConnection;
use derive_more::From;
use editoast_derive::ViewError;
use models::prelude::*;
use serde::Deserialize;
use serde::Serialize;
use serde_with::rust::double_option;
use std::ops::DerefMut as _;
use thiserror::Error;
use utoipa::IntoParams;
use utoipa::ToSchema;

use super::OperationalStudiesOrderingParam;
use super::study::StudyError;
use crate::AppState;
use crate::authentication;
use crate::views::AuthorizerError;
use crate::views::DatabaseError;
use crate::views::infra::InfraNotFound;
use crate::views::operational_studies::hierarchy::project::ProjectNotFound;
use crate::views::operational_studies::hierarchy::study::StudyNotFound;
use crate::views::pagination::PaginatedList as _;
use crate::views::pagination::PaginationQueryParams;
use crate::views::pagination::PaginationStats;
use jiff::Timestamp;
use models::Infra;
use models::project::Project;
use models::scenario::Scenario;
use models::scenario_timetable::ScenarioTimetable;
use models::study::Study;
use models::tags::Tags;
use models::timetable::TimetableSummary;

#[derive(IntoParams, Deserialize)]
pub(in crate::views) struct ScenarioIdParam {
    pub(in crate::views::operational_studies) scenario_id: i64,
}

/// This structure is used by the post endpoint to create a scenario
#[derive(Serialize, Deserialize, Default, ToSchema)]
pub(in crate::views) struct ScenarioCreateForm {
    pub name: String,
    #[serde(default)]
    pub description: String,
    pub infra_id: i64,
    #[serde(default)]
    pub timetable_ids: Vec<i64>,
    pub study_id: i64,
    #[serde(default)]
    pub tags: Tags,
    pub electrical_profile_set_id: Option<i64>,
}

impl ScenarioCreateForm {
    pub fn into_changeset(self) -> Changeset<Scenario> {
        Scenario::changeset()
            .name(self.name)
            .description(self.description)
            .creation_date(Timestamp::now())
            .last_modification(Timestamp::now())
            .infra_id(self.infra_id)
            .tags(self.tags)
            .electrical_profile_set_id(self.electrical_profile_set_id)
            .study_id(self.study_id)
    }
}

#[derive(Debug, Error, ViewError)]
#[error("Scenario '{scenario_id}', could not be found")]
#[view_error(status = NOT_FOUND, context, path = scenario::not_found)]
pub(in crate::views) struct ScenarioNotFound {
    pub scenario_id: i64,
}

#[derive(Debug, Error, ViewError, From)]
pub(in crate::views) enum ScenarioError {
    #[error(transparent)]
    NotFound(
        #[from]
        #[view_error]
        ScenarioNotFound,
    ),
    #[error(transparent)]
    #[from(database::DatabaseError, database::DatabasePoolError, models::Error)]
    Database(#[view_error] DatabaseError),
}

impl From<models::scenario::Error> for ScenarioError {
    fn from(e: models::scenario::Error) -> Self {
        match e {
            models::scenario::Error::NotFound { scenario_id } => {
                ScenarioError::from(ScenarioNotFound { scenario_id })
            }
            models::scenario::Error::Database(e) => ScenarioError::from(e),
        }
    }
}

#[derive(Debug, Clone, Deserialize, Serialize, ToSchema)]
pub struct ScenarioWithDetails {
    #[serde(flatten)]
    pub scenario: Scenario,
    pub infra_name: String,
    pub train_schedules_count: i64,
    pub timetable_summaries: Vec<TimetableSummary>,
}

impl ScenarioWithDetails {
    pub(in crate::views) async fn from_scenario(
        scenario: Scenario,
        conn: &mut DbConnection,
    ) -> Result<Self, DatabaseError> {
        let timetable_summaries = TimetableSummary::from_scenario(&scenario, conn).await?;

        Ok(Self {
            infra_name: scenario.infra_name(conn).await?,
            train_schedules_count: scenario.train_schedules_count(conn).await?,
            scenario,
            timetable_summaries,
        })
    }
}

#[derive(Debug, Clone, Deserialize, Serialize, ToSchema)]
pub struct ScenarioResponse {
    #[serde(flatten)]
    pub scenario: Scenario,
    pub infra_name: String,
    pub train_schedules_count: i64,
    pub project: Project,
    pub study: Study,
    pub timetable_summaries: Vec<TimetableSummary>,
}

impl ScenarioResponse {
    pub fn new(
        scenarios_with_details: ScenarioWithDetails,
        project: Project,
        study: Study,
    ) -> Self {
        Self {
            scenario: scenarios_with_details.scenario,
            infra_name: scenarios_with_details.infra_name,
            train_schedules_count: scenarios_with_details.train_schedules_count,
            project,
            study,
            timetable_summaries: scenarios_with_details.timetable_summaries,
        }
    }
}

#[derive(Debug, Error, ViewError, From)]
pub(in crate::views) enum CreateScenarioError {
    #[error(transparent)]
    InfraNotFound(
        #[from]
        #[view_error]
        InfraNotFound,
    ),
    #[error(transparent)]
    Authorizer(
        #[from]
        #[view_error]
        AuthorizerError,
    ),
    #[error(transparent)]
    #[from(models::study::Error)]
    Study(#[view_error] StudyError),
    #[error(transparent)]
    #[from(database::DatabaseError, database::DatabasePoolError, models::Error)]
    Database(
        #[from]
        #[view_error]
        DatabaseError,
    ),
}

/// Create a scenario
#[editoast_derive::route(Role::OperationalStudies)]
#[utoipa::path(
    post, path = "",
    tag = "scenarios",
    request_body = ScenarioCreateForm,
    responses(
        (status = 201, body = ScenarioWithDetails, description = "The created scenario"),
        CreateScenarioError
    )
)]
pub(in crate::views) async fn create(
    State(AppState {
        db_pool, openfga, ..
    }): State<AppState>,
    Extension(authn_state): Extension<authentication::State>,
    Json(data): Json<ScenarioCreateForm>,
) -> Result<impl IntoResponse, CreateScenarioError> {
    let infra_id = data.infra_id;
    let study_id = data.study_id;
    let timetable_ids = data.timetable_ids.clone();
    let scenario_cs = data.into_changeset();

    let authorizer = authn_state.authorizer(&openfga);
    let details = Study::transactional_content_update(
        db_pool.get().await?,
        study_id,
        async move |mut conn, study, project| {
            project_privilege_check(authz::Project(project.id), ProjectPrivilege::HasAccess)
                .run::<AuthorizerError, _>(&authorizer)
                .await?;

            Infra::exists_or_fail(&mut conn, infra_id, || {
                CreateScenarioError::from(InfraNotFound { infra_id })
            })
            .await?;

            let scenario = scenario_cs.study_id(study.id).create(&mut conn).await?;
            for timetable_id in timetable_ids {
                ScenarioTimetable::changeset()
                    .scenario_id(scenario.id)
                    .timetable_id(timetable_id)
                    .create(&mut conn)
                    .await?;
            }

            let details = ScenarioWithDetails::from_scenario(scenario, &mut conn).await?;
            Ok::<_, CreateScenarioError>(details)
        },
    )
    .await??;

    Ok((StatusCode::CREATED, Json(details)))
}

#[derive(Debug, Error, ViewError, From)]
pub(in crate::views) enum DeleteScenarioError {
    #[error(transparent)]
    #[from(models::study::Error)]
    Study(#[view_error] StudyError),
    #[error(transparent)]
    NotFound(
        #[from]
        #[view_error]
        ScenarioNotFound,
    ),
    #[error(transparent)]
    Authorizer(
        #[from]
        #[view_error]
        AuthorizerError,
    ),
    #[error(transparent)]
    #[from(database::DatabaseError, database::DatabasePoolError, models::Error)]
    Database(#[view_error] DatabaseError),
}

/// Delete a scenario
#[editoast_derive::route(Role::OperationalStudies)]
#[utoipa::path(
    delete, path = "",
    tag = "scenarios",
    params(ScenarioIdParam),
    responses(
        (status = 204, description = "The scenario was deleted successfully"),
        DeleteScenarioError
    )
)]
pub(in crate::views) async fn delete(
    State(AppState {
        db_pool, openfga, ..
    }): State<AppState>,
    Extension(authn_state): Extension<authentication::State>,
    Path(ScenarioIdParam { scenario_id }): Path<ScenarioIdParam>,
) -> Result<impl IntoResponse, DeleteScenarioError> {
    let conn = db_pool.get().await?;
    let authorizer = authn_state.authorizer(&openfga);

    conn.transaction(async move |conn| {
        let scenario = Scenario::retrieve_or_fail(conn.clone(), scenario_id, || {
            DeleteScenarioError::from(ScenarioNotFound { scenario_id })
        })
        .await?;

        Study::transactional_content_update(
            conn,
            scenario.study_id,
            async move |mut conn, _study, project| {
                project_privilege_check(authz::Project(project.id), ProjectPrivilege::HasAccess)
                    .run::<AuthorizerError, _>(&authorizer)
                    .await?;

                scenario.delete(&mut conn).await?;
                Ok::<_, DeleteScenarioError>(())
            },
        )
        .await??;

        Ok::<_, DeleteScenarioError>(())
    })
    .await?;

    Ok(StatusCode::NO_CONTENT)
}

/// This structure is used by the patch endpoint to patch a scenario
#[derive(Serialize, Deserialize, Default, ToSchema)]
pub(in crate::views) struct ScenarioPatchForm {
    pub name: Option<String>,
    pub description: Option<String>,
    pub tags: Option<Tags>,
    pub infra_id: Option<i64>,
    #[serde(default, with = "double_option")]
    pub electrical_profile_set_id: Option<Option<i64>>,
    pub timetable_ids: Option<Vec<i64>>,
}

impl ScenarioPatchForm {
    pub fn into_changeset(self) -> Changeset<Scenario> {
        Scenario::changeset()
            .flat_name(self.name)
            .flat_description(self.description)
            .flat_tags(self.tags)
            .flat_infra_id(self.infra_id)
            .flat_electrical_profile_set_id(self.electrical_profile_set_id)
            .last_modification(Timestamp::now())
    }
}

#[derive(Debug, Error, ViewError, From)]
pub(in crate::views) enum PatchScenarioError {
    #[error(transparent)]
    InfraNotFound(
        #[from]
        #[view_error]
        InfraNotFound,
    ),
    #[error(transparent)]
    NotFound(
        #[from]
        #[view_error]
        ScenarioNotFound,
    ),
    #[error(transparent)]
    Authorizer(
        #[from]
        #[view_error]
        AuthorizerError,
    ),
    #[error(transparent)]
    #[from(models::scenario::Error)]
    Models(#[view_error] ScenarioError),
    #[error(transparent)]
    #[from(database::DatabaseError, database::DatabasePoolError, models::Error)]
    Database(
        #[from]
        #[view_error]
        DatabaseError,
    ),
}

/// Update a scenario
#[editoast_derive::route(Role::OperationalStudies)]
#[utoipa::path(
    patch, path = "",
    tag = "scenarios",
    params(ScenarioIdParam),
    request_body = ScenarioPatchForm,
    responses(
        (status = 200, body = ScenarioWithDetails, description = "The scenario was updated successfully"),
        PatchScenarioError
    )
)]
pub(in crate::views) async fn patch(
    State(AppState {
        db_pool, openfga, ..
    }): State<AppState>,
    Extension(authn_state): Extension<authentication::State>,
    Path(ScenarioIdParam { scenario_id }): Path<ScenarioIdParam>,
    Json(form): Json<ScenarioPatchForm>,
) -> Result<impl IntoResponse, PatchScenarioError> {
    let authorizer = authn_state.authorizer(&openfga);
    let details = Scenario::transactional_content_update(
        db_pool.get().await?,
        scenario_id,
        async move |mut conn, _scenario, _study, project| {
            project_privilege_check(authz::Project(project.id), ProjectPrivilege::HasAccess)
                .run::<AuthorizerError, _>(&authorizer)
                .await?;

            if let Some(infra_id) = form.infra_id {
                Infra::exists_or_fail(&mut conn, infra_id, || {
                    PatchScenarioError::from(InfraNotFound { infra_id })
                })
                .await?;
            }

            if let Some(ref timetable_ids) = form.timetable_ids {
                use database::tables::scenario_timetable::dsl;
                use diesel::prelude::*;
                diesel_async::RunQueryDsl::execute(
                    diesel::delete(
                        dsl::scenario_timetable.filter(dsl::scenario_id.eq(scenario_id)),
                    ),
                    conn.write().await.deref_mut(),
                )
                .await
                .map_err(database::DatabaseError::from)?;

                let scenario_timetable_cs = timetable_ids.iter().map(|timetable_id| {
                    ScenarioTimetable::changeset()
                        .scenario_id(scenario_id)
                        .timetable_id(*timetable_id)
                });
                ScenarioTimetable::create_batch::<_, Vec<_>>(&mut conn, scenario_timetable_cs)
                    .await?;
            }

            let scenario_cs = form.into_changeset();
            let scenario = scenario_cs
                .update_or_fail(&mut conn, scenario_id, || {
                    PatchScenarioError::from(ScenarioNotFound { scenario_id })
                })
                .await?;

            let details = ScenarioWithDetails::from_scenario(scenario, &mut conn).await?;
            Ok::<_, PatchScenarioError>(details)
        },
    )
    .await??;

    Ok(Json(details))
}

#[derive(Debug, Error, ViewError, From)]
pub(in crate::views) enum GetScenarioError {
    #[error(transparent)]
    ProjectNotFound(
        #[from]
        #[view_error]
        ProjectNotFound,
    ),
    #[error(transparent)]
    ScenarioNotFound(
        #[from]
        #[view_error]
        ScenarioNotFound,
    ),
    #[error(transparent)]
    StudyNotFound(
        #[from]
        #[view_error]
        StudyNotFound,
    ),
    #[error(transparent)]
    Authorizer(
        #[from]
        #[view_error]
        AuthorizerError,
    ),
    #[error(transparent)]
    #[from(database::DatabaseError, database::DatabasePoolError, models::Error)]
    Database(
        #[from]
        #[view_error]
        DatabaseError,
    ),
}

/// Return a specific scenario
#[editoast_derive::route(Role::OperationalStudies)]
#[utoipa::path(
    get, path = "",
    tag = "scenarios",
    params(ScenarioIdParam),
    responses(
        (status = 200, body = ScenarioResponse, description = "The requested scenario"),
        GetScenarioError
    )
)]
pub(in crate::views) async fn get(
    State(AppState {
        db_pool, openfga, ..
    }): State<AppState>,
    Extension(authn_state): Extension<authentication::State>,
    Path(ScenarioIdParam { scenario_id }): Path<ScenarioIdParam>,
) -> Result<Json<ScenarioResponse>, GetScenarioError> {
    let (details, project, study) = db_pool
        .get()
        .await?
        .transaction(async move |mut conn| {
            let scenario = Scenario::retrieve_or_fail(conn.clone(), scenario_id, || {
                GetScenarioError::from(ScenarioNotFound { scenario_id })
            })
            .await?;
            let study = Study::retrieve_or_fail(conn.clone(), scenario.study_id, || {
                GetScenarioError::from(StudyNotFound {
                    study_id: scenario.study_id,
                })
            })
            .await?;
            let project = Project::retrieve_or_fail(conn.clone(), study.project_id, || {
                GetScenarioError::from(ProjectNotFound {
                    project_id: study.project_id,
                })
            })
            .await?;

            Ok::<_, GetScenarioError>((
                ScenarioWithDetails::from_scenario(scenario, &mut conn).await?,
                project,
                study,
            ))
        })
        .await?;

    project_privilege_check(authz::Project(project.id), ProjectPrivilege::HasAccess)
        .run::<AuthorizerError, _>(&authn_state.authorizer(&openfga))
        .await?;

    Ok(Json(ScenarioResponse::new(details, project, study)))
}

#[derive(Serialize, ToSchema)]
#[cfg_attr(test, derive(Deserialize))]
pub(in crate::views) struct ListScenariosResponse {
    #[serde(flatten)]
    stats: PaginationStats,
    results: Vec<ScenarioWithDetails>,
}

#[derive(IntoParams, Deserialize)]
#[into_params(parameter_in = Query)]
pub(in crate::views) struct ListScenariosQueryParams {
    #[param(inline)]
    study_id: i64,
}

#[derive(Debug, Error, ViewError, From)]
pub(in crate::views) enum ListScenarioError {
    #[error(transparent)]
    Authorizer(
        #[from]
        #[view_error]
        AuthorizerError,
    ),
    #[error(transparent)]
    StudyNotFound(
        #[from]
        #[view_error]
        StudyNotFound,
    ),
    #[error(transparent)]
    #[from(database::DatabaseError, database::DatabasePoolError, models::Error)]
    Database(
        #[from]
        #[view_error]
        DatabaseError,
    ),
}

/// Return a list of scenarios
#[editoast_derive::route(Role::OperationalStudies)]
#[utoipa::path(
    get, path = "",
    tag = "scenarios",
    params(ListScenariosQueryParams, PaginationQueryParams<1000>, OperationalStudiesOrderingParam),
    responses(
        (status = 200, description = "A paginated list of scenarios", body = inline(ListScenariosResponse)),
        ListScenarioError
    )
)]
pub(in crate::views) async fn list(
    State(AppState {
        db_pool, openfga, ..
    }): State<AppState>,
    Extension(authn_state): Extension<authentication::State>,
    Query(ListScenariosQueryParams { study_id }): Query<ListScenariosQueryParams>,
    Query(pagination_params): Query<PaginationQueryParams<1000>>,
    Query(OperationalStudiesOrderingParam { ordering }): Query<OperationalStudiesOrderingParam>,
) -> Result<Json<ListScenariosResponse>, ListScenarioError> {
    let conn = &mut db_pool.get().await?;

    let settings = pagination_params
        .into_selection_settings()
        .order_by(move || ordering.as_scenario_ordering())
        .filter(move || Scenario::STUDY_ID.eq(study_id));

    let project_id = Study::retrieve_or_fail(conn.clone(), study_id, || {
        ListScenarioError::from(StudyNotFound { study_id })
    })
    .await?
    .project_id;

    authz::v2::project_privilege_check(authz::Project(project_id), ProjectPrivilege::HasAccess)
        .run::<AuthorizerError, _>(&authn_state.authorizer(&openfga))
        .await?;

    let (scenarios, stats) = Scenario::list_paginated(conn, settings).await?;

    let futures = scenarios
        .into_iter()
        .zip(std::iter::repeat(&db_pool).map(|p| p.get()))
        .map(|(scenario, conn)| async {
            ScenarioWithDetails::from_scenario(scenario, &mut conn.await?).await
        });
    let results = futures::future::try_join_all(futures).await?;

    Ok(Json(ListScenariosResponse { stats, results }))
}

#[cfg(test)]
mod tests {
    use authz::ProjectGrant;
    use pretty_assertions::assert_eq;

    use rstest::rstest;
    use serde_json::json;

    use super::*;
    #[cfg(test)]
    use crate::fixtures::ScenarioFixtureSet;
    use crate::fixtures::create_empty_infra;
    use crate::fixtures::create_project;
    use crate::fixtures::create_scenario_fixtures_set;
    use crate::fixtures::create_study;
    use crate::fixtures::create_timetable;
    use crate::views::test_app;
    use crate::views::test_app::TestApp;
    use crate::views::test_app::TestRequestExt as _;

    pub fn scenario_url(scenario_id: Option<i64>) -> String {
        format!(
            "/scenarios/{}",
            scenario_id.map_or_else(|| "".to_owned(), |v| v.to_string())
        )
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn scenarios_get() {
        let app = test_app!().build();
        let fixtures = create_scenario_fixtures_set(&mut app.db_pool().get_ok(), "scenario").await;
        let user = app
            .user("owner", "Owner")
            .with_roles([Role::OperationalStudies])
            .with_project_grant(fixtures.project_id, ProjectGrant::Owner)
            .create()
            .await;
        let response: ScenarioResponse = app
            .get(&format!("/scenarios/{}", fixtures.scenario.id))
            .by_user(user.as_ref())
            .await
            .assert_status_ok()
            .json();

        assert_eq!(response.scenario, fixtures.scenario);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn scenarios_get_admin_allowed() {
        let app = test_app!().build();
        let fixtures = create_scenario_fixtures_set(&mut app.db_pool().get_ok(), "scenario").await;
        let admin = app
            .user("admin", "Admin")
            .with_roles([Role::Admin])
            .create()
            .await;
        app.get(&format!("/scenarios/{}", fixtures.scenario.id))
            .by_user(admin.as_ref())
            .await
            .assert_status_ok();
    }

    #[rstest]
    #[case::no_role(
        test_app!().build(),
        create_scenario_fixtures_set(&mut app.db_pool().get_ok(), "scenario").await,
        app
            .user("bob", "Bob")
            .with_project_grant(fixtures.project_id, ProjectGrant::Owner)
            .create()
            .await
    )]
    #[case::no_grant(
        test_app!().build(),
        create_scenario_fixtures_set(&mut app.db_pool().get_ok(), "scenario").await,
        app
            .user("bob", "Bob")
            .with_roles([Role::OperationalStudies])
            .create()
            .await
    )]
    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn scenario_get_forbidden(
        #[case] app: TestApp,
        #[case] fixtures: ScenarioFixtureSet,
        #[case] user_forbidden: authz::identity::User,
    ) {
        let user_authorized = app
            .user("alice", "Alice")
            .with_roles([Role::OperationalStudies])
            .with_project_grant(fixtures.project_id, ProjectGrant::Owner)
            .create()
            .await;
        app.get(&format!("/scenarios/{}", fixtures.scenario.id))
            .by_user(user_forbidden.as_ref())
            .await
            .assert_status_forbidden();
        app.get(&format!("/scenarios/{}", fixtures.scenario.id))
            .by_user(user_authorized.as_ref())
            .await
            .assert_status_ok();
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn scenario_get_not_found() {
        let app = test_app!().build();
        let ScenarioFixtureSet { scenario, .. } =
            create_scenario_fixtures_set(&mut app.db_pool().get_ok(), "scenario").await;
        let user = app
            .user("user", "User")
            .with_roles([Role::OperationalStudies])
            .create()
            .await;

        app.get(&format!("/scenarios/{}", scenario.id + 1000))
            .by_user(user.as_ref())
            .await
            .assert_status_not_found();
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn scenario_list() {
        let app = test_app!().build();
        let fixtures =
            create_scenario_fixtures_set(&mut app.db_pool().get_ok(), "test_scenario_name").await;
        let user = app
            .user("user", "User")
            .with_roles([Role::OperationalStudies])
            .with_project_grant(fixtures.project_id, ProjectGrant::Owner)
            .create()
            .await;
        let mut response: ListScenariosResponse = app
            .get("/scenarios")
            .by_user(user.as_ref())
            .add_query_param("study_id", fixtures.scenario.study_id)
            .await
            .assert_status_ok()
            .json();

        assert_eq!(
            response
                .results
                .pop()
                .expect("a fixture scenario should exist")
                .infra_name,
            fixtures.infra.name
        );
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn scenario_list_admin_allowed() {
        let app = test_app!().build();
        let fixtures =
            create_scenario_fixtures_set(&mut app.db_pool().get_ok(), "test_scenario_name").await;
        let admin = app
            .user("admin", "Admin")
            .with_roles([Role::Admin])
            .create()
            .await;
        app.get("/scenarios")
            .by_user(admin.as_ref())
            .add_query_param("study_id", fixtures.scenario.study_id)
            .await
            .assert_status_ok();
    }

    #[rstest]
    #[case::no_role(
        test_app!().build(),
        create_project(&mut app.db_pool().get_ok(), "project").await.id,
        create_study(&mut app.db_pool().get_ok(), "study", _project_id).await.id,
        app
            .user("bob", "Bob")
            .with_project_grant(_project_id, ProjectGrant::Owner)
            .create()
            .await
    )]
    #[case::no_grant(
        test_app!().build(),
        create_project(&mut app.db_pool().get_ok(), "project").await.id,
        create_study(&mut app.db_pool().get_ok(), "study", _project_id).await.id,
        app
            .user("bob", "Bob")
            .with_roles([Role::OperationalStudies])
            .create()
            .await
    )]
    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn scenario_list_forbidden(
        #[case] app: TestApp,
        #[case] _project_id: i64,
        #[case] study_id: i64,
        #[case] user_forbidden: authz::identity::User,
    ) {
        app.get("/scenarios")
            .by_user(user_forbidden.as_ref())
            .add_query_param("study_id", study_id)
            .await
            .assert_status_forbidden();
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn scenario_list_not_found() {
        let app = test_app!().build();
        let fixtures =
            create_scenario_fixtures_set(&mut app.db_pool().get_ok(), "test_scenario_name").await;
        let user = app
            .user("user", "User")
            .with_roles([Role::Admin])
            .create()
            .await;

        app.get("/scenarios")
            .by_user(user.as_ref())
            .add_query_param("study_id", fixtures.scenario.study_id + 1000)
            .await
            .assert_status_not_found();
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn post_scenario() {
        let app = test_app!().skip_authz().build();
        let pool = app.db_pool();

        let project = create_project(&mut pool.get_ok(), "project_test_name").await;
        let study = create_study(&mut pool.get_ok(), "study_test_name", project.id).await;
        let infra = create_empty_infra(&mut pool.get_ok()).await;
        let timetable = create_timetable(&mut pool.get_ok()).await;

        let url = scenario_url(None);

        let scenario_name = "new created scenario";
        let scenario_description = "new created scenario description";
        let scenario_timetable_id = timetable.id;
        let scenario_infra_id = infra.id;
        let scenario_tags = Tags::new(vec!["tag1".to_string(), "tag2".to_string()]);

        // Insert scenario
        let response: ScenarioWithDetails = app
            .post(&url)
            .json(&json!({
                "name": scenario_name,
                "description": scenario_description,
                "infra_id": scenario_infra_id,
                "timetable_ids": [scenario_timetable_id],
                "tags": scenario_tags,
                "study_id": study.id
            }))
            .await
            .assert_status(StatusCode::CREATED)
            .json();

        assert_eq!(response.scenario.name, scenario_name);
        assert_eq!(response.scenario.description, scenario_description);
        assert_eq!(response.scenario.infra_id, scenario_infra_id);
        assert_eq!(response.timetable_summaries[0].id, scenario_timetable_id);
        assert_eq!(response.scenario.tags, scenario_tags);
        assert_eq!(response.scenario.study_id, study.id);

        let created_scenario = Scenario::retrieve(pool.get_ok(), response.scenario.id)
            .await
            .expect("Failed to retrieve scenario")
            .expect("Scenario not found");

        assert_eq!(created_scenario.name, scenario_name);
        assert_eq!(created_scenario.description, scenario_description);
        assert_eq!(created_scenario.infra_id, scenario_infra_id);
        assert_eq!(
            created_scenario
                .timetable_ids(&mut pool.get_ok())
                .await
                .expect("Failed to retrieve scenario's timetables"),
            vec![scenario_timetable_id]
        );
        assert_eq!(created_scenario.tags, scenario_tags);
        assert_eq!(created_scenario.study_id, study.id);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn post_scenario_with_multiple_timetables() {
        let app = test_app!().skip_authz().build();
        let pool = app.db_pool();

        let project = create_project(&mut pool.get_ok(), "project_test_name").await;
        let study = create_study(&mut pool.get_ok(), "study_test_name", project.id).await;
        let infra = create_empty_infra(&mut pool.get_ok()).await;
        let first_timetable = create_timetable(&mut pool.get_ok()).await;
        let second_timetable = create_timetable(&mut pool.get_ok()).await;
        let expected_timetable_ids = vec![first_timetable.id, second_timetable.id];

        let response: ScenarioWithDetails = app
            .post(&scenario_url(None))
            .json(&json!({
                "name": "scenario with multiple timetables",
                "infra_id": infra.id,
                "timetable_ids": expected_timetable_ids.clone(),
                "study_id": study.id
            }))
            .await
            .assert_status(StatusCode::CREATED)
            .json();

        let mut response_timetable_ids: Vec<i64> = response
            .timetable_summaries
            .iter()
            .map(|summary| summary.id)
            .collect();
        response_timetable_ids.sort_unstable();
        assert_eq!(response_timetable_ids, expected_timetable_ids);

        let created_scenario = Scenario::retrieve(pool.get_ok(), response.scenario.id)
            .await
            .expect("Failed to retrieve scenario")
            .expect("Scenario not found");
        assert_eq!(
            created_scenario
                .timetable_ids(&mut pool.get_ok())
                .await
                .expect("Failed to retrieve scenario's timetables"),
            expected_timetable_ids
        );
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn post_scenario_without_timetables() {
        let app = test_app!().skip_authz().build();
        let pool = app.db_pool();

        let project = create_project(&mut pool.get_ok(), "project_test_name").await;
        let study = create_study(&mut pool.get_ok(), "study_test_name", project.id).await;
        let infra = create_empty_infra(&mut pool.get_ok()).await;

        let response: ScenarioWithDetails = app
            .post(&scenario_url(None))
            .json(&json!({
                "name": "scenario without timetables",
                "infra_id": infra.id,
                "study_id": study.id
            }))
            .await
            .assert_status(StatusCode::CREATED)
            .json();

        assert!(response.timetable_summaries.is_empty());
        assert_eq!(response.train_schedules_count, 0);

        let created_scenario = Scenario::retrieve(pool.get_ok(), response.scenario.id)
            .await
            .expect("Failed to retrieve scenario")
            .expect("Scenario not found");
        assert_eq!(
            created_scenario
                .timetable_ids(&mut pool.get_ok())
                .await
                .expect("Failed to retrieve scenario's timetables"),
            [] as [i64; 0]
        );
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn patch_scenario_timetables_later() {
        let app = test_app!().skip_authz().build();
        let pool = app.db_pool();

        let project = create_project(&mut pool.get_ok(), "project_test_name").await;
        let study = create_study(&mut pool.get_ok(), "study_test_name", project.id).await;
        let infra = create_empty_infra(&mut pool.get_ok()).await;
        let timetable0 = create_timetable(&mut pool.get_ok()).await;

        // Insert scenario
        let created_scenario: ScenarioWithDetails = app
            .post(&scenario_url(None))
            .json(&json!({
                "name": "scenario name",
                "infra_id": infra.id,
                "study_id": study.id,
                "timetable_ids": [timetable0.id],
            }))
            .await
            .assert_status(StatusCode::CREATED)
            .json();
        assert_eq!(created_scenario.timetable_summaries.len(), 1);

        let timetable1 = create_timetable(&mut pool.get_ok()).await;
        let timetable2 = create_timetable(&mut pool.get_ok()).await;

        let updated_scenario: ScenarioWithDetails = app
            .patch(&scenario_url(Some(created_scenario.scenario.id)))
            .json(&json!({
                "name": "scenario name",
                "infra_id": infra.id,
                "study_id": study.id,
                "timetable_ids": [timetable1.id, timetable2.id]
            }))
            .await
            .assert_status_ok()
            .json();

        assert_eq!(updated_scenario.timetable_summaries.len(), 2);
        assert_eq!(updated_scenario.timetable_summaries[0].id, timetable1.id);
        assert_eq!(updated_scenario.timetable_summaries[1].id, timetable2.id);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn patch_scenario() {
        let app = test_app!().skip_authz().build();
        let pool = app.db_pool();

        let fixtures = create_scenario_fixtures_set(&mut pool.get_ok(), "test_scenario_name").await;

        let url = scenario_url(Some(fixtures.scenario.id));

        let scenario_name = "new patched scenario";
        let scenario_description = "new patched scenario description";
        let scenario_tags = Tags::new(vec!["patched_tag1".to_string(), "patched_tag2".to_string()]);

        // Update scenario
        let response: ScenarioWithDetails = app
            .patch(&url)
            .json(&json!({
                "name": scenario_name,
                "description": scenario_description,
                "tags": scenario_tags
            }))
            .await
            .assert_status_ok()
            .json();

        assert_eq!(response.scenario.name, scenario_name);
        assert_eq!(response.scenario.description, scenario_description);
        assert_eq!(response.scenario.tags, scenario_tags);
        assert!(response.scenario.last_modification > fixtures.scenario.last_modification);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn patch_scenario_with_unavailable_infra() {
        let app = test_app!().skip_authz().build();
        let pool = app.db_pool();

        let fixtures = create_scenario_fixtures_set(&mut pool.get_ok(), "test_scenario_name").await;

        let url = scenario_url(Some(fixtures.scenario.id));

        // Update scenario
        app.patch(&url)
            .json(&json!({
                "infra_id": 999999999,
            }))
            .await
            .assert_status_not_found();
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn patch_infra_id_scenario() {
        let app = test_app!().skip_authz().build();
        let pool = app.db_pool();

        let fixtures = create_scenario_fixtures_set(&mut pool.get_ok(), "test_scenario_name").await;
        let other_infra = create_empty_infra(&mut pool.get_ok()).await;

        assert_eq!(fixtures.scenario.infra_id, fixtures.infra.id);
        assert_ne!(fixtures.scenario.infra_id, other_infra.id);

        let url = scenario_url(Some(fixtures.scenario.id));

        let scenario_name = "new patched scenario V2";
        let scenario_other_infra_id = other_infra.id;

        let response: ScenarioWithDetails = app
            .patch(&url)
            .json(&json!({
                "name": scenario_name,
                "infra_id": scenario_other_infra_id,
            }))
            .await
            .assert_status_ok()
            .json();

        assert_eq!(response.scenario.infra_id, scenario_other_infra_id);
        assert_eq!(response.scenario.name, scenario_name);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn delete_scenario() {
        let app = test_app!().skip_authz().build();
        let pool = app.db_pool();

        let fixtures = create_scenario_fixtures_set(&mut pool.get_ok(), "test_scenario_name").await;

        let url = scenario_url(Some(fixtures.scenario.id));
        app.delete(&url).await.assert_status_no_content();

        let exists = Scenario::exists(&mut pool.get_ok(), fixtures.scenario.id)
            .await
            .expect("Failed to check if scenario exists");

        assert!(!exists);
    }
}
