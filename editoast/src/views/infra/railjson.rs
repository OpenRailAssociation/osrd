use authz::InfraGrant;
use authz::v2;
use axum::Extension;
use axum::extract::Json;
use axum::extract::Path;
use axum::extract::Query;
use axum::extract::State;
use axum::http::StatusCode;
use axum::http::header;
use axum::response::IntoResponse;
use derive_more::From;
use editoast_derive::ViewError;
use enum_map::EnumMap;
use futures::future::try_join_all;
use schemas::infra::RailJson;
use serde::Deserialize;
use serde::Serialize;
use strum::IntoEnumIterator as _;
use thiserror::Error;
use utoipa::IntoParams;
use utoipa::ToSchema;

use crate::AppState;
use crate::authentication;
use crate::generated_data::InfraGeneratedData as _;
use crate::views::AuthorizerError;
use crate::views::DatabaseError;
use crate::views::OpenFgaError;
use crate::views::infra::CacheOperationError;
use crate::views::infra::InfraIdParam;
use crate::views::infra::InfraNotFound;
use authz::authorizers::SystemAuthorizer;
use infra_cache::InfraCache;
use models::Infra;
use models::prelude::*;
use schemas::primitives::ObjectType;

#[derive(Debug, Error, ViewError, From)]
pub(in crate::views) enum GetRailJsonError {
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
    #[from(forward)]
    Database(#[view_error] DatabaseError),
}

/// Serialize an infra
#[editoast_derive::route]
#[utoipa::path(
    get, path = "",
    tag = "infra",
    params(InfraIdParam),
    responses(
        (status = 200,  description = "The infra in railjson format", body = RailJson),
        GetRailJsonError,
    )
)]
pub(in crate::views) async fn get_railjson(
    Path(infra): Path<InfraIdParam>,
    State(AppState {
        db_pool, openfga, ..
    }): State<AppState>,
    Extension(authn_state): Extension<authentication::State>,
) -> Result<impl IntoResponse, GetRailJsonError> {
    let infra_id = infra.infra_id;
    let infra_meta = Infra::retrieve_or_fail(db_pool.get().await?, infra_id, || {
        GetRailJsonError::from(InfraNotFound { infra_id })
    })
    .await?;

    v2::infra_privilege_check(authz::Infra(infra_id), authz::InfraPrivilege::CanRead)
        .run::<AuthorizerError, _>(&authn_state.authorizer(&openfga))
        .await?;

    let futures: Vec<_> = ObjectType::iter()
        .map(|object_type| (object_type, db_pool.get()))
        .map(|(object_type, conn_future)| async move {
            let conn = &mut conn_future.await?;
            let railjson_data = Infra::get_railjson(conn, infra_id, &object_type).await?;
            let result: Result<_, DatabaseError> = Ok((object_type, railjson_data));
            result
        })
        .collect();

    // TODO: we could map the objects in the async loop above, so we can start processing some objects
    // even if we didn’t get everything back yet
    let res: EnumMap<_, _> = try_join_all(futures)
        .await?
        .into_iter()
        .map(|(obj_type, objects)| {
            let obj_list = objects
                .into_iter()
                .map(|obj| obj.railjson)
                .collect::<Vec<_>>()
                .join(",");
            (obj_type, format!("[{obj_list}]"))
        })
        .collect();

    // Here we avoid the deserialization of the whole RailJson object
    let railjson = format!(
        r#"{{
            "version": "{version}",
            "track_sections": {track_sections},
            "signals": {signals},
            "speed_sections": {speed_sections},
            "detectors": {detectors},
            "switches": {switches},
            "extended_switch_types": {switch_types},
            "buffer_stops": {buffer_stops},
            "routes": {routes},
            "operational_points": {operational_points},
            "level_crossings": {level_crossings},
            "electrifications": {electrifications},
            "neutral_sections": {neutral_sections}
        }}"#,
        version = infra_meta.railjson_version,
        track_sections = res[ObjectType::TrackSection],
        signals = res[ObjectType::Signal],
        speed_sections = res[ObjectType::SpeedSection],
        detectors = res[ObjectType::Detector],
        switches = res[ObjectType::Switch],
        switch_types = res[ObjectType::SwitchType],
        buffer_stops = res[ObjectType::BufferStop],
        routes = res[ObjectType::Route],
        operational_points = res[ObjectType::OperationalPoint],
        level_crossings = res[ObjectType::LevelCrossing],
        electrifications = res[ObjectType::Electrification],
        neutral_sections = res[ObjectType::NeutralSection]
    );

    Ok((
        StatusCode::OK,
        [
            (
                header::CONTENT_TYPE.as_str(),
                "application/json".to_string(),
            ),
            ("x-infra-version", infra_meta.version.to_string()),
        ],
        railjson,
    ))
}

