use authz::v2;
use axum::Extension;
use axum::extract::Json;
use axum::extract::State;
use core_client::AsCoreRequest as _;
use core_client::CoreClient;
use core_client::Error as CoreClientError;
use core_client::Headers;
use core_client::mq_client::MqClientError;
use core_client::worker_load::WorkerLoadRequest;
use core_client::worker_load::WorkerLoadResponse;
use derive_more::From;
use editoast_derive::ViewError;
use models::prelude::*;
use serde::Deserialize;
use serde::Serialize;
use thiserror::Error;
use utoipa::ToSchema;

use crate::AppState;
use crate::authentication;
use crate::views::AuthorizerError;
use crate::views::CoreError;
use crate::views::DatabaseError;
use crate::views::infra::InfraNotFound;
use crate::views::timetable::TimetableNotFound;
use models::Infra;
use models::timetable::Timetable;

#[derive(Serialize, Deserialize, ToSchema)]
pub(in crate::views) struct WorkerLoadForm {
    /// The infra id of the worker to load
    infra_id: i64,
    /// The timetable id to load, if any
    timetable_id: Option<i64>,
}

#[derive(Debug, Clone, Copy, Default, Deserialize, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum WorkerStatus {
    #[default]
    NotReady,
    Loading,
    Ready,
    Error,
}

#[derive(Debug, Error, ViewError, From)]
pub enum WorkerLoadError {
    /// Couldn't find the infra with the given id
    #[error(transparent)]
    InfraNotFound(
        #[from]
        #[view_error]
        InfraNotFound,
    ),
    /// Couldn't find the timetable with the given id
    #[error(transparent)]
    TimetableNotFound(
        #[from]
        #[view_error]
        TimetableNotFound,
    ),
    #[error(transparent)]
    #[from(database::DatabaseError, database::DatabasePoolError, models::Error)]
    Database(#[view_error] DatabaseError),
    #[error(transparent)]
    #[from(core_client::Error)]
    FetchStatusError(#[view_error] CoreError),
    #[error(transparent)]
    Authorizer(
        #[from]
        #[view_error]
        AuthorizerError,
    ),
}

/// Ensure a worker for the given infra (and stdcm timetable) is ready
#[editoast_derive::route]
#[utoipa::path(
    post,
    path = "",
    tag = "worker",
    request_body = inline(WorkerLoadForm),
    responses(
        (status = 200, description = "The worker status", body = WorkerStatus),
        WorkerLoadError
    )
)]
pub(in crate::views) async fn worker_load(
    State(AppState {
        db_pool, openfga, ..
    }): State<AppState>,
    Extension(authn_state): Extension<authentication::State>,
    Extension(core_client): Extension<CoreClient>,
    Json(WorkerLoadForm {
        infra_id,
        timetable_id,
    }): Json<WorkerLoadForm>,
) -> Result<Json<WorkerStatus>, WorkerLoadError> {
    let infra = Infra::retrieve_or_fail(db_pool.get().await?, infra_id, || {
        WorkerLoadError::from(InfraNotFound { infra_id })
    })
    .await?;

    v2::infra_privilege_check(
        authz::Infra(infra_id),
        authz::InfraPrivilege::CanRestrictedRead,
    )
    .run::<AuthorizerError, _>(&authn_state.authorizer(&openfga))
    .await?;

    // Check timetable exists
    if let Some(timetable_id) = timetable_id {
        Timetable::exists_or_fail(&mut db_pool.get().await?, timetable_id, || {
            WorkerLoadError::from(TimetableNotFound { timetable_id })
        })
        .await?;
    }

    let infra_request = WorkerLoadRequest {
        infra: infra.id,
        expected_version: infra.version,
        timetable: timetable_id,
    };

    let status = infra_request.fetch(&core_client, Headers::default()).await;

    let status = match status {
        Ok(WorkerLoadResponse { loaded: true }) => WorkerStatus::Ready,
        Ok(WorkerLoadResponse { loaded: false }) => WorkerStatus::NotReady,
        Err(CoreClientError::MqClient(MqClientError::ResponseTimeout)) => {
            // Treat timeout as NotReady
            WorkerStatus::NotReady
        }
        Err(e) => return Err(e.into()),
    };

    Ok(Json(status))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures::create_empty_infra;

    use axum::http::StatusCode;
    use core_client::SharedCoreClient;
    use core_client::mocking::MockingClient;
    use database::DbConnectionPool;
    use rstest::rstest;
    use serde_json::json;

    #[rstest]
    #[case(true, WorkerStatus::Ready)]
    #[case(false, WorkerStatus::NotReady)]
    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn worker_load_test(#[case] loaded: bool, #[case] expected: WorkerStatus) {
        use crate::views::test_app;

        let db_pool = DbConnectionPool::for_tests();
        let empty_infra = create_empty_infra(&mut db_pool.get_ok()).await;

        let mut core = MockingClient::default();
        core.stub("/worker_load")
            .response(StatusCode::OK)
            .json(json!({ "loaded": loaded }))
            .finish();

        let app = test_app!()
            .skip_authz()
            .db_pool(db_pool)
            .core_client(SharedCoreClient::Mocked(core))
            .build();
        let response: WorkerStatus = app
            .post("/worker_load")
            .json(&WorkerLoadForm {
                infra_id: empty_infra.id,
                timetable_id: None,
            })
            .await
            .assert_status_ok()
            .json();
        assert_eq!(response, expected);
    }
}
