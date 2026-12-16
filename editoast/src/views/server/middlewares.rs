use std::collections::HashSet;
use std::convert::Infallible;
use std::str::FromStr as _;

use authz::Role;
use authz::v2::special_authorizers;
use axum::Extension;
use axum::extract::Request;
use axum::extract::State;
use axum::middleware::Next;
use axum::response::Response;
use core_client::CoreClient;
use editoast_derive::ViewError;
use models::authn::user::AddIdentitiesError;

use crate::AppState;
use crate::authentication::AuthenticationParameters;
use crate::views::DatabaseError;
use crate::views::OpenFgaError;
use crate::views::server::FeatureFlag;

#[derive(Debug, thiserror::Error, ViewError, derive_more::From)]
pub(in crate::views) enum MiddlewareError {
    #[error("user must be authenticated")]
    #[view_error(status = UNAUTHORIZED)]
    Unauthenticated,
    #[error("forbidden")]
    #[view_error(status = FORBIDDEN)]
    Forbidden,
    #[error("user must be an admin to impersonate")]
    #[view_error(status = FORBIDDEN)]
    ForbiddenImpersonation,
    #[error("impersonated user '{identity}' not found")]
    #[view_error(status = NOT_FOUND, context)]
    ImpersonatedUserNotFound { identity: String },
    #[error(transparent)]
    #[from(forward)]
    Database(#[view_error] DatabaseError),
    #[error(transparent)]
    #[from(fga::client::Error)]
    OpenFga(#[view_error] OpenFgaError),
}

#[tracing::instrument(skip_all, fields(authn), err)]
pub(in crate::views) async fn authentication_extraction_middleware(
    State(AppState { .. }): State<AppState>,
    mut req: Request,
    next: Next,
) -> Result<Response, MiddlewareError> {
    const IDENTITY: &str = "x-remote-user-identity";
    const NAME: &str = "x-remote-user-name";
    const SKIP_AUTHZ: &str = "x-osrd-skip-authz";
    const IMPERSONATE: &str = "x-impersonate";

    let headers = req.headers();
    let identity = headers.get(IDENTITY).map(|hv| {
        str::from_utf8(hv.as_bytes())
            .expect("unexpected non-utf8 characters in x-remote-user-identity")
            .to_owned()
    });
    let name = headers.get(NAME).map(|hv| {
        str::from_utf8(hv.as_bytes())
            .expect("unexpected non-utf8 characters in x-remote-user-name")
            .to_owned()
    });
    let impersonate = headers.get(IMPERSONATE).map(|hv| {
        str::from_utf8(hv.as_bytes())
            .expect("unexpected non-utf8 characters in x-impersonate")
            .to_owned()
    });
    let skip_authz = headers.contains_key(SKIP_AUTHZ);

    let authn = crate::authentication::Mode::try_new(AuthenticationParameters {
        identity,
        name,
        impersonate,
        skip: skip_authz,
    })
    .map_err(
        |AuthenticationParameters {
             identity,
             name,
             impersonate,
             skip,
         }| {
            tracing::error!(
                identity,
                name,
                impersonate,
                skip,
                "invalid authentication parameters"
            );
            MiddlewareError::Unauthenticated
        },
    )?;

    tracing::info!(?authn, "authentication complete");
    tracing::Span::current().record("authn", tracing::field::debug(&authn));
    req.extensions_mut().insert(authn);
    Ok(next.run(req).await)
}

/// Takes an authenticated request and performs a few verifications
///
/// - the origin user exists in the database, if not we create it
/// - the impersonator must be an admin
/// - the impersonated user must already exist in the database, we do not create it if it does not
/// - push the roles of the origin user in the request extensions
#[tracing::instrument(skip_all, fields(user.id, user.name, user.roles, authz.state), err)]
pub(in crate::views) async fn authentication_validation_middleware(
    Extension(authn): Extension<crate::authentication::Mode>,
    State(AppState {
        db_pool, openfga, ..
    }): State<AppState>,
    mut req: Request,
    next: Next,
) -> Result<Response, MiddlewareError> {
    fn warn_on_name_mismatch(user: &models::User, identity: &str, header_name: &str) {
        if user.name != header_name {
            tracing::warn!(
                identity,
                header = header_name,
                stored = &user.name,
                "provided name for identity differ from stored",
            );
        }
    }

    fn zip_roles(user: models::User) -> (Option<models::User>, ::authz::v2::Protected<Vec<Role>>) {
        let subject = ::authz::Subject::user(user.id);
        (Some(user), ::authz::v2::subject_roles(subject))
    }

    async fn register_origin_user(
        conn: database::DbConnection,
        (identity, name): (&str, &str),
    ) -> Result<(Option<models::User>, ::authz::v2::Protected<Vec<Role>>), MiddlewareError> {
        tracing::info!(identity, name, "registering new user");
        let user = match models::User::register(conn, vec![identity.to_owned()], name.to_owned())
            .await
        {
            Ok(user) => user,
            Err(AddIdentitiesError::DuplicateIdentity(_)) => {
                unreachable!(
                    "the current function is only called when the user doesn't exists, and the `.register()`\n\
                    operation above only creates the user with one unique identity"
                );
            }
            Err(AddIdentitiesError::Error(err)) => return Err(err.into()),
        };
        Ok((Some(user), ::authz::v2::Protected::default())) // new users cannot have roles
    }

    async fn check_impersonation_privilege(
        openfga: &fga::Client,
        user: &models::User,
    ) -> Result<(), MiddlewareError> {
        let Ok(roles) = ::authz::v2::subject_roles(::authz::Subject::user(user.id))
            .access_authorized::<Infallible>(openfga)
            .access()
            .await?;
        if roles.contains(&Role::Admin) {
            Ok(())
        } else {
            Err(MiddlewareError::ForbiddenImpersonation)
        }
    }

    let (user, roles_prot) = match &authn {
        crate::authentication::Mode::Authenticated { identity, name } => {
            let conn = db_pool.get().await?;
            conn.transaction(async |conn| {
                let user = models::User::retrieve_by_identity(identity, conn.clone()).await?;
                Ok::<_, MiddlewareError>(if let Some(user) = user {
                    warn_on_name_mismatch(&user, identity, name);
                    zip_roles(user)
                } else {
                    register_origin_user(conn.clone(), (identity, name)).await?
                })
            })
            .await?
        }
        crate::authentication::Mode::Impersonating {
            impersonator_identity,
            impersonator_name,
            impersonated_identity,
        } => {
            let conn = db_pool.get().await?;
            conn.transaction(async |conn| {
                let (impersonator, impersonated) = tokio::try_join!(
                    // The batching API is annoying, that's the best I can do concisely for now. We should
                    // work on the DB user management that got worse since we added multiple identities support.
                    models::User::retrieve_by_identity(impersonator_identity, conn.clone()),
                    models::User::retrieve_by_identity(impersonated_identity, conn.clone())
                )?;
                if let Some(impersonator) = impersonator {
                    warn_on_name_mismatch(&impersonator, impersonator_identity, impersonator_name);
                    check_impersonation_privilege(&openfga, &impersonator).await?;
                } else {
                    // a new user cannot have Admin role
                    return Err(MiddlewareError::ForbiddenImpersonation);
                }
                if let Some(impersonated) = impersonated {
                    Ok(zip_roles(impersonated))
                } else {
                    Err(MiddlewareError::ImpersonatedUserNotFound {
                        identity: impersonated_identity.to_owned(),
                    })
                }
            })
            .await?
        }
        crate::authentication::Mode::Skip => (None, ::authz::v2::Protected::default()),
        crate::authentication::Mode::Unauthenticated => {
            return Err(MiddlewareError::Unauthenticated);
        }
    };

    // A failed OpenFGA request does not invalidate the creation of a new user
    let openfga = &openfga; // to remove once OpenFGA is in the AppState directly
    let roles = special_authorizers::Authorize(openfga)
        .access_value(roles_prot)
        .await?;

    let span = tracing::Span::current();
    if let Some(user) = &user {
        span.record("user.id", user.id);
        span.record("user.name", tracing::field::display(&user.name));
    }
    span.record("user.roles", tracing::field::debug(&roles));
    span.record("user.is_admin", roles.contains(&Role::Admin));

    let authz_user = user
        .as_ref()
        .map(|models::User { id, .. }| ::authz::User(*id));
    let state = crate::authentication::State::try_new(authn, authz_user, roles.clone())
        .map_err(|_| MiddlewareError::Unauthenticated)?;
    span.record("authz.state", tracing::field::debug(&state));
    req.extensions_mut().insert(state);
    req.extensions_mut().insert(user);
    req.extensions_mut().remove::<crate::authentication::Mode>();
    Ok(next.run(req).await)
}

#[tracing::instrument(level = "debug", skip_all, fields(feature_flags))]
pub(in crate::views) async fn feature_flags_extraction_middleware(
    mut req: Request,
    next: Next,
) -> Response {
    const FLAGS: &str = "x-feature-flags";
    let header = req.headers().get(FLAGS).and_then(|h| h.to_str().ok());
    let feature_flags = header.map_or(HashSet::new(), |h| {
        h.split(',')
            .map(|s| s.trim())
            .filter_map(|value| FeatureFlag::from_str(value).ok())
            .collect::<HashSet<_>>()
    });
    tracing::Span::current().record("feature_flags", tracing::field::debug(&feature_flags));
    req.extensions_mut().insert(feature_flags);
    next.run(req).await
}

pub(in crate::views) async fn core_client_building_middleware(
    Extension(feature_flags): Extension<HashSet<FeatureFlag>>,
    State(AppState { core_client, .. }): State<AppState>,
    mut req: Request,
    next: Next,
) -> Response {
    let feature_flags = feature_flags.iter().map(|flag| flag.to_string()).collect();
    let core_client = CoreClient {
        shared: core_client,
        feature_flags,
    };
    req.extensions_mut().insert(core_client);
    next.run(req).await
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use axum::Extension;
    use axum::Router;
    use axum::handler::Handler;
    use axum::http::StatusCode;
    use axum::middleware;
    use axum::routing::get;
    use itertools::Itertools as _;
    use proptest::prelude::*;
    use proptest::strategy::Union;
    use strum::EnumCount as _;
    use strum::IntoEnumIterator as _;
    use tokio::runtime::Builder;

    use super::feature_flags_extraction_middleware;
    use crate::views::FeatureFlag;
    use crate::views::test_app::TestApp;
    use crate::views::test_app::test_app;

    fn single_endpoint_app<H, T>(handler: H) -> TestApp
    where
        H: Handler<T, crate::views::AppState>,
        T: 'static,
    {
        let router = Router::new()
            .route("/test", get(handler))
            .layer(middleware::from_fn(feature_flags_extraction_middleware));

        test_app!(router).without_default_middlewares().build()
    }

    fn feature_flags_set_strategy() -> impl Strategy<Value = HashSet<FeatureFlag>> {
        if FeatureFlag::COUNT == 0 {
            Just(HashSet::<FeatureFlag>::default()).boxed()
        } else {
            proptest::collection::hash_set(Union::new(FeatureFlag::iter().map(Just)), 0..10).boxed()
        }
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(10))]

        #[test]
        fn valid_feature_flags(hashset in feature_flags_set_strategy()) {
            // proptest! macro doesn't work with tokio::test, we need to create our own Runtime
            // See: https://github.com/proptest-rs/proptest/issues/179
            Builder::new_multi_thread().enable_all().worker_threads(1).build().unwrap().block_on(async {
                let feature_flags = hashset.iter().join(", ");
                let app = single_endpoint_app(
                    |Extension(flags): Extension<HashSet<FeatureFlag>>| async move {
                        assert_eq!(
                            flags,
                            hashset,
                        );
                        StatusCode::OK
                    },
                );

                app.get("/test")
                    .add_header("x-feature-flags", feature_flags)
                    .await
                    .assert_status_ok();
            })
        }

        #[test]
        fn unknown_feature_flags_are_ignored(hashset in feature_flags_set_strategy()) {
            Builder::new_multi_thread().enable_all().worker_threads(1).build().unwrap().block_on(async {
                let feature_flags = hashset.iter().join(",") + ", antimeme";
                let app = single_endpoint_app(
                    |Extension(flags): Extension<HashSet<FeatureFlag>>| async move {
                        assert_eq!(
                            flags,
                            hashset,
                        );
                        StatusCode::OK
                    },
                );

                app.get("/test")
                    .add_header("x-feature-flags", feature_flags)
                    .await
                    .assert_status_ok();
            })
        }
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn no_feature_flags_still_succeeds() {
        // The middleware should create the feature flag extension and the endpoint handlers should
        // be able to retrieve it even when no valid feature flag was present in the request
        let app = single_endpoint_app(
            |Extension(flags): Extension<HashSet<FeatureFlag>>| async move {
                assert!(flags.is_empty());
            },
        );

        // No feature flags header:
        app.get("/test").await.assert_status_ok();

        // All the feature flags in the header are invalid:
        app.get("/test")
            .add_header("x-feature-flags", "none,of,these,exist")
            .await
            .assert_status_ok();
    }
}