/// Represents the query parameters for a `POST /infra/railjson` request
#[derive(Debug, Clone, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub(in crate::views) struct PostRailjsonQueryParams {
    /// The name of the infrastructure.
    name: String,
    /// Flag indicating whether to generate data.
    #[serde(default)]
    generate_data: bool,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, ToSchema)]
pub(in crate::views) struct PostRailjsonResponse {
    pub infra: i64,
}

#[derive(Debug, From, Error, ViewError)]
#[view_error(path = railjson)]
pub enum PostRailJsonError {
    #[error("Unsupported railjson version '{actual}'. Should be {expected}.")]
    #[view_error(status = BAD_REQUEST, context)]
    UnsupportedVersion { actual: String, expected: String },
    #[error(transparent)]
    InfraNotFound(
        #[from]
        #[view_error]
        InfraNotFound,
    ),
    #[error(transparent)]
    #[from(infra_cache::CacheOperationError)]
    CacheOperation(#[view_error] CacheOperationError),
    #[error(transparent)]
    #[from(fga::client::Error, authz::authorizers::Error)]
    OpenFga(#[view_error] OpenFgaError),
    #[error(transparent)]
    #[from(forward)]
    Database(#[view_error] DatabaseError),
}

impl From<models::railjson::RailJsonError> for PostRailJsonError {
    fn from(err: models::railjson::RailJsonError) -> Self {
        use models::railjson::RailJsonError as ModelsRailJsonError;
        match err {
            ModelsRailJsonError::UnsupportedVersion { actual, expected } => {
                PostRailJsonError::UnsupportedVersion { actual, expected }
            }
            ModelsRailJsonError::Database(e) => PostRailJsonError::from(e),
        }
    }
}

/// Import an infra from railjson
#[editoast_derive::route(authz::Role::OperationalStudies)]
#[utoipa::path(
    post, path = "",
    tag = "infra",
    params(PostRailjsonQueryParams),
    request_body = RailJson,
    responses(
        (status = 201,  description = "The imported infra id", body = inline(PostRailjsonResponse)),
        PostRailJsonError,
    )
)]
pub(in crate::views) async fn post_railjson(
    State(AppState {
        db_pool,
        infra_caches,
        valkey_client,
        openfga,
        config,
        ..
    }): State<AppState>,
    Extension(authn_state): Extension<authentication::State>,
    Query(params): Query<PostRailjsonQueryParams>,
    Json(railjson): Json<RailJson>,
) -> Result<impl IntoResponse, PostRailJsonError> {
    let mut conn = db_pool.get().await?;
    let mut infra = Infra::changeset()
        .name(params.name.clone())
        .last_railjson_version()
        .persist(railjson, &mut conn)
        .await
        .map_err(PostRailJsonError::from)?;

    if let authentication::State::Authenticated { user, .. } = &authn_state {
        let Ok(()) = v2::infra_set_grant(
            authz::Subject::user(*user),
            authz::Infra(infra.id),
            InfraGrant::Owner,
        )
        .authorize(&SystemAuthorizer::new_infallible(&openfga))
        .await?
        .access()
        .await?;
    }

    infra
        .bump_version(&mut conn)
        .await
        .map_err(|_| PostRailJsonError::from(InfraNotFound { infra_id: infra.id }))?;
    if params.generate_data {
        let infra_cache = InfraCache::get_or_load(
            &mut conn,
            &infra_caches,
            &infra,
            &valkey_client,
            config.app_version.as_deref(),
        )
        .await?;
        infra.refresh(db_pool, true, &infra_cache).await?;
    }

    Ok((
        StatusCode::CREATED,
        Json(PostRailjsonResponse { infra: infra.id }),
    ))
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::iter::repeat_with;

    use pretty_assertions::assert_eq;
    use schemas::infra::BufferStop;
    use schemas::infra::Detector;
    use schemas::infra::Electrification;
    use schemas::infra::LevelCrossing;
    use schemas::infra::NeutralSection;
    use schemas::infra::OperationalPoint;
    use schemas::infra::Route;
    use schemas::infra::Signal;
    use schemas::infra::SpeedSection;
    use schemas::infra::Switch;
    use schemas::infra::TrackSection;

    use super::*;
    use crate::fixtures::create_empty_infra;
    use crate::views::test_app;
    use crate::views::test_app::TestRequestExt as _;
    use infra_cache::operation::create::apply_create_operation;
    use schemas::infra::RAILJSON_VERSION;
    use schemas::infra::SwitchType;

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    // PostgreSQL deadlock can happen in this test, see section `Deadlock` of [DbConnectionPool::get] for more information
    async fn get_railjson() {
        let app = test_app!().build();
        let db_pool = app.db_pool();
        let empty_infra = create_empty_infra(&mut db_pool.get_ok()).await;
        let user = app
            .user("user", "User")
            .with_infra_grant(empty_infra.id, InfraGrant::Reader)
            .create()
            .await;

        apply_create_operation(
            &SwitchType::default().into(),
            empty_infra.id,
            &mut db_pool.get_ok(),
        )
        .await
        .expect("Failed to create SwitchType object");

        let railjson: RailJson = app
            .get(&format!("/infra/{}/railjson", empty_infra.id))
            .by_user(user.as_ref())
            .await
            .assert_status_ok()
            .json();

        assert_eq!(railjson.version, RAILJSON_VERSION);
        assert_eq!(railjson.extended_switch_types.len(), 1);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn get_railjson_requires_can_read() {
        let app = test_app!().build();
        let db_pool = app.db_pool();
        let infra_id = create_empty_infra(&mut db_pool.get_ok()).await.id;
        let user_reader = app
            .user("alice", "Alice")
            .with_infra_grant(infra_id, InfraGrant::Reader)
            .create()
            .await;
        let user_restricted_reader = app
            .user("bob", "Bob")
            .with_infra_grant(infra_id, InfraGrant::RestrictedReader)
            .create()
            .await;

        app.get(&format!("/infra/{}/railjson", infra_id))
            .by_user(user_restricted_reader.as_ref())
            .await
            .assert_status_forbidden();
        app.get(&format!("/infra/{}/railjson", infra_id))
            .by_user(user_reader.as_ref())
            .await
            .assert_status_ok();
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    // PostgreSQL deadlock can happen in this test, see section `Deadlock` of [DbConnectionPool::get] for more information
    async fn post_railjson() {
        let app = test_app!().build();
        let db_pool = app.db_pool();
        let user = app
            .user("thomas", "Thomas")
            .with_roles([authz::Role::OperationalStudies])
            .create()
            .await;

        let railjson = RailJson {
            buffer_stops: repeat_with(Default::default).take(10).collect(),
            routes: repeat_with(Default::default).take(10).collect(),
            extended_switch_types: repeat_with(Default::default).take(10).collect(),
            switches: repeat_with(Default::default).take(10).collect(),
            track_sections: repeat_with(Default::default).take(10).collect(),
            speed_sections: repeat_with(Default::default).take(10).collect(),
            electrifications: repeat_with(Default::default).take(10).collect(),
            signals: repeat_with(Default::default).take(10).collect(),
            detectors: repeat_with(Default::default).take(10).collect(),
            operational_points: repeat_with(Default::default).take(10).collect(),
            ..Default::default()
        };

        let res: PostRailjsonResponse = app
            .post("/infra/railjson?name=post_railjson_test")
            .by_user(user.as_ref())
            .json(&railjson)
            .await
            .assert_status(StatusCode::CREATED)
            .json();

        app.assert_infra_grant(res.infra, user.id, Some(InfraGrant::Owner));
        assert!(
            Infra::delete_static(&mut db_pool.get_ok(), res.infra)
                .await
                .unwrap()
        );
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn post_railjson_requires_operational_studies() {
        let app = test_app!().build();
        let user = app.user("user", "User").create().await;

        app.post("/infra/railjson?name=post_railjson_forbidden_test")
            .by_user(user.as_ref())
            .json(&RailJson::default())
            .await
            .assert_status_forbidden();
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn extra_fields_are_stored() {
        let app = test_app!().build();
        let user = app
            .user("thomas", "Thomas")
            .with_roles([authz::Role::OperationalStudies])
            .create()
            .await;
        let infra = RailJson {
            operational_points: vec![OperationalPoint {
                extras: HashMap::from([("extra_field".into(), serde_json::to_value(2).unwrap())]),
                ..Default::default()
            }],
            routes: vec![Route {
                extras: HashMap::from([("extra_field".into(), serde_json::to_value(2).unwrap())]),
                ..Default::default()
            }],
            extended_switch_types: vec![SwitchType {
                extras: HashMap::from([("extra_field".into(), serde_json::to_value(2).unwrap())]),
                ..Default::default()
            }],
            switches: vec![Switch {
                extras: HashMap::from([("extra_field".into(), serde_json::to_value(2).unwrap())]),
                ..Default::default()
            }],
            track_sections: vec![TrackSection {
                extras: HashMap::from([("extra_field".into(), serde_json::to_value(2).unwrap())]),
                ..Default::default()
            }],
            speed_sections: vec![SpeedSection {
                extras: HashMap::from([("extra_field".into(), serde_json::to_value(2).unwrap())]),
                ..Default::default()
            }],
            neutral_sections: vec![NeutralSection {
                extras: HashMap::from([("extra_field".into(), serde_json::to_value(2).unwrap())]),
                ..Default::default()
            }],
            electrifications: vec![Electrification {
                extras: HashMap::from([("extra_field".into(), serde_json::to_value(2).unwrap())]),
                ..Default::default()
            }],
            signals: vec![Signal {
                extras: HashMap::from([("extra_field".into(), serde_json::to_value(2).unwrap())]),
                ..Default::default()
            }],
            buffer_stops: vec![BufferStop {
                extras: HashMap::from([("extra_field".into(), serde_json::to_value(2).unwrap())]),
                ..Default::default()
            }],
            detectors: vec![Detector {
                extras: HashMap::from([("extra_field".into(), serde_json::to_value(2).unwrap())]),
                ..Default::default()
            }],
            level_crossings: vec![LevelCrossing {
                extras: HashMap::from([("extra_field".into(), serde_json::to_value(2).unwrap())]),
                ..Default::default()
            }],
            ..Default::default()
        };
        let res: PostRailjsonResponse = app
            .post("/infra/railjson?name=post_railjson_test")
            .by_user(user.as_ref())
            .json(&infra)
            .await
            .assert_status(StatusCode::CREATED)
            .json();
        let railjson: RailJson = app
            .get(&format!("/infra/{}/railjson", res.infra))
            .by_user(user.as_ref())
            .await
            .assert_status_ok()
            .json();
        assert_eq!(railjson, infra);
    }
}
