use std::collections::BTreeMap;
use std::collections::HashMap;
use std::collections::HashSet;
use std::sync::Arc;

#[expect(deprecated, reason = "ViewError migration is ongoing")]
use crate::error::Result;
use crate::views::DatabaseError;
use crate::views::OpenFgaError;
use crate::views::authz::resources::IncompatibleGrant;
use crate::views::authz::resources::Resource;
use crate::views::authz::resources::StandardGrant;
use crate::views::authz::resources::StandardPrivilege;
use ::authz;
use ::authz::GrantType;
use ::authz::InfraGrant;
use ::authz::InfraPrivilege;
use ::authz::Role;
use authz::ProjectGrant;
use authz::ProjectPrivilege;
use authz::RollingStockGrant;
use authz::RollingStockPrivilege;
use authz::authorizers::SystemAuthorizer;
use authz::v2;
use authz::v2::Actor;
use authz::v2::Authorizer as _;
use authz::v2::Check;
use axum::Extension;
use axum::extract::Path;
use axum::extract::Query;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::IntoResponse;
use axum::response::Json;
use database::DbConnection;
use database::DbConnectionPool;
use editoast_derive::EditoastError;
use editoast_derive::ViewError;
use futures::TryStreamExt as _;
use itertools::Itertools as _;
use models::Group;
use models::Infra;
use models::Project;
use models::RollingStock;
use models::User;
use models::authn::user::UserWithIdentities;
use models::prelude::*;
use serde::Deserialize;
use serde::Serialize;
use strum::Display;
#[cfg(test)]
use strum::EnumIter;
use strum::IntoEnumIterator as _;
use utoipa::IntoParams;
use utoipa::ToSchema;

use super::AppState;
use super::AuthorizationError;

mod resources;

#[derive(Serialize, Deserialize, ToSchema)]
#[cfg_attr(test, derive(Debug))]
enum SubjectType {
    User,
    Group,
}

#[derive(Debug, Display, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
#[strum(serialize_all = "snake_case")]
#[cfg_attr(test, derive(EnumIter))]
pub(in crate::views) enum ResourceType {
    Infra,
    RollingStock,
    Project,
}

#[derive(Debug, thiserror::Error, EditoastError)]
#[editoast_error(base_id = "authz")]
enum AuthzError {
    #[error("Unknown resource {resource_id}")]
    #[editoast_error(status = 404)]
    UnknownResource { resource_id: i64 },
    #[error("Unknown subject {subject_id}")]
    #[editoast_error(status = 404)]
    UnknownSubject { subject_id: i64 },
    #[error("Unknown user id '{id}'")]
    #[editoast_error(status = 404)]
    UnknownUser { id: i64 },
    #[error("Unknown user identities '{}'", identities.iter().format(", "))]
    #[editoast_error(status = 404)]
    UnknownIdentities { identities: HashSet<String> },
    #[error("Incompatible grant {grant} for resource {resource_type}")]
    #[editoast_error(status = 422)]
    IncompatibleGrant {
        grant: StandardGrant,
        resource_type: ResourceType,
    },
    #[error(transparent)]
    #[editoast_error(status = 500)]
    Database(#[from] models::Error),
}

#[derive(Serialize, ToSchema)]
#[cfg_attr(test, derive(Debug, Deserialize, PartialEq))]
pub(in crate::views) struct WhoamiResponse {
    id: i64,
    name: String,
    #[schema(value_type = Vec<Role>)]
    roles: HashSet<Role>,
}

#[editoast_derive::route]
#[utoipa::path(
    get,
    path = "",
    tag = "authz",
    responses((
        status = 200,
        description = "Get the info of the current user",
        body = inline(WhoamiResponse),
    ))
)]
#[expect(deprecated, reason = "ViewError migration is ongoing")]
pub(in crate::views) async fn whoami(
    Extension(authn_state): Extension<crate::authentication::State>,
    Extension(user): Extension<Option<models::User>>,
) -> Result<Json<WhoamiResponse>> {
    match authn_state {
        crate::authentication::State::Skip => Err(AuthorizationError::Unauthenticated)?,
        crate::authentication::State::Authenticated { roles, .. } => {
            let user = user.expect("the user was authenticated and should therefore exist");
            let roles = HashSet::from_iter(roles);
            Ok(Json(WhoamiResponse {
                id: user.id,
                name: user.name,
                roles,
            }))
        }
    }
}

#[editoast_derive::route]
#[utoipa::path(
    get,
    path = "",
    tag = "authz",
    responses((
        status = 200,
        description = "Get the groups of the current user",
        body = inline(Vec<Group>),
    ))
)]
#[expect(deprecated, reason = "ViewError migration is ongoing")]
pub(in crate::views) async fn user_groups(
    Extension(authn_state): Extension<crate::authentication::State>,
    State(AppState {
        openfga, db_pool, ..
    }): State<AppState>,
) -> Result<Json<Vec<Group>>> {
    let user = authn_state
        .user()
        .ok_or(AuthorizationError::Unauthenticated)?;
    let groups =
        retrieve_user_groups(user, &authn_state, &openfga, &mut db_pool.get().await?).await?;
    Ok(Json(groups))
}

/// Returns the groups the user belongs to
#[expect(deprecated, reason = "ViewError migration is ongoing")]
pub(in crate::views) async fn retrieve_user_groups(
    user: authz::User,
    authn_state: &crate::authentication::State,
    openfga: &fga::Client,
    conn: &mut DbConnection,
) -> Result<Vec<Group>> {
    let group_ids = v2::user_groups(user)
        .run::<AuthorizationError, _>(&authn_state.authorizer(openfga))
        .await?
        .into_iter()
        .map(|authz::Group(id)| id);
    let (groups, missing_ids) = Group::retrieve_batch(conn, group_ids).await?;

    if !missing_ids.is_empty() {
        tracing::warn!(
            missing_count = missing_ids.len(),
            missing_groups_id = ?missing_ids,
            "Groups not found in database"
        );
    }

    Ok(groups)
}

#[derive(Deserialize, Clone, ToSchema)]
pub(in crate::views) struct UsersInfoRequest {
    #[serde(default)]
    ids: Vec<i64>,
    #[serde(default)]
    identities: Vec<String>,
}

#[derive(Serialize, Deserialize, ToSchema)]
#[cfg_attr(test, derive(Debug, PartialEq, Eq))]
pub(in crate::views) struct UserInfo {
    id: i64,
    name: String,
    identities: Vec<String>,
    roles: HashSet<Role>,
    #[schema(inline)]
    groups: HashSet<Group>,
}

#[derive(Serialize, ToSchema)]
#[cfg_attr(test, derive(Debug, Deserialize, PartialEq, Eq))]
pub(in crate::views) struct FullUserInfo {
    id: i64,
    name: String,
    identities: Vec<String>,
    direct_roles: HashSet<authz::Role>,
    effective_roles: HashSet<authz::Role>,
    #[schema(inline)]
    groups: HashSet<Group>,
}

#[derive(Serialize, Deserialize, ToSchema)]
#[cfg_attr(test, derive(Debug, PartialEq, Eq))]
pub(in crate::views) struct GroupInfo {
    id: i64,
    name: String,
    roles: HashSet<Role>,
}

#[editoast_derive::route(Role::Admin)]
#[utoipa::path(
    post,
    path = "",
    tag = "authz",
    request_body(
        content = inline(UsersInfoRequest),
        description = "A list of user IDs and identities to get information on",
    ),
    responses((
        status = 200,
        description = "Get information on a list of users",
        body = inline(Vec<UserInfo>),
    ))
)]
#[expect(deprecated, reason = "ViewError migration is ongoing")]
pub(in crate::views) async fn users_info(
    State(AppState {
        openfga, db_pool, ..
    }): State<AppState>,
    Json(UsersInfoRequest { ids, identities }): Json<UsersInfoRequest>,
) -> Result<Json<Vec<UserInfo>>> {
    let conn = db_pool.get().await?;
    let users = {
        let (mut u1, u2) = tokio::try_join!(
            UserWithIdentities::stream_by_id(conn.clone(), &ids)
                .await?
                .try_collect::<Vec<_>>(),
            UserWithIdentities::stream_by_identity(conn.clone(), &identities)
                .await?
                .try_collect::<Vec<_>>(),
        )?;
        u1.extend(u2);
        u1
    };

    {
        let found_ids = users
            .iter()
            .map(|user| user.user.id)
            .collect::<HashSet<_>>();
        if let Some(id) = ids.into_iter().find(|id| !found_ids.contains(id)) {
            return Err(AuthzError::UnknownUser { id }.into());
        }
    }

    // Check for missing requested identities
    {
        let identities = HashSet::from_iter(identities.iter());
        let found_identities = users
            .iter()
            .flat_map(|u| u.identities.iter())
            .collect::<HashSet<_>>();
        let missing_identities = identities
            .difference(&found_identities)
            .map(std::ops::Deref::deref)
            .cloned() // &&String
            .collect::<HashSet<_>>();
        if !missing_identities.is_empty() {
            return Err(AuthzError::UnknownIdentities {
                identities: missing_identities,
            }
            .into());
        }
    }

    // Fetch groups for each user
    let groups_prots = v2::Protected::from_iter(users.into_iter().map(|user| {
        let user_groups = v2::user_groups(authz::User(user.user.id));
        v2::Protected::value(user).zip(user_groups)
    }));
    let system = SystemAuthorizer::new_infallible(&openfga);
    let Ok(user_groups) = system.authorize(groups_prots).await?.access().await?;

    // Find groups that really exist (OpenFGA can be out of sync sometimes)
    let group_by_id = {
        let group_ids = user_groups
            .iter()
            .flat_map(|(_, groups)| groups.iter().map(|g| **g))
            .collect_vec();
        let settings = SelectionSettings::new().filter(move || Group::ID.eq_any(group_ids.clone()));
        let groups = Group::list(&mut db_pool.get().await?, settings).await?;
        Arc::new(
            groups
                .into_iter()
                .map(|g| (g.id, g))
                .collect::<HashMap<_, _>>(),
        )
    };

    // Fetch roles and build the response
    let Ok(results) = v2::Protected::from_iter(user_groups.into_iter().map(
        |(
            UserWithIdentities {
                user: models::User { id, name },
                identities,
            },
            groups,
        )| {
            let group_by_id = group_by_id.clone();
            v2::subject_roles(authz::Subject::user(id)).map(async move |roles| {
                UserInfo {
                    id,
                    name,
                    identities,
                    roles: HashSet::from_iter(roles),
                    groups: groups
                        .into_iter()
                        // Skip group if it does not exist
                        .filter_map(|g| group_by_id.get(&*g).cloned())
                        .collect(),
                }
            })
        },
    ))
    .authorize(&system)
    .await?
    .access()
    .await?;

    Ok(Json(results))
}

#[derive(Debug, Serialize, ToSchema)]
#[cfg_attr(test, derive(Deserialize, PartialEq, Eq))]
pub(in crate::views) struct ResourcePrivileges {
    resource_id: i64,
    privileges: HashSet<StandardPrivilege>,
}

#[editoast_derive::route]
#[utoipa::path(
    post,
    path = "",
    tag = "authz",
    request_body(
        content = inline(HashMap<ResourceType, Vec<i64>>),
        description = "The resources of which to get the request sender's privileges.",
    ),
    responses((
        status = 200,
        description = "The privileges of the user sending the request over each requested resource. \
        The resource is omitted if it does not exist. \
        An empty privileges list is returned if the user has no privileges over it.",
        body = inline(HashMap<ResourceType, Vec<ResourcePrivileges>>)
    )),
)]
#[expect(deprecated, reason = "ViewError migration is ongoing")]
pub(in crate::views) async fn user_privileges(
    State(AppState {
        db_pool, openfga, ..
    }): State<AppState>,
    Extension(authn_state): Extension<crate::authentication::State>,
    Json(resources_ids): Json<HashMap<ResourceType, Vec<i64>>>,
) -> Result<Json<HashMap<ResourceType, Vec<ResourcePrivileges>>>> {
    let mut result = HashMap::<_, Vec<_>>::new();
    let missing_resources = retrieve_missing_resource_ids(
        db_pool.get().await?,
        resources_ids.iter().flat_map(|(resource_type, ids)| {
            std::iter::repeat(*resource_type).zip(ids.iter().copied())
        }),
    )
    .await?;

    match &authn_state {
        crate::authentication::State::Authenticated { user, .. } => {
            let resources = resources_ids.into_iter().flat_map(|(resource_type, ids)| {
                let missing_ids = &missing_resources[&resource_type];
                // Missing resources are not an error under this API: omit them before authorization.
                ids.into_iter()
                    .filter(|id| !missing_ids.contains(id))
                    .map(move |id| match resource_type {
                        ResourceType::Infra => Resource::Infra(authz::Infra(id)),
                        ResourceType::RollingStock => {
                            Resource::RollingStock(authz::RollingStock(id))
                        }
                        ResourceType::Project => Resource::Project(authz::Project(id)),
                    })
            });
            let protected_privileges = resources.into_iter().map(|resource| match resource {
                resource @ Resource::Infra(infra) => v2::infra_privileges(*user, infra)
                    .collect_into::<HashSet<StandardPrivilege>>()
                    .zip(v2::Protected::value(resource)),
                resource @ Resource::RollingStock(rolling_stock) => {
                    v2::rolling_stock_privileges(*user, rolling_stock)
                        .collect_into::<HashSet<StandardPrivilege>>()
                        .zip(v2::Protected::value(resource))
                }
                resource @ Resource::Project(project) => v2::project_privileges(*user, project)
                    .collect_into::<HashSet<StandardPrivilege>>()
                    .zip(v2::Protected::value(resource)),
            });
            let authorizer = authn_state.authorizer(&openfga);
            let accesses = authorizer.authorize_all(protected_privileges).await?;
            for access in v2::Access::access_all(accesses).await? {
                match access {
                    Ok((privileges, resource)) => {
                        result
                            .entry(resource.get_type())
                            .or_default()
                            .push(ResourcePrivileges {
                                resource_id: resource.id(),
                                privileges,
                            });
                    }
                    Err(Check::HasInfraPrivilege(
                        Actor::Issuer,
                        InfraPrivilege::CanRestrictedRead,
                        infra,
                    )) => {
                        result
                            .entry(ResourceType::Infra)
                            .or_default()
                            .push(ResourcePrivileges {
                                resource_id: *infra,
                                privileges: HashSet::new(),
                            });
                    }
                    Err(Check::HasRollingStockPrivilege(
                        Actor::Issuer,
                        RollingStockPrivilege::CanRestrictedRead,
                        rolling_stock,
                    )) => {
                        result.entry(ResourceType::RollingStock).or_default().push(
                            ResourcePrivileges {
                                resource_id: *rolling_stock,
                                privileges: HashSet::new(),
                            },
                        );
                    }
                    Err(Check::HasProjectPrivilege(
                        Actor::Issuer,
                        ProjectPrivilege::HasAccess,
                        project,
                    )) => {
                        result
                            .entry(ResourceType::Project)
                            .or_default()
                            .push(ResourcePrivileges {
                                resource_id: project.0,
                                privileges: HashSet::new(),
                            })
                    }
                    Err(_) => return Err(AuthorizationError::Forbidden.into()),
                }
            }
        }
        crate::authentication::State::Skip => {
            let privileges = HashSet::from([
                StandardPrivilege::CanRestrictedRead,
                StandardPrivilege::CanRead,
                StandardPrivilege::CanShareRead,
                StandardPrivilege::CanWrite,
                StandardPrivilege::CanShareWrite,
                StandardPrivilege::CanDelete,
                StandardPrivilege::CanShareOwnership,
                StandardPrivilege::CanRevoke,
            ]);
            let project_privilege = HashSet::from([StandardPrivilege::HasAccess]);
            for (resource_type, ids) in resources_ids {
                let missing_ids = &missing_resources[&resource_type];
                result.entry(resource_type).or_default().extend(
                    ids.into_iter()
                        .filter(|id| !missing_ids.contains(id))
                        .map(|resource_id| ResourcePrivileges {
                            resource_id,
                            privileges: if resource_type == ResourceType::Project {
                                project_privilege.clone()
                            } else {
                                privileges.clone()
                            },
                        }),
                );
            }
        }
    }
    Ok(Json(result))
}

async fn retrieve_missing_resource_ids(
    mut conn: database::DbConnection,
    resources: impl IntoIterator<Item = (ResourceType, i64)>,
) -> std::result::Result<HashMap<ResourceType, HashSet<i64>>, models::Error> {
    let mut resources = resources
        .into_iter()
        .into_group_map()
        .into_iter()
        .map(|(resource_type, ids)| (resource_type, ids.into_iter().collect()))
        .collect::<HashMap<ResourceType, HashSet<i64>>>();
    let infra_ids = resources.remove(&ResourceType::Infra).unwrap_or_default();
    let rolling_stock_ids = resources
        .remove(&ResourceType::RollingStock)
        .unwrap_or_default();
    let project_ids = resources.remove(&ResourceType::Project).unwrap_or_default();

    let mut rolling_stock_conn = conn.clone();
    let mut project_conn = conn.clone();
    let ((_, missing_infras), (_, missing_rolling_stocks), (_, missing_projects)) = tokio::try_join!(
        Infra::retrieve_batch::<_, Vec<_>>(&mut conn, infra_ids),
        RollingStock::retrieve_batch::<_, Vec<_>>(&mut rolling_stock_conn, rolling_stock_ids),
        Project::retrieve_batch::<_, Vec<_>>(&mut project_conn, project_ids),
    )?;

    Ok(HashMap::from([
        (ResourceType::Infra, missing_infras),
        (ResourceType::RollingStock, missing_rolling_stocks),
        (ResourceType::Project, missing_projects),
    ]))
}

#[derive(Serialize, ToSchema)]
#[cfg_attr(test, derive(Debug, Deserialize, PartialEq))]
pub(in crate::views) struct UserResourceGrant {
    id: i64,
    grant: StandardGrant,
}

#[editoast_derive::route]
#[utoipa::path(
    post,
    path = "",
    tag = "authz",
    request_body(
        content = inline(HashMap<ResourceType, Vec<i64>>),
        description = "HashMap of resource type with a list of resource id to get the grants for. If a resource doesn't exist, it will be omitted.",
    ),
    responses((
        status = 200,
        description = "Get grants info of the current user for the given resources in body",
        body = inline(HashMap<ResourceType, Vec<UserResourceGrant>>)
    )),
)]
#[expect(deprecated, reason = "ViewError migration is ongoing")]
pub(in crate::views) async fn user_grants(
    State(AppState {
        db_pool, openfga, ..
    }): State<AppState>,
    Extension(authn_state): Extension<crate::authentication::State>,
    Json(body): Json<HashMap<ResourceType, Vec<i64>>>,
) -> Result<Json<HashMap<ResourceType, Vec<UserResourceGrant>>>> {
    let user = authn_state
        .user()
        .ok_or(AuthorizationError::Unauthenticated)?;
    let authorizer = authn_state.authorizer(&openfga);
    let mut response = HashMap::<_, Vec<UserResourceGrant>>::new();
    let missing_resources = retrieve_missing_resource_ids(
        db_pool.get().await?,
        body.iter().flat_map(|(resource_type, ids)| {
            std::iter::repeat(*resource_type).zip(ids.iter().copied())
        }),
    )
    .await?;
    // Missing resources are not an error under this API: omit them before authorization.
    // TODO build all protected at once, zip them and batch send them with `authorize_all`
    for (resource_type, ids) in &body {
        for id in ids {
            if missing_resources[resource_type].contains(id) {
                continue;
            }
            let grant_access = match resource_type {
                ResourceType::Infra => {
                    authz::v2::infra_effective_grant(authz::Subject::user(user), authz::Infra(*id))
                        .map_some_into::<StandardGrant>()
                }
                ResourceType::RollingStock => authz::v2::rolling_stock_effective_grant(
                    authz::Subject::user(user),
                    authz::RollingStock(*id),
                )
                .map_some_into::<StandardGrant>(),
                ResourceType::Project => authz::v2::project_effective_grant(
                    authz::Subject::user(user),
                    authz::Project(*id),
                )
                .map_some_into::<StandardGrant>(),
            }
            .authorize(&authorizer)
            .await?
            .access()
            .await?;
            let grant = match grant_access {
                Ok(Some(grant)) => grant,
                Ok(None) => continue,
                Err(Check::HasInfraPrivilege(
                    Actor::Issuer,
                    InfraPrivilege::CanRestrictedRead,
                    infra,
                )) => {
                    tracing::warn!(%infra, "user cannot read infra — skipping");
                    continue;
                }
                Err(Check::HasRollingStockPrivilege(
                    Actor::Issuer,
                    RollingStockPrivilege::CanRestrictedRead,
                    rolling_stock,
                )) => {
                    tracing::warn!(%rolling_stock, "user cannot read rolling stock — skipping");
                    continue;
                }
                Err(Check::HasProjectPrivilege(
                    Actor::Issuer,
                    ProjectPrivilege::HasAccess,
                    project,
                )) => {
                    tracing::warn!(%project, "user does not have access to project — skipping");
                    continue;
                }
                Err(_) => return Err(AuthorizationError::Forbidden.into()),
            };
            response
                .entry(*resource_type)
                .or_default()
                .push(UserResourceGrant { id: *id, grant });
        }
    }

    Ok(Json(response))
}

#[derive(Deserialize, IntoParams)]
pub(in crate::views) struct ResourceTypeParam {
    resource_type: ResourceType,
}

#[derive(Deserialize, IntoParams)]
pub(in crate::views) struct ResourceIdParam {
    resource_id: i64,
}

#[derive(Serialize, ToSchema)]
#[cfg_attr(test, derive(Debug, Deserialize))]
pub(in crate::views) struct SubjectGrant {
    id: i64,
    name: String,
    r#type: SubjectType,
    grant: StandardGrant,
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub(in crate::views) struct ResourceGrantedUserQueryParam {
    direct_grant: Option<bool>,
}

#[editoast_derive::route]
#[utoipa::path(
    get,
    path = "",
    tag = "authz",
    description= "Get list of users and groups that have a grant on the resource. Per default it returns the effective list. To retrieve the direct list, you must use ?directGrant=true",
    params(ResourceTypeParam, ResourceIdParam, ResourceGrantedUserQueryParam),
    responses(
        (status = 200, description = "List of users and groups that have a grant on the resource.", body = inline(Vec<SubjectGrant>)),
    ),
)]
#[expect(deprecated, reason = "ViewError migration is ongoing")]
pub(in crate::views) async fn resource_granted_users(
    Extension(authn_state): Extension<crate::authentication::State>,
    State(AppState {
        db_pool, openfga, ..
    }): State<AppState>,
    Path(ResourceTypeParam { resource_type }): Path<ResourceTypeParam>,
    Path(ResourceIdParam { resource_id }): Path<ResourceIdParam>,
    Query(query_params): Query<ResourceGrantedUserQueryParam>,
) -> Result<Json<Vec<SubjectGrant>>> {
    let grant_type = match query_params.direct_grant {
        Some(true) => GrantType::Direct,
        Some(false) | None => GrantType::Effective,
    };
    let mut conn = db_pool.get().await?;
    let openfga = &openfga;
    let authorizer = authn_state.authorizer(openfga);
    // Ask OpenFGA about grants on the resource
    let mut grants = match resource_type {
        ResourceType::Infra => {
            let infra = authz::Infra(resource_id);
            Infra::exists_or_fail(&mut conn, resource_id, || AuthzError::UnknownResource {
                resource_id,
            })
            .await?;
            authorizer
                .authorize(
                    InfraGrant::iter()
                        .map(|grant| {
                            authz::v2::infra_granted_subjects(infra, grant, grant_type)
                                .map(async move |p| (p, StandardGrant::from(grant)))
                        })
                        .collect(),
                )
                .await?
                .access()
                .await?
                .map_err(|_| AuthorizationError::Forbidden)?
        }
        ResourceType::RollingStock => {
            let rolling_stock = authz::RollingStock(resource_id);
            RollingStock::exists_or_fail(&mut conn, resource_id, || AuthzError::UnknownResource {
                resource_id,
            })
            .await?;
            authorizer
                .authorize(
                    RollingStockGrant::iter()
                        .map(|grant| {
                            authz::v2::rolling_stock_granted_subjects(
                                rolling_stock,
                                grant,
                                grant_type,
                            )
                            .map(async move |p| (p, StandardGrant::from(grant)))
                        })
                        .collect(),
                )
                .await?
                .access()
                .await?
                .map_err(|_| AuthorizationError::Forbidden)?
        }
        ResourceType::Project => {
            let project = authz::Project(resource_id);
            Project::exists_or_fail(&mut conn, resource_id, || AuthzError::UnknownResource {
                resource_id,
            })
            .await?;
            authorizer
                .authorize(
                    ProjectGrant::iter()
                        .map(|grant| {
                            authz::v2::project_granted_subjects(project, grant, grant_type)
                                .map(async move |p| (p, StandardGrant::from(grant)))
                        })
                        .collect(),
                )
                .await?
                .access()
                .await?
                .map_err(|_| AuthorizationError::Forbidden)?
        }
    };

    // NOTE: the same subject can appear in multiple lists. This can happen
    // if a user inherits a grant from one of its groups and also has a direct grant.
    // Implicit grants are not the same thing as privileges: they are not the same object,
    // are not represented by the same enum, do no work on the same scale or in the same way.
    // The deduplication happens in the map collection below, but the sorting is important to
    // ensure the higher grant is kept in case of duplicates (last item wins).
    grants.sort_by_key(|(_, grant)| *grant);

    let mut subjects_grant = grants
        .into_iter()
        .flat_map(|(subjects, grant)| {
            subjects.into_iter().map(move |subject| match subject {
                authz::Subject::User(authz::User(id)) => (id, grant),
                authz::Subject::Group(authz::Group(id)) => (id, grant),
            })
        })
        .collect::<HashMap<_, _>>();

    if subjects_grant.is_empty() {
        // No point querying the database if there are no subjects with grants.
        return Ok(Json(vec![]));
    }

    let subjects_id = subjects_grant.keys().copied().collect_vec();

    // Query subject details from the database
    #[expect(deprecated, reason = "ViewError migration is ongoing")]
    let (mut users, mut groups) = db_pool
        .get()
        .await?
        .transaction::<_, crate::error::InternalError, _, _>(async |mut conn| {
            let users = {
                let subjects_id = subjects_id.clone();
                User::list(
                    &mut conn,
                    SelectionSettings::new().filter(move || User::ID.eq_any(subjects_id.clone())),
                )
                .await?
                .into_iter()
                .map(|u| (u.id, u.name))
                .collect::<HashMap<_, _>>()
            };

            let groups = {
                let subjects_id = subjects_id.clone();
                Group::list(
                    &mut conn,
                    SelectionSettings::new().filter(move || Group::ID.eq_any(subjects_id.clone())),
                )
                .await?
                .into_iter()
                .map(|g| (g.id, g.name))
                .collect::<HashMap<_, _>>()
            };

            Ok((users, groups))
        })
        .await?;

    // We have everything we need to build the response.
    let subjects_grant = subjects_id
        .into_iter()
        .filter_map(|id| {
            let subject = users
                .remove(&id)
                .map(|name| (name, SubjectType::User))
                .or_else(|| groups.remove(&id).map(|name| (name, SubjectType::Group)));
            let Some((name, r#type)) = subject else {
                // OpenFGA may return subjects that don't exist anymore, skip them
                return None;
            };
            let grant = subjects_grant
                .remove(&id)
                .expect("subjects_id is a subset of subjects_grant keys by construction");
            Some(SubjectGrant {
                id,
                name,
                r#type,
                grant,
            })
        })
        .collect_vec();

    Ok(Json(subjects_grant))
}

#[derive(Deserialize, ToSchema)]
pub(in crate::views) struct GrantBody {
    resource_type: ResourceType,
    resource_id: i64,
    subject_id: i64,
    grant: StandardGrant,
}

#[derive(Deserialize, ToSchema)]
pub(in crate::views) struct RevokeBody {
    resource_type: ResourceType,
    resource_id: i64,
    subject_id: i64,
}

/// `grant` XOR `revoke` is expected
#[derive(Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub(in crate::views) enum BodyUpdateGrants {
    Grant(Vec<GrantBody>),
    Revoke(Vec<RevokeBody>),
}

#[editoast_derive::route]
#[utoipa::path(
    post,
    path = "",
    tag = "authz",
    request_body(
        content = inline(BodyUpdateGrants),
        description = "List of new authorization to add or to remove (i.e. grants a resource to a person)",
    ),
    responses(
        (status = 201, description = "Successful granting"),
        (status = 204, description = "Successful revoking"),
    ),
)]
#[expect(deprecated, reason = "ViewError migration is ongoing")]
pub(in crate::views) async fn update_grants(
    State(AppState {
        db_pool, openfga, ..
    }): State<AppState>,
    Extension(authn_state): Extension<crate::authentication::State>,
    Json(body): Json<BodyUpdateGrants>,
) -> Result<impl IntoResponse> {
    {
        let conn = db_pool.get().await?;
        let missing_resources = match &body {
            BodyUpdateGrants::Grant(grants) => {
                retrieve_missing_resource_ids(
                    conn,
                    grants
                        .iter()
                        .map(|grant| (grant.resource_type, grant.resource_id)),
                )
                .await?
            }
            BodyUpdateGrants::Revoke(revokes) => {
                retrieve_missing_resource_ids(
                    conn,
                    revokes
                        .iter()
                        .map(|revoke| (revoke.resource_type, revoke.resource_id)),
                )
                .await?
            }
        };
        let missing_resource_id = [
            ResourceType::Infra,
            ResourceType::RollingStock,
            ResourceType::Project,
        ]
        .into_iter()
        .find_map(|resource_type| missing_resources[&resource_type].iter().min().copied());
        if let Some(resource_id) = missing_resource_id {
            return Err(AuthzError::UnknownResource { resource_id }.into());
        }
    }

    // Fetch subjects from the database and determine whether they're a user or a group.
    let subjects = {
        let subjects_id = match &body {
            BodyUpdateGrants::Grant(grants) => grants.iter().map(|g| g.subject_id).collect_vec(),
            BodyUpdateGrants::Revoke(revoke) => revoke.iter().map(|r| r.subject_id).collect_vec(),
        };
        let mut conn = db_pool.get().await?;
        let mut conn2 = conn.clone();
        let (users, groups) = tokio::try_join!(
            models::User::list(
                &mut conn,
                SelectionSettings::new().filter({
                    let ids = subjects_id.clone();
                    move || models::User::ID.eq_any(ids.clone())
                })
            ),
            models::Group::list(
                &mut conn2,
                SelectionSettings::new()
                    .filter(move || models::Group::ID.eq_any(subjects_id.clone()))
            )
        )?;
        users
            .into_iter()
            .map(|models::User { id, .. }| (id, authz::Subject::User(authz::User(id))))
            .chain(
                groups
                    .into_iter()
                    .map(|models::Group { id, .. }| (id, authz::Subject::Group(authz::Group(id)))),
            )
            .collect::<HashMap<_, _>>()
    };

    let authorizer = authn_state.authorizer(&openfga);

    match body {
        BodyUpdateGrants::Grant(grants) => {
            let prot = grants
                .into_iter()
                .map(|g| g.into_protected(&subjects))
                .process_results(|iter| authz::v2::Protected::from_iter(iter))?;

            match prot.authorize(&authorizer).await?.access().await? {
                Ok(_) => Ok(StatusCode::CREATED),
                Err(check) => match check {
                    Check::IsNotLastInfraOwner(_, _)
                    | Check::IsNotLastRollingStockOwner(_, _)
                    | Check::IsNotLastProjectOwner(_, _) => {
                        Err(AuthorizationError::ForbiddenRevokeLastOwner.into())
                    }
                    _ => Err(AuthorizationError::Forbidden.into()),
                },
            }
        }
        BodyUpdateGrants::Revoke(revokes) => {
            let prot = revokes
                .into_iter()
                .map(|r| r.into_protected(&subjects))
                .process_results(|iter| authz::v2::Protected::from_iter(iter))?;

            match prot.authorize(&authorizer).await?.access().await? {
                Ok(_) => Ok(StatusCode::NO_CONTENT),
                Err(
                    Check::IsNotLastInfraOwner(_, _)
                    | Check::IsNotLastRollingStockOwner(_, _)
                    | Check::IsNotLastProjectOwner(_, _),
                ) => Err(AuthorizationError::ForbiddenRevokeLastOwner.into()),
                Err(_) => Err(AuthorizationError::Forbidden.into()),
            }
        }
    }
}

impl GrantBody {
    fn into_protected(
        self,
        subjects: &HashMap<i64, authz::Subject>,
    ) -> std::result::Result<authz::v2::Protected<()>, AuthzError> {
        let Self {
            resource_type,
            resource_id,
            subject_id,
            grant,
        } = self;
        let subject = subjects
            .get(&subject_id)
            .ok_or_else(|| AuthzError::UnknownSubject { subject_id })?;
        Ok(match resource_type {
            ResourceType::Infra => {
                authz::v2::infra_set_grant(*subject, resource_id.into(), grant.into())
            }
            ResourceType::RollingStock => {
                authz::v2::rolling_stock_set_grant(*subject, resource_id.into(), grant.into())
            }
            ResourceType::Project => {
                TryInto::<ProjectGrant>::try_into(grant).map_err(|IncompatibleGrant(grant)| {
                    AuthzError::IncompatibleGrant {
                        grant,
                        resource_type,
                    }
                })?;
                authz::v2::project_set_grant(*subject, resource_id.into())
            }
        })
    }
}

impl RevokeBody {
    fn into_protected(
        self,
        subjects: &HashMap<i64, authz::Subject>,
    ) -> std::result::Result<authz::v2::Protected<bool>, AuthzError> {
        let Self {
            resource_type,
            resource_id,
            subject_id,
        } = self;
        let subject = subjects
            .get(&subject_id)
            .ok_or_else(|| AuthzError::UnknownSubject { subject_id })?;
        Ok(match resource_type {
            ResourceType::Infra => authz::v2::infra_revoke_grant(*subject, resource_id.into()),
            ResourceType::RollingStock => {
                authz::v2::rolling_stock_revoke_grant(*subject, resource_id.into())
            }
            ResourceType::Project => authz::v2::project_revoke_grant(*subject, resource_id.into()),
        })
    }
}

#[editoast_derive::route(Role::Admin)]
#[utoipa::path(
    get,
    path = "",
    tag = "authz",
    responses((
        status = 200,
        description = "List all the groups",
        body = inline(Vec<Group>),
    ))
)]
#[expect(deprecated, reason = "ViewError migration is ongoing")]
pub(in crate::views) async fn list_groups(
    State(db_pool): State<Arc<DbConnectionPool>>,
) -> Result<Json<Vec<Group>>> {
    let mut groups = Group::list(&mut db_pool.get().await?, SelectionSettings::new()).await?;

    groups.sort_by_key(|g| g.id);

    Ok(Json(groups))
}

#[derive(Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub(in crate::views) struct CreateUserForm {
    name: String,
    identities: Vec<String>,
    groups: HashSet<i64>,
    roles: HashSet<Role>,
}

#[derive(Debug, thiserror::Error, ViewError)]
#[error("The group `{group_id}` does not exist")]
#[view_error(status = NOT_FOUND, context, path = group::not_found)]
pub(in crate::views) struct GroupNotFound {
    group_id: i64,
}

#[derive(Debug, thiserror::Error, ViewError, derive_more::From)]
pub(in crate::views) enum CreateUserError {
    #[error("no identity provided for the new user")]
    #[view_error(status = UNPROCESSABLE_ENTITY)]
    NoIdentityProvided,
    #[error(transparent)]
    GroupNotFound(
        #[from]
        #[view_error]
        GroupNotFound,
    ),
    #[error("the provided identity `{identity:?}` is already associated with another user")]
    #[view_error(status = CONFLICT)]
    IdentityAlreadyExists { identity: String },
    #[error(transparent)]
    #[from(database::DatabaseError, database::DatabasePoolError, models::Error)]
    Database(
        #[from]
        #[view_error]
        DatabaseError,
    ),
    #[error(transparent)]
    OpenFgaError(
        #[from]
        #[view_error]
        OpenFgaError,
    ),
}

impl From<models::authn::user::AddIdentitiesError> for CreateUserError {
    fn from(value: models::authn::user::AddIdentitiesError) -> Self {
        match value {
            models::authn::user::AddIdentitiesError::DuplicateIdentity(identity) => {
                CreateUserError::IdentityAlreadyExists { identity }
            }
            models::authn::user::AddIdentitiesError::Error(error) => {
                CreateUserError::Database(DatabaseError::from(error))
            }
        }
    }
}

#[editoast_derive::route(Role::Admin)]
#[utoipa::path(
    post,
    path = "",
    tag = "authz",
    request_body(
        content = inline(CreateUserForm),
        description = "User to create, with its identities, groups, and roles",
    ),
    responses((status = 201, description = "User created", body = inline(UserInfo)), CreateUserError),
)]
pub(in crate::views) async fn create_user(
    State(AppState {
        db_pool, openfga, ..
    }): State<AppState>,
    Json(CreateUserForm {
        name,
        identities,
        groups,
        roles,
    }): Json<CreateUserForm>,
) -> std::result::Result<(StatusCode, Json<UserInfo>), CreateUserError> {
    let mut conn = db_pool.get().await.map_err(DatabaseError::from)?;

    if identities.is_empty() {
        return Err(CreateUserError::NoIdentityProvided);
    }

    // Check that the input groups all exist:
    let (groups, missing): (HashSet<Group>, _) = Group::retrieve_batch(&mut conn, groups)
        .await
        .map_err(DatabaseError::from)?;
    if let Some(subject_id) = missing.into_iter().next() {
        return Err(CreateUserError::GroupNotFound(GroupNotFound {
            group_id: subject_id,
        }));
    }

    // Persist the user and its roles or rollback if anything fails:
    let created_user = conn
        .transaction::<models::User, CreateUserError, _, _>(async |conn| {
            // Persist the user in the database:
            let new_user = User::register(conn.clone(), identities.clone(), name.clone()).await?;

            // Persist the user groups and roles in OpenFGA:
            let authz_user = authz::User(new_user.id);
            let add_groups_op =
                v2::Protected::from_iter(groups.iter().map(|group| {
                    v2::add_members(authz::Group(group.id), HashSet::from([authz_user]))
                }));
            let add_roles_op = v2::add_roles(authz::Subject::user(authz_user), roles.clone());
            let system_authorizer = SystemAuthorizer::new_infallible(&openfga);
            add_roles_op
                .zip(add_groups_op)
                .run::<OpenFgaError, _>(&system_authorizer)
                .await?;

            Ok(new_user)
        })
        .await?;

    Ok((
        StatusCode::CREATED,
        Json(UserInfo {
            id: created_user.id,
            name,
            identities,
            roles,
            groups,
        }),
    ))
}

#[derive(Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub(in crate::views) struct CreateGroupForm {
    name: String,
    roles: HashSet<Role>,
}

#[derive(Debug, thiserror::Error, ViewError, derive_more::From)]
pub(in crate::views) enum CreateGroupError {
    #[error(transparent)]
    #[from(database::DatabaseError, database::DatabasePoolError, models::Error)]
    Database(#[view_error] DatabaseError),
    #[error(transparent)]
    OpenFgaError(
        #[from]
        #[view_error]
        OpenFgaError,
    ),
}

#[editoast_derive::route(Role::Admin)]
#[utoipa::path(
    put,
    path = "",
    tag = "authz",
    request_body(
        content = inline(CreateGroupForm),
        description = "Group to create with its roles",
    ),
    responses((status = 201, description = "Group created", body = inline(GroupInfo)), CreateGroupError),
)]
pub(in crate::views) async fn create_group(
    State(AppState {
        db_pool, openfga, ..
    }): State<AppState>,
    Json(CreateGroupForm { name, roles }): Json<CreateGroupForm>,
) -> std::result::Result<(StatusCode, Json<GroupInfo>), CreateGroupError> {
    let conn = db_pool.get().await?;
    let group_info = conn
        .transaction::<_, CreateGroupError, _, _>(async |conn| {
            let models::Group { id, name } = models::Group::upsert(conn, name).await?;
            let system_authorizer = SystemAuthorizer::new_infallible(&openfga);
            v2::add_roles(authz::Subject::group(id), roles.clone())
                .run::<OpenFgaError, _>(&system_authorizer)
                .await?;
            Ok(GroupInfo { id, name, roles })
        })
        .await?;
    Ok((StatusCode::CREATED, Json(group_info)))
}

#[derive(Deserialize, IntoParams)]
pub(in crate::views) struct GroupIdParam {
    group_id: i64,
}

#[derive(Debug, thiserror::Error, ViewError, derive_more::From)]
pub(in crate::views) enum DeleteGroupError {
    #[error(transparent)]
    GroupNotFound(
        #[from]
        #[view_error]
        GroupNotFound,
    ),
    #[error(transparent)]
    #[from(database::DatabaseError, database::DatabasePoolError, models::Error)]
    Database(#[view_error] DatabaseError),
}

#[editoast_derive::route(Role::Admin)]
#[utoipa::path(
    delete,
    path = "",
    tag = "authz",
    params(GroupIdParam),
    responses((status = 204, description = "Delete a group"), DeleteGroupError),
)]
pub(in crate::views) async fn delete_group(
    State(AppState { db_pool, .. }): State<AppState>,
    Path(GroupIdParam { group_id }): Path<GroupIdParam>,
) -> std::result::Result<impl IntoResponse, DeleteGroupError> {
    let mut conn = db_pool.get().await?;
    if models::Group::delete_static(&mut conn, group_id).await? {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(DeleteGroupError::GroupNotFound(GroupNotFound { group_id }))
    }
}

#[derive(Debug, thiserror::Error, ViewError, derive_more::From)]
pub(in crate::views) enum ListUsersError {
    #[error(transparent)]
    #[from(database::DatabaseError, database::DatabasePoolError, models::Error)]
    Database(#[view_error] DatabaseError),
    #[error(transparent)]
    OpenFgaError(
        #[from]
        #[view_error]
        OpenFgaError,
    ),
}

#[editoast_derive::route(Role::Admin)]
#[utoipa::path(
    get,
    path = "",
    tag = "authz",
    responses((
        status = 200,
        description = "List all the users",
        body = inline(Vec<FullUserInfo>),
    ),
    ListUsersError,
    )
)]
pub(in crate::views) async fn list_users(
    State(AppState {
        db_pool, openfga, ..
    }): State<AppState>,
) -> std::result::Result<Json<Vec<FullUserInfo>>, ListUsersError> {
    let user_with_identities = UserWithIdentities::stream(db_pool.get().await?)
        .await?
        .try_collect::<Vec<_>>()
        .await?;

    // Fetch roles and groups for each user in parallel using OpenFGA
    let protected_list = user_with_identities
        .iter()
        .map(|UserWithIdentities { user, .. }| {
            let list_roles = authz::v2::subject_roles(authz::Subject::user(user.id));
            let list_groups = authz::v2::user_groups(authz::User(user.id));
            let direct_roles = authz::v2::user_direct_roles(authz::User(user.id));
            list_roles.zip(list_groups).zip(direct_roles)
        })
        .collect_vec();

    let protected = v2::Protected::from_iter(protected_list);

    let system_authorizer = SystemAuthorizer::new_infallible(&openfga);
    let all_users_roles_and_groups = protected.run::<OpenFgaError, _>(&system_authorizer).await?;

    // Fetch groups from the database to get their names
    let groups_from_db: BTreeMap<_, _> = Group::retrieve_batch_with_key_unchecked(
        &mut db_pool.get().await?,
        all_users_roles_and_groups
            .iter()
            .flat_map(|((_, groups), _)| groups.iter().map(|g| **g))
            .collect_vec(),
    )
    .await?;

    // Build the final response by combining user info, roles, and groups
    let users = all_users_roles_and_groups
        .into_iter()
        .zip(user_with_identities)
        .map(
            |(
                ((effective_roles, groups), direct_roles),
                UserWithIdentities { user, identities },
            )| {
                let groups = groups
                    .into_iter()
                    .filter_map(|g| groups_from_db.get(&*g).cloned())
                    .collect::<HashSet<_>>();
                FullUserInfo {
                    id: user.id,
                    name: user.name,
                    identities,
                    direct_roles,
                    effective_roles: HashSet::from_iter(effective_roles),
                    groups,
                }
            },
        )
        .collect_vec();

    Ok(Json(users))
}

#[derive(Debug, thiserror::Error, ViewError, derive_more::From)]
pub(in crate::views) enum DeleteUserError {
    #[error(transparent)]
    UserNotFound(
        #[from]
        #[view_error]
        UserNotFound,
    ),
    #[error(transparent)]
    #[from(database::DatabaseError, database::DatabasePoolError, models::Error)]
    Database(#[view_error] DatabaseError),
}

#[derive(Debug, thiserror::Error, ViewError)]
#[error("The user `{user_id}` does not exist")]
#[view_error(status = NOT_FOUND, context, path = user::not_found)]
pub(in crate::views) struct UserNotFound {
    user_id: i64,
}

#[derive(Deserialize, IntoParams)]
pub(in crate::views) struct UserIdParam {
    user_id: i64,
}

#[editoast_derive::route(Role::Admin)]
#[utoipa::path(
    delete,
    path = "/users/{user_id}",
    tag = "authz",
    params(UserIdParam),
    responses(
        (
            status = 204,
            description = "The user was successfully deleted",
        ),
        DeleteUserError
    ),
)]
pub(in crate::views) async fn delete_user(
    State(AppState { db_pool, .. }): State<AppState>,
    Path(UserIdParam { user_id }): Path<UserIdParam>,
) -> std::result::Result<impl IntoResponse, DeleteUserError> {
    let mut conn = db_pool.get().await?;
    if User::delete_static(&mut conn, user_id).await? {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(UserNotFound { user_id })?
    }
}

#[derive(Debug, thiserror::Error, ViewError, derive_more::From)]
pub(in crate::views) enum UpdateUserError {
    #[error("no identity provided for the new user")]
    #[view_error(status = UNPROCESSABLE_ENTITY)]
    NoIdentityProvided,
    #[error(transparent)]
    UserNotFound(
        #[from]
        #[view_error]
        UserNotFound,
    ),
    #[error("the provided identity `{identity:?}` is already associated with another user")]
    #[view_error(status = CONFLICT)]
    IdentityAlreadyExists { identity: String },
    #[error(transparent)]
    #[from(database::DatabaseError, database::DatabasePoolError, models::Error)]
    Database(#[view_error] DatabaseError),
    #[error(transparent)]
    OpenFgaError(
        #[from]
        #[view_error]
        OpenFgaError,
    ),
}

impl From<models::authn::user::AddIdentitiesError> for UpdateUserError {
    fn from(value: models::authn::user::AddIdentitiesError) -> Self {
        match value {
            models::authn::user::AddIdentitiesError::DuplicateIdentity(identity) => {
                UpdateUserError::IdentityAlreadyExists { identity }
            }
            models::authn::user::AddIdentitiesError::Error(error) => {
                UpdateUserError::Database(DatabaseError::from(error))
            }
        }
    }
}

#[editoast_derive::route(Role::Admin)]
#[utoipa::path(
    patch,
    path = "/user/{user_id}",
    tag = "authz",
    params(UserIdParam),
    request_body(
        content = inline(CreateUserForm),
        description = "The new values for the user to update",
    ),
    responses(
        (status = 200, description = "The updated user", body = inline(UserInfo)),
        UpdateUserError
    ),
)]
pub(in crate::views) async fn update_user(
    State(AppState {
        db_pool, openfga, ..
    }): State<AppState>,
    Path(UserIdParam { user_id }): Path<UserIdParam>,
    Json(CreateUserForm {
        name,
        identities,
        groups,
        roles,
    }): Json<CreateUserForm>,
) -> std::result::Result<(StatusCode, Json<UserInfo>), UpdateUserError> {
    if identities.is_empty() {
        return Err(UpdateUserError::NoIdentityProvided);
    }

    let conn = db_pool.get().await?;
    let user_info = conn
        .transaction::<_, UpdateUserError, _, _>(async move |mut conn| {
            let user = User::changeset()
                .name(name)
                .update_or_fail(&mut conn, user_id, || {
                    UpdateUserError::UserNotFound(UserNotFound { user_id })
                })
                .await?;

            // Update the user identities
            let existing_identities = user.get_identities(conn.clone()).await?;
            let identities_to_add = identities
                .clone()
                .into_iter()
                .filter(|identity| !existing_identities.contains(identity))
                .collect_vec();
            let identities_to_remove = existing_identities
                .clone()
                .into_iter()
                .filter(|identity| !identities.contains(identity))
                .collect_vec();
            user.add_identities(conn.clone(), identities_to_add).await?;
            let _ = user
                .remove_identities(conn.clone(), identities_to_remove)
                .await
                .map_err(|err| match err {
                    models::authn::user::RemoveIdentitiesError::NoRemainingIdentities {
                        ..
                    } => unreachable!(
                        "an identity was provided and we only delete the extra identities"
                    ),
                    models::authn::user::RemoveIdentitiesError::Error(error) => error,
                })?;

            // Update the user roles and groups
            let system_authorizer = SystemAuthorizer::new_infallible(&openfga);
            let subject = authz::Subject::user(user_id);
            let user_authz = authz::User(user_id);

            let (current_roles, current_groups) = v2::user_direct_roles(user_authz)
                .zip(v2::user_groups(user_authz))
                .run::<OpenFgaError, _>(&system_authorizer)
                .await?;
            let current_groups = current_groups.into_iter().collect::<HashSet<_>>();
            let roles_to_add = roles.difference(&current_roles).copied().collect();
            let roles_to_remove = current_roles.difference(&roles).copied().collect();

            let new_groups = groups.into_iter().map(authz::Group).collect::<HashSet<_>>();
            let groups_to_add = new_groups
                .difference(&current_groups)
                .copied()
                .collect::<HashSet<_>>();
            let groups_to_remove = current_groups
                .difference(&new_groups)
                .copied()
                .collect::<HashSet<_>>();

            let user_groups: HashSet<Group> =
                Group::retrieve_batch_unchecked(&mut conn, new_groups.iter().map(|group| **group))
                    .await?;

            v2::add_roles(subject, roles_to_add)
                .zip(v2::remove_roles(subject, roles_to_remove))
                .zip(v2::add_groups(user_authz, groups_to_add))
                .zip(v2::remove_groups(user_authz, groups_to_remove))
                .run::<OpenFgaError, _>(&system_authorizer)
                .await?;

            Ok(UserInfo {
                id: user_id,
                name: user.name,
                identities,
                roles,
                groups: user_groups,
            })
        })
        .await?;

    Ok((StatusCode::OK, Json(user_info)))
}

#[derive(Debug, thiserror::Error, ViewError, derive_more::From)]
pub(in crate::views) enum UpdateGroupError {
    #[error(transparent)]
    GroupNotFound(
        #[from]
        #[view_error]
        GroupNotFound,
    ),
    #[error(transparent)]
    #[from(database::DatabaseError, database::DatabasePoolError, models::Error)]
    Database(
        #[from]
        #[view_error]
        DatabaseError,
    ),
    #[error(transparent)]
    OpenFgaError(
        #[from]
        #[view_error]
        OpenFgaError,
    ),
}

#[editoast_derive::route(Role::Admin)]
#[utoipa::path(
    patch,
    path = "",
    tag = "authz",
    params(GroupIdParam),
    request_body(
        content = inline(CreateGroupForm),
        description = "Group to update with its roles",
    ),
    responses((status = 200, description = "Group updated", body = inline(GroupInfo)), UpdateGroupError),
)]
pub(in crate::views) async fn update_group(
    State(AppState {
        db_pool, openfga, ..
    }): State<AppState>,
    Path(GroupIdParam { group_id }): Path<GroupIdParam>,
    Json(CreateGroupForm { name, roles }): Json<CreateGroupForm>,
) -> std::result::Result<Json<GroupInfo>, UpdateGroupError> {
    let conn = db_pool.get().await.map_err(DatabaseError::from)?;
    let group_info = conn
        .transaction::<_, UpdateGroupError, _, _>(async move |mut conn| {
            // Update the existing group in postgres to match the provided input:
            let models::Group { id, name } = models::Group::changeset()
                .name(name)
                .update_or_fail(&mut conn, group_id, || {
                    UpdateGroupError::GroupNotFound(GroupNotFound { group_id })
                })
                .await?;

            // Add the missing roles to the group in OpenFGA and remove its extra roles:
            let system_authorizer = SystemAuthorizer::new_infallible(&openfga);
            let group = authz::Subject::group(id);
            let current_roles = v2::subject_roles(group)
                .run::<OpenFgaError, _>(&system_authorizer)
                .await?
                .into_iter()
                .collect::<HashSet<_>>();
            let roles_to_add = roles.difference(&current_roles).copied().collect();
            let roles_to_remove = current_roles.difference(&roles).copied().collect();
            v2::add_roles(group, roles_to_add)
                .zip(v2::remove_roles(group, roles_to_remove))
                .run::<OpenFgaError, _>(&system_authorizer)
                .await?;

            Ok(GroupInfo { id, name, roles })
        })
        .await?;

    Ok(Json(group_info))
}

#[cfg(test)]
mod tests {
    use authz::ProjectGrant;
    use authz::RollingStockGrant;
    use authz::v2::TestClientExt as _;
    use axum::http::StatusCode;
    use models::Project;
    use pretty_assertions::assert_eq;
    use rstest::rstest;
    use serde_json::json;
    use std::collections::HashSet;

    use super::*;
    #[expect(deprecated, reason = "ViewError migration is ongoing")]
    use crate::error::InternalError;
    use crate::fixtures::create_empty_infra;
    use crate::fixtures::create_fast_rolling_stock;
    use crate::fixtures::create_project;
    use crate::fixtures::create_small_infra;
    use crate::views::test_app;
    use crate::views::test_app::TestApp;
    use crate::views::test_app::TestRequestExt as _;

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn me_privileges() {
        let app = test_app!().build();
        let Infra { id: infra1, .. } = create_empty_infra(&mut app.db_pool().get_ok()).await;
        let Infra { id: infra2, .. } = create_empty_infra(&mut app.db_pool().get_ok()).await;
        let Infra { id: infra3, .. } = create_empty_infra(&mut app.db_pool().get_ok()).await;
        let Infra { id: infra4, .. } = create_empty_infra(&mut app.db_pool().get_ok()).await;
        let Infra {
            id: infra_unused, ..
        } = create_empty_infra(&mut app.db_pool().get_ok()).await;
        let Project { id: project1, .. } =
            create_project(&mut app.db_pool().get_ok(), "project1").await;
        let Project { id: project2, .. } =
            create_project(&mut app.db_pool().get_ok(), "project2").await;
        let Project {
            id: project_unused, ..
        } = create_project(&mut app.db_pool().get_ok(), "project_unused").await;
        let toto = app
            .user("toto", "Toto")
            .with_infra_grant(infra1, InfraGrant::Owner)
            .with_infra_grant(infra2, InfraGrant::Writer)
            .with_infra_grant(infra3, InfraGrant::Reader)
            .with_project_grant(project1, ProjectGrant::Owner)
            .create()
            .await;

        let mut privileges = app
            .post("/authz/me/privileges")
            .by_user(toto.as_ref())
            .json(&json!({
               "infra": [infra1, infra2, infra3, infra4, i64::MAX],
               "project": [project1, project2, i64::MAX],
            }))
            .await
            .assert_status_ok()
            .json::<HashMap<ResourceType, Vec<ResourcePrivileges>>>();
        let mut infra_privileges = privileges
            .remove(&ResourceType::Infra)
            .unwrap()
            .into_iter()
            .map(
                |ResourcePrivileges {
                     resource_id,
                     privileges,
                 }| (resource_id, privileges),
            )
            .collect::<HashMap<_, _>>();
        assert_eq!(
            infra_privileges.remove(&infra1).unwrap(),
            HashSet::from([
                StandardPrivilege::CanRestrictedRead,
                StandardPrivilege::CanShareRestrictedRead,
                StandardPrivilege::CanRead,
                StandardPrivilege::CanShareRead,
                StandardPrivilege::CanWrite,
                StandardPrivilege::CanShareWrite,
                StandardPrivilege::CanDelete,
                StandardPrivilege::CanShareOwnership,
                StandardPrivilege::CanRevoke,
            ])
        );
        assert_eq!(
            infra_privileges.remove(&infra2).unwrap(),
            HashSet::from([
                StandardPrivilege::CanRestrictedRead,
                StandardPrivilege::CanShareRestrictedRead,
                StandardPrivilege::CanRead,
                StandardPrivilege::CanShareRead,
                StandardPrivilege::CanWrite,
                StandardPrivilege::CanShareWrite,
            ])
        );
        assert_eq!(
            infra_privileges.remove(&infra3).unwrap(),
            HashSet::from([
                StandardPrivilege::CanRestrictedRead,
                StandardPrivilege::CanShareRestrictedRead,
                StandardPrivilege::CanRead,
                StandardPrivilege::CanShareRead
            ])
        );
        assert_eq!(infra_privileges.remove(&infra4).unwrap(), HashSet::from([]));
        assert!(!infra_privileges.contains_key(&infra_unused));
        assert!(!infra_privileges.contains_key(&i64::MAX));

        let mut project_privileges = privileges
            .remove(&ResourceType::Project)
            .unwrap()
            .into_iter()
            .map(
                |ResourcePrivileges {
                     resource_id,
                     privileges,
                 }| (resource_id, privileges),
            )
            .collect::<HashMap<_, _>>();
        assert_eq!(
            project_privileges.remove(&project1).unwrap(),
            HashSet::from([StandardPrivilege::HasAccess])
        );
        assert_eq!(
            project_privileges.remove(&project2).unwrap(),
            HashSet::from([])
        );
        assert!(!project_privileges.contains_key(&project_unused));
        assert!(!project_privileges.contains_key(&i64::MAX));
    }

    // TODO: merge with the previous test once test deadlocks are fixed
    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn me_privileges_bis() {
        let app = test_app!().build();
        let Infra { id: infra1, .. } = create_empty_infra(&mut app.db_pool().get_ok()).await;
        let Infra { id: infra2, .. } = create_empty_infra(&mut app.db_pool().get_ok()).await;
        let Infra { id: infra3, .. } = create_empty_infra(&mut app.db_pool().get_ok()).await;
        let Infra { id: infra4, .. } = create_empty_infra(&mut app.db_pool().get_ok()).await;
        let Infra {
            id: infra_unused, ..
        } = create_empty_infra(&mut app.db_pool().get_ok()).await;
        let tata = app
            .user("tata", "Tata")
            .with_infra_grant(infra1, InfraGrant::Reader)
            .with_infra_grant(infra3, InfraGrant::Reader)
            .with_infra_grant(infra4, InfraGrant::Owner)
            .create()
            .await;

        let mut privileges = app
            .post("/authz/me/privileges")
            .by_user(tata.as_ref())
            .json(&json!({
               "infra": [infra1, infra2, infra3, infra4]
            }))
            .await
            .assert_status_ok()
            .json::<HashMap<ResourceType, Vec<ResourcePrivileges>>>()
            .remove(&ResourceType::Infra)
            .unwrap()
            .into_iter()
            .map(
                |ResourcePrivileges {
                     resource_id,
                     privileges,
                 }| (resource_id, privileges),
            )
            .collect::<HashMap<_, _>>();
        assert_eq!(
            privileges.remove(&infra1).unwrap(),
            HashSet::from([
                StandardPrivilege::CanRestrictedRead,
                StandardPrivilege::CanShareRestrictedRead,
                StandardPrivilege::CanRead,
                StandardPrivilege::CanShareRead
            ])
        );
        assert_eq!(privileges.remove(&infra2).unwrap(), HashSet::from([]));
        assert_eq!(
            privileges.remove(&infra3).unwrap(),
            HashSet::from([
                StandardPrivilege::CanRestrictedRead,
                StandardPrivilege::CanShareRestrictedRead,
                StandardPrivilege::CanRead,
                StandardPrivilege::CanShareRead,
            ])
        );
        assert_eq!(
            privileges.remove(&infra4).unwrap(),
            HashSet::from([
                StandardPrivilege::CanRestrictedRead,
                StandardPrivilege::CanShareRestrictedRead,
                StandardPrivilege::CanRead,
                StandardPrivilege::CanShareRead,
                StandardPrivilege::CanWrite,
                StandardPrivilege::CanShareWrite,
                StandardPrivilege::CanDelete,
                StandardPrivilege::CanShareOwnership,
                StandardPrivilege::CanRevoke,
            ])
        );
        assert!(!privileges.contains_key(&infra_unused));
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn me_privileges_skip_authz() {
        let app = test_app!().build();
        let Infra { id: infra, .. } = create_empty_infra(&mut app.db_pool().get_ok()).await;
        let Project { id: project, .. } =
            create_project(&mut app.db_pool().get_ok(), "project").await;
        let mut privileges = app
            .post("/authz/me/privileges")
            .skip_authz()
            .json(&json!({
               "infra": [infra],
               "project": [project]
            }))
            .await
            .assert_status_ok()
            .json::<HashMap<ResourceType, Vec<ResourcePrivileges>>>();
        let mut infra_privileges = privileges
            .remove(&ResourceType::Infra)
            .unwrap()
            .into_iter()
            .map(
                |ResourcePrivileges {
                     resource_id,
                     privileges,
                 }| (resource_id, privileges),
            )
            .collect::<HashMap<_, _>>();
        assert_eq!(
            infra_privileges.remove(&infra).unwrap(),
            HashSet::from([
                StandardPrivilege::CanRestrictedRead,
                StandardPrivilege::CanRead,
                StandardPrivilege::CanShareRead,
                StandardPrivilege::CanWrite,
                StandardPrivilege::CanShareWrite,
                StandardPrivilege::CanDelete,
                StandardPrivilege::CanShareOwnership,
                StandardPrivilege::CanRevoke,
            ])
        );

        let mut project_privileges = privileges
            .remove(&ResourceType::Project)
            .unwrap()
            .into_iter()
            .map(
                |ResourcePrivileges {
                     resource_id,
                     privileges,
                 }| (resource_id, privileges),
            )
            .collect::<HashMap<_, _>>();
        assert_eq!(
            project_privileges.remove(&project).unwrap(),
            HashSet::from([StandardPrivilege::HasAccess])
        )
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn user_me_grants() {
        let app = test_app!().build();
        let db_pool = app.db_pool();
        let infra = create_small_infra(&mut db_pool.get_ok()).await;
        let rs_with_grant = create_fast_rolling_stock(&mut db_pool.get_ok(), "rs_with_grant").await;
        let rs_no_grant = create_fast_rolling_stock(&mut db_pool.get_ok(), "rs_no_grant").await;
        let infra_no_grant = create_small_infra(&mut db_pool.get_ok()).await;
        let project = create_project(&mut db_pool.get_ok(), "project_with_grant").await;
        let project_no_grant = create_project(&mut db_pool.get_ok(), "project_no_grant").await;

        let user = app
            .user("test", "Test")
            .with_roles([Role::OperationalStudies])
            .with_infra_grant(infra.id, InfraGrant::Reader)
            .with_rolling_stock_grant(rs_with_grant.id, RollingStockGrant::Reader)
            .with_project_grant(project.id, ProjectGrant::Owner)
            .create()
            .await;

        // Ask the grant of the user for the resources
        let response: HashMap<ResourceType, Vec<UserResourceGrant>> = app
            .post("/authz/me/grants")
            .by_user(user.as_ref())
            .json(&json!({
                "infra": [infra.id],
                "rolling_stock": [rs_with_grant.id],
                "project": [project.id]
            }))
            .await
            .assert_status_ok()
            .json();

        // Check the direct grants are there
        assert_eq!(
            &response[&ResourceType::Infra],
            &[UserResourceGrant {
                id: infra.id,
                grant: StandardGrant::Reader
            }]
        );
        assert_eq!(
            &response[&ResourceType::RollingStock],
            &[UserResourceGrant {
                id: rs_with_grant.id,
                grant: StandardGrant::Reader
            }]
        );
        assert_eq!(
            &response[&ResourceType::Project],
            &[UserResourceGrant {
                id: project.id,
                grant: StandardGrant::Owner
            }]
        );

        app.group("Group")
            .with_members([&user])
            .with_infra_grant(infra.id, InfraGrant::Writer)
            .with_rolling_stock_grant(rs_with_grant.id, RollingStockGrant::Writer)
            .with_project_grant(project.id, ProjectGrant::Owner)
            .create()
            .await;

        // Ask the grant of the user for the resources again
        let response: HashMap<ResourceType, Vec<UserResourceGrant>> = app
            .post("/authz/me/grants")
            .by_user(user.as_ref())
            .json(&json!({
                "infra": [infra.id, infra_no_grant.id, infra_no_grant.id + 1000],
                "rolling_stock": [rs_with_grant.id, rs_no_grant.id, rs_no_grant.id + 1000],
                "project": [project.id, project_no_grant.id, project_no_grant.id + 1000]
            }))
            .await
            .assert_status_ok()
            .json();

        // Check the inherited grant from the group has overridden by the user's direct grant
        // Unreadable and non-existent resources are filtered out
        assert_eq!(
            &response[&ResourceType::Infra],
            &[UserResourceGrant {
                id: infra.id,
                grant: StandardGrant::Writer
            }]
        );
        assert_eq!(
            &response[&ResourceType::RollingStock],
            &[UserResourceGrant {
                id: rs_with_grant.id,
                grant: StandardGrant::Writer
            }]
        );
        assert_eq!(
            &response[&ResourceType::Project],
            &[UserResourceGrant {
                id: project.id,
                grant: StandardGrant::Owner
            }]
        );
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn authz_me_grants_user_without_grants() {
        let app = test_app!().build();
        let db_pool = app.db_pool();
        let infra = create_small_infra(&mut db_pool.get_ok()).await;
        let rolling_stock = create_fast_rolling_stock(&mut db_pool.get_ok(), "rolling_stock").await;
        let project = create_project(&mut db_pool.get_ok(), "project").await;
        let user_no_grants = app
            .user("user", "User")
            .with_roles([Role::OperationalStudies])
            .create()
            .await;
        let response: HashMap<ResourceType, Vec<UserResourceGrant>> = app
            .post("/authz/me/grants")
            .by_user(user_no_grants.as_ref())
            .json(&json!({
                "infra": [infra.id],
                "rolling_stock": [rolling_stock.id],
                "project": [project.id]
            }))
            .await
            .assert_status_ok()
            .json();
        assert_eq!(response, HashMap::new());
    }

    // TODO rewrite the test and check which users have grants on which resources.
    // Currently the test only checks the number of users with a grant on the resources, which is a
    // weak assertion.
    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn users_grants_for_resource_id_test() {
        let app = test_app!().build();
        let db_pool = app.db_pool();
        let infra = create_small_infra(&mut db_pool.get_ok()).await;
        let rolling_stock = create_fast_rolling_stock(&mut db_pool.get_ok(), "rolling_stock").await;
        let project = create_project(&mut db_pool.get_ok(), "project").await;

        let user = app
            .user("authz", "Authz")
            .with_roles([Role::OperationalStudies])
            .with_infra_grant(infra.id, InfraGrant::Owner)
            .with_rolling_stock_grant(rolling_stock.id, RollingStockGrant::Owner)
            .with_project_grant(project.id, ProjectGrant::Owner)
            .create()
            .await;
        for name in ["ben", "hal", "joe", "luc", "mar"] {
            app.user(name, name)
                .with_roles([Role::OperationalStudies])
                .with_infra_grant(infra.id, InfraGrant::Reader)
                .with_rolling_stock_grant(rolling_stock.id, RollingStockGrant::Reader)
                .create()
                .await;
        }
        // Temporary fix: add a few users so that the number of users with reader grant are not the
        // same for the infra and the rolling stock.
        for name in ["tim", "tom"] {
            app.user(name, name)
                .with_roles([Role::OperationalStudies])
                .with_rolling_stock_grant(rolling_stock.id, RollingStockGrant::Reader)
                .with_project_grant(project.id, ProjectGrant::Owner)
                .create()
                .await;
        }

        for (resource_type, resource_id) in ResourceType::iter().map(|resource_type| {
            let id = match resource_type {
                ResourceType::Infra => infra.id,
                ResourceType::RollingStock => rolling_stock.id,
                ResourceType::Project => project.id,
            };
            (resource_type, id)
        }) {
            let subjects: Vec<SubjectGrant> = app
                .get(&format!("/authz/{}/{}", resource_type, resource_id))
                .by_user(user.as_ref())
                .await
                .assert_status(StatusCode::OK)
                .json();

            assert_eq!(
                subjects.len(),
                match resource_type {
                    ResourceType::Infra => 6,
                    ResourceType::RollingStock => 8,
                    ResourceType::Project => 3,
                }
            );
        }
    }

    #[rstest]
    #[case(ResourceType::Infra)]
    #[case(ResourceType::RollingStock)]
    #[case(ResourceType::Project)]
    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn users_grants_for_missing_resource_returns_not_found(
        #[case] resource_type: ResourceType,
    ) {
        let app = test_app!().build();
        let user = app
            .user("authz", "Authz")
            .with_roles([Role::OperationalStudies])
            .create()
            .await;

        app.get(&format!("/authz/{resource_type}/{}", i64::MAX))
            .by_user(user.as_ref())
            .await
            .assert_status_not_found();
    }

    #[rstest]
    #[case(ResourceType::Infra)]
    #[case(ResourceType::RollingStock)]
    #[case(ResourceType::Project)]
    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn update_grants_for_missing_resource_returns_not_found(
        #[case] resource_type: ResourceType,
    ) {
        let app = test_app!().build();
        let owner = app
            .user("owner", "Owner")
            .with_roles([Role::OperationalStudies])
            .create()
            .await;
        let subject = app.user("subject", "Subject").create().await;

        app.post("/authz/grants")
            .by_user(owner.as_ref())
            .json(&json!({
                "grant": [{
                    "subject_id": subject.id,
                    "resource_type": resource_type,
                    "resource_id": i64::MAX,
                    "grant": StandardGrant::Owner,
                }]
            }))
            .await
            .assert_status_not_found();

        app.post("/authz/grants")
            .by_user(owner.as_ref())
            .json(&json!({
                "revoke": [{
                    "subject_id": subject.id,
                    "resource_type": resource_type,
                    "resource_id": i64::MAX,
                }]
            }))
            .await
            .assert_status_not_found();
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    // When calling the update_grants endpoint and several resources are missing, the error response
    // contains a single missing resource. The one it chooses returns should be deterministic:
    // - The resource types have a priority order. The error will contain in priority:
    //     1. A missing infra.
    //     2. A missing rolling stock.
    //     3. A missing project.
    // - If there are several missing identifiers for the same resource type, the smallest missing
    //   identifier is returned.
    async fn update_grants_reports_missing_resources_deterministically() {
        // project_id < infra_id_smaller < infra_id_larger < rolling_stock_id
        // - When calling the endpoint with those missing identifiers, we expect the error response
        //   to contain infra_id_smaller, i.e. the smallest missing identifier of the highest priority
        //   resource type.
        // - When calling the endpoint with only the missing project and rolling stock identifiers,
        //   we expect the response to contain the missing rolling stock identifier.
        let app = test_app!().build();
        let owner = app
            .user("owner", "Owner")
            .with_roles([Role::OperationalStudies])
            .create()
            .await;
        let subject = app.user("subject", "Subject").create().await;

        let project_id = i64::MAX - 3;
        let infra_id_smaller = i64::MAX - 2;
        let infra_id_larger = i64::MAX - 1;
        let rolling_stock_id = i64::MAX;

        #[expect(deprecated, reason = "ViewError migration is ongoing")]
        let response: InternalError = app
            .post("/authz/grants")
            .by_user(owner.as_ref())
            .json(&json!({
                "grant": [
                    {
                        "subject_id": subject.id,
                        "resource_type": ResourceType::Infra,
                        "resource_id": infra_id_smaller,
                        "grant": StandardGrant::Reader,
                    },
                    {
                        "subject_id": subject.id,
                        "resource_type": ResourceType::Infra,
                        "resource_id": infra_id_larger,
                        "grant": StandardGrant::Reader,
                    },
                    {
                        "subject_id": subject.id,
                        "resource_type": ResourceType::Project,
                        "resource_id": project_id,
                        "grant": StandardGrant::Reader,
                    },
                    {
                        "subject_id": subject.id,
                        "resource_type": ResourceType::RollingStock,
                        "resource_id": rolling_stock_id,
                        "grant": StandardGrant::Reader,
                    },
                ]
            }))
            .await
            .assert_status_not_found()
            .json();

        // Check that:
        // - The infra resource has the highest priority.
        // - The lowest identifier value of a resource type is returned in priority.
        #[expect(deprecated, reason = "ViewError migration is ongoing")]
        let () = assert_eq!(
            response.context["resource_id"],
            serde_json::Value::from(infra_id_smaller)
        );

        #[expect(deprecated, reason = "ViewError migration is ongoing")]
        let response: InternalError = app
            .post("/authz/grants")
            .by_user(owner.as_ref())
            .json(&json!({
                "grant": [
                    {
                        "subject_id": subject.id,
                        "resource_type": ResourceType::Project,
                        "resource_id": project_id,
                        "grant": StandardGrant::Reader,
                    },
                    {
                        "subject_id": subject.id,
                        "resource_type": ResourceType::RollingStock,
                        "resource_id": rolling_stock_id,
                        "grant": StandardGrant::Reader,
                    },
                ]
            }))
            .await
            .assert_status_not_found()
            .json();

        // Check that rolling stocks are prioritized over projects:
        #[expect(deprecated, reason = "ViewError migration is ongoing")]
        let () = assert_eq!(
            response.context["resource_id"],
            serde_json::Value::from(rolling_stock_id)
        );
    }

    // no test case for projects: they only have one grant level so they cannot be superseded or
    // overridden. The only thing to check with them is whether they inherit grants from the
    // projects they belong to.
    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn groups_grants_on_resource() {
        let app = test_app!().build();
        let infra = create_small_infra(&mut app.db_pool().get_ok()).await;
        let rolling_stock = create_fast_rolling_stock(&mut app.db_pool().get_ok(), "rs").await;
        let alice = app
            .user("alice", "Alice")
            .with_rolling_stock_grant(rolling_stock.id, RollingStockGrant::Reader)
            .with_infra_grant(infra.id, InfraGrant::Reader)
            .create()
            .await;
        let bob = app
            .user("bob", "Bob")
            .with_rolling_stock_grant(rolling_stock.id, RollingStockGrant::Owner)
            .with_infra_grant(infra.id, InfraGrant::Owner)
            .create()
            .await;
        let tom = app
            .user("tom", "Tom")
            .with_rolling_stock_grant(rolling_stock.id, RollingStockGrant::Owner)
            .with_infra_grant(infra.id, InfraGrant::Owner)
            .create()
            .await;
        let jerry = app
            .user("jerry", "Jerry")
            .with_rolling_stock_grant(rolling_stock.id, RollingStockGrant::Reader)
            .with_infra_grant(infra.id, InfraGrant::Reader)
            .create()
            .await;
        let snoopy = app
            .user("snoopy", "Snoopy")
            .with_infra_grant(infra.id, InfraGrant::RestrictedReader)
            .with_rolling_stock_grant(rolling_stock.id, RollingStockGrant::RestrictedReader)
            .create()
            .await;
        let alice_and_bob = app
            .group("Alice and Bob")
            .with_members([&alice, &bob])
            .with_rolling_stock_grant(rolling_stock.id, RollingStockGrant::Writer)
            .with_infra_grant(infra.id, InfraGrant::Writer)
            .create()
            .await;
        let tom_and_jerry = app
            .group("Tom and Jerry")
            .with_members([&tom, &jerry])
            .create()
            .await;

        for (resource_type, resource_id) in [
            (ResourceType::Infra, infra.id),
            (ResourceType::RollingStock, rolling_stock.id),
        ] {
            let subjects: Vec<SubjectGrant> = app
                .get(&format!("/authz/{}/{}", resource_type, resource_id))
                .by_user(alice.as_ref())
                .await
                .assert_status(StatusCode::OK)
                .json();
            let grants = subjects
                .into_iter()
                .map(|SubjectGrant { id, grant, .. }| (id, grant))
                .collect::<HashMap<_, _>>();

            assert_eq!(grants.get(&alice.id), Some(&StandardGrant::Writer)); // group grants can supersede direct user grants
            assert_eq!(grants.get(&bob.id), Some(&StandardGrant::Owner)); // but do not override them
            assert_eq!(grants.get(&tom.id), Some(&StandardGrant::Owner)); // direct user grant
            assert_eq!(grants.get(&jerry.id), Some(&StandardGrant::Reader)); // likewise
            assert_eq!(
                grants.get(&snoopy.id),
                Some(&StandardGrant::RestrictedReader)
            ); // likewise
            assert_eq!(grants.get(&alice_and_bob.id), Some(&StandardGrant::Writer)); // group direct grant
            assert_eq!(grants.get(&tom_and_jerry.id), None); // no group grant (not even there in the response)
        }
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn group_grants_on_project() {
        let app = test_app!().build();
        let db_pool = app.db_pool();
        let project_id = create_project(&mut db_pool.get_ok(), "project").await.id;
        let admin = app
            .user("admin", "Admin")
            .with_roles([Role::Admin])
            .create()
            .await;
        let user = app.user("user", "User").create().await;

        // Sanity check, the endpoint should return no grants for the newly created user:
        app.assert_project_grant(project_id, user.id, None).await;

        // Add the user to a group with a direct grant on the project. The endpoint response should
        // now contain a grant on the project for both the user (inherited) and its group (direct):
        let group = app
            .group("Loneliness group")
            .with_members([&user])
            .with_project_grant(project_id, ProjectGrant::Owner)
            .create()
            .await;
        let subjects: Vec<SubjectGrant> = app
            .get(&format!("/authz/{}/{}", ResourceType::Project, project_id))
            .by_user(admin.as_ref())
            .await
            .assert_status(StatusCode::OK)
            .json();
        let grants = subjects
            .into_iter()
            .map(|SubjectGrant { id, grant, .. }| (id, grant))
            .collect::<HashMap<_, _>>();
        assert_eq!(grants.get(&user.id), Some(&StandardGrant::Owner));
        assert_eq!(grants.get(&group.id), Some(&StandardGrant::Owner));
    }

    #[rstest]
    #[case::infra(
        test_app!().build(),
        create_fast_rolling_stock(&mut app.db_pool().get_ok(), "rolling_stock").await.id,
        ResourceType::RollingStock,
        app
            .user("owner", "Owner")
            .with_roles([Role::OperationalStudies])
            .with_rolling_stock_grant(resource_id, RollingStockGrant::Owner)
            .create()
            .await
        )]
    #[case::rolling_stock(
        test_app!().build(),
        create_small_infra(&mut app.db_pool().get_ok()).await.id,
        ResourceType::Infra,
        app
            .user("owner", "Owner")
            .with_roles([Role::OperationalStudies])
            .with_infra_grant(resource_id, InfraGrant::Owner)
            .create()
            .await
        )]
    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn grants_test(
        #[case] app: TestApp,
        #[case] resource_id: i64,
        #[case] resource_type: ResourceType,
        #[case] owner: authz::identity::User,
    ) {
        // This test starts with a user that is the owner of resource.
        // Then it creates a new user and adds it as a writer to the resource.
        // Finally, it removes the new user from the resource.
        let openfga = app.openfga();

        // Create a new user and add it as a writer to the resource with the grant API
        let writer = authz::User::from(app.user("writer", "Writer").create().await);
        app.post("/authz/grants")
            .by_user(owner.as_ref())
            .json(&json!({
                "grant": [
                    {
                        "subject_id": *writer,
                        "resource_type": resource_type,
                        "resource_id": resource_id,
                        "grant": StandardGrant::Writer
                    }
                ]
            }))
            .await
            .assert_status(StatusCode::CREATED);

        // Check that the new user has the good grant
        match resource_type {
            ResourceType::Infra => assert_eq!(
                openfga
                    .infra_direct_grant(authz::Subject::user(writer), authz::Infra(resource_id))
                    .await,
                Some(InfraGrant::Writer)
            ),
            ResourceType::RollingStock => assert_eq!(
                openfga
                    .rolling_stock_direct_grant(
                        authz::Subject::user(writer),
                        authz::RollingStock(resource_id)
                    )
                    .await,
                Some(RollingStockGrant::Writer)
            ),
            ResourceType::Project => (), // Irrelevant test for projects: only one project grant level and their owners cannot revoke grants
        }

        // Remove the user grant from the API
        app.post("/authz/grants")
            .by_user(owner.as_ref())
            .json(&json!({
                "revoke": [
                    {
                        "subject_id": *writer,
                        "resource_type": resource_type,
                        "resource_id": resource_id
                    }
                ]
            }))
            .await
            .assert_status_no_content();

        match resource_type {
            ResourceType::Infra => assert_eq!(
                openfga
                    .infra_direct_grant(authz::Subject::user(writer), authz::Infra(resource_id))
                    .await,
                None
            ),
            ResourceType::RollingStock => assert_eq!(
                openfga
                    .rolling_stock_direct_grant(
                        authz::Subject::user(writer),
                        authz::RollingStock(resource_id)
                    )
                    .await,
                None
            ),
            ResourceType::Project => (), // Owners of a project cannot revoke grants on it
        }
    }

    #[rstest]
    #[case::infra(
        test_app!().build(),
        create_small_infra(&mut app.db_pool().get_ok()).await.id,
        ResourceType::Infra,
        app
            .user("reader", "Reader")
            .with_infra_grant(resource_id, InfraGrant::Reader)
            .create()
            .await,
        app
            .user("writer", "Writer")
            .with_infra_grant(resource_id, InfraGrant::Writer)
            .create()
            .await,
    )]
    #[case::rolling_stock(
        test_app!().build(),
        create_fast_rolling_stock(&mut app.db_pool().get_ok(), "rolling_stock").await.id,
        ResourceType::RollingStock,
        app
            .user("reader", "Reader")
            .with_rolling_stock_grant(resource_id, RollingStockGrant::Reader)
            .create()
            .await,
        app
            .user("writer", "Writer")
            .with_rolling_stock_grant(resource_id, RollingStockGrant::Writer)
            .create()
            .await,
    )]
    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn only_owners_can_revoke_grants(
        #[case] app: TestApp,
        #[case] resource_id: i64,
        #[case] resource_type: ResourceType,
        #[case] reader: authz::identity::User,
        #[case] writer: authz::identity::User,
    ) {
        app.post("/authz/grants")
            .by_user(writer.as_ref())
            .json(&json!({
                "revoke": [
                    {
                        "subject_id": reader.id,
                        "resource_type": resource_type,
                        "resource_id": resource_id
                    },
                ]
            }))
            .await
            .assert_status_forbidden();

        match resource_type {
            ResourceType::Infra => {
                app.assert_infra_grant(resource_id, reader.id, Some(InfraGrant::Reader))
            }
            ResourceType::RollingStock => {
                app.assert_rolling_stock_grant(
                    resource_id,
                    reader.id,
                    Some(RollingStockGrant::Reader),
                )
                .await
            }
            // special case, skipped in this test: owners of a project cannot revoke grants on it
            ResourceType::Project => (),
        }
    }

    #[rstest]
    #[case::infra(
        test_app!().build(),
        create_small_infra(&mut app.db_pool().get_ok()).await.id,
        ResourceType::Infra,
        app
            .user("reader", "Reader")
            .with_infra_grant(resource_id, InfraGrant::Reader)
            .create()
            .await,
    )]
    #[case::rolling_stock(
        test_app!().build(),
        create_fast_rolling_stock(&mut app.db_pool().get_ok(), "rolling_stock").await.id,
        ResourceType::RollingStock,
        app
            .user("reader", "Reader")
            .with_rolling_stock_grant(resource_id, RollingStockGrant::Reader)
            .create()
            .await,
    )]
    #[case::project(
        test_app!().build(),
        create_project(&mut app.db_pool().get_ok(), "project").await.id,
        ResourceType::Project,
        app
            .user("owner", "Owner")
            .with_project_grant(resource_id, ProjectGrant::Owner)
            .create()
            .await,
    )]
    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn admins_can_revoke_grants(
        #[case] app: TestApp,
        #[case] resource_id: i64,
        #[case] resource_type: ResourceType,
        #[case] user: authz::identity::User,
    ) {
        let admin = app
            .user("admin", "Admin")
            .with_roles([Role::Admin])
            .create()
            .await;
        app.post("/authz/grants")
            .by_user(admin.as_ref())
            .json(&json!({
                "revoke": [
                    {
                        "subject_id": user.id,
                        "resource_type": resource_type,
                        "resource_id": resource_id
                    },
                ]
            }))
            .await
            .assert_status_no_content();

        match resource_type {
            ResourceType::Infra => app.assert_infra_grant(resource_id, user.id, None),
            ResourceType::RollingStock => {
                app.assert_rolling_stock_grant(resource_id, user.id, None)
                    .await
            }
            ResourceType::Project => app.assert_project_grant(resource_id, user.id, None).await,
        };
    }

    #[rstest]
    #[case::infra(
        test_app!().build(),
        create_small_infra(&mut app.db_pool().get_ok()).await.id,
        ResourceType::Infra,
        app
            .user("owner", "Owner")
            .with_infra_grant(resource_id, InfraGrant::Owner)
            .create()
            .await,
    )]
    #[case::rolling_stock(
        test_app!().build(),
        create_fast_rolling_stock(&mut app.db_pool().get_ok(), "rolling_stock").await.id,
        ResourceType::RollingStock,
        app
            .user("owner", "Owner")
            .with_rolling_stock_grant(resource_id, RollingStockGrant::Owner)
            .create()
            .await,
    )]
    #[case::project(
        test_app!().build(),
        create_project(&mut app.db_pool().get_ok(), "project").await.id,
        ResourceType::Project,
        app
            .user("owner", "Owner")
            .with_project_grant(resource_id, ProjectGrant::Owner)
            .create()
            .await,
    )]
    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn last_resource_owner_can_be_revoked_by_admin(
        #[case] app: TestApp,
        #[case] resource_id: i64,
        #[case] resource_type: ResourceType,
        #[case] owner: authz::identity::User,
    ) {
        let admin = app
            .user("admin", "Admin")
            .with_roles([Role::Admin])
            .create()
            .await;
        app.post("/authz/grants")
            .by_user(admin.as_ref())
            .json(&json!({
                "revoke": [
                    {
                        "subject_id": owner.id,
                        "resource_type": resource_type,
                        "resource_id": resource_id
                    },
                ]
            }))
            .await
            .assert_status_no_content();

        match resource_type {
            ResourceType::Infra => app.assert_infra_grant(resource_id, owner.id, None),
            ResourceType::RollingStock => {
                app.assert_rolling_stock_grant(resource_id, owner.id, None)
                    .await
            }
            ResourceType::Project => app.assert_project_grant(resource_id, owner.id, None).await,
        };
    }

    #[rstest]
    #[case::infra(
        test_app!().build(),
        create_small_infra(&mut app.db_pool().get_ok()).await.id,
        ResourceType::Infra,
        app
            .user("alice", "Alice")
            .with_infra_grant(resource_id, InfraGrant::Owner)
            .create()
            .await,
        app
            .user("bob", "Bob")
            .with_infra_grant(resource_id, InfraGrant::Owner)
            .create()
            .await,
    )]
    #[case::rolling_stock(
        test_app!().build(),
        create_fast_rolling_stock(&mut app.db_pool().get_ok(), "rolling_stock").await.id,
        ResourceType::RollingStock,
        app
            .user("alice", "Alice")
            .with_rolling_stock_grant(resource_id, RollingStockGrant::Owner)
            .create()
            .await,
        app
            .user("bob", "Bob")
            .with_rolling_stock_grant(resource_id, RollingStockGrant::Owner)
            .create()
            .await,
    )]
    #[case::project(
        test_app!().build(),
        create_project(&mut app.db_pool().get_ok(), "project").await.id,
        ResourceType::Project,
        app
            .user("alice", "Alice")
            .with_project_grant(resource_id, ProjectGrant::Owner)
            .create()
            .await,
        app
            .user("bob", "Bob")
            .with_project_grant(resource_id, ProjectGrant::Owner)
            .create()
            .await,
    )]
    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn owner_can_revoke_another_resource_owner(
        #[case] app: TestApp,
        #[case] resource_id: i64,
        #[case] resource_type: ResourceType,
        #[case] alice: authz::identity::User,
        #[case] bob: authz::identity::User,
    ) {
        app.post("/authz/grants")
            .by_user(alice.as_ref())
            .json(&json!({
                "revoke": [
                    {
                        "subject_id": bob.id,
                        "resource_type": resource_type,
                        "resource_id": resource_id
                    }
                ]
            }))
            .await
            .assert_status_success();

        match resource_type {
            ResourceType::Infra => app.assert_infra_grant(resource_id, bob.id, None),
            ResourceType::RollingStock => {
                app.assert_rolling_stock_grant(resource_id, bob.id, None)
                    .await
            }
            ResourceType::Project => app.assert_project_grant(resource_id, bob.id, None).await,
        };
    }

    #[rstest]
    #[case::infra(
        test_app!().build(),
        create_small_infra(&mut app.db_pool().get_ok()).await.id,
        ResourceType::Infra,
        app
            .user("owner", "Owner")
            .with_infra_grant(resource_id, InfraGrant::Owner)
            .create()
            .await
    )]
    #[case::rolling_stock(
        test_app!().build(),
        create_fast_rolling_stock(&mut app.db_pool().get_ok(), "rolling_stock").await.id,
        ResourceType::RollingStock,
        app
            .user("owner", "Owner")
            .with_rolling_stock_grant(resource_id, RollingStockGrant::Owner)
            .create()
            .await
    )]
    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn admin_can_demote_last_resource_owner(
        #[case] app: TestApp,
        #[case] resource_id: i64,
        #[case] resource_type: ResourceType,
        #[case] owner: authz::identity::User,
    ) {
        let admin = app
            .user("admin", "Admin")
            .with_roles([Role::Admin])
            .create()
            .await;

        app.post("/authz/grants")
            .json(&json!({
                "grant": [{
                    "subject_id": owner.id,
                    "resource_type": resource_type,
                    "resource_id": resource_id,
                    "grant": StandardGrant::Writer
                }]
            }))
            .by_user(admin.as_ref())
            .await
            .assert_status(StatusCode::CREATED);
        match resource_type {
            ResourceType::Infra => {
                app.assert_infra_grant(resource_id, owner.id, Some(InfraGrant::Writer));
            }
            ResourceType::RollingStock => {
                app.assert_rolling_stock_grant(
                    resource_id,
                    owner.id,
                    Some(RollingStockGrant::Writer),
                )
                .await;
            }
            // The test is irrelevant for projects as they only have one grant level
            // So the demotion cannot arise (the revocation can)
            ResourceType::Project => (),
        }
    }

    #[rstest]
    #[case::infra(
        test_app!().build(),
        create_small_infra(&mut app.db_pool().get_ok()).await.id,
        ResourceType::Infra,
        app
            .user("alice", "Alice")
            .with_infra_grant(resource_id, InfraGrant::Owner)
            .create()
            .await,
        app
            .user("bob", "Bob")
            .with_infra_grant(resource_id, InfraGrant::Reader)
            .create()
            .await
    )]
    #[case::rolling_stock(
        test_app!().build(),
        create_fast_rolling_stock(&mut app.db_pool().get_ok(), "rolling_stock").await.id,
        ResourceType::RollingStock,
        app
            .user("alice", "Alice")
            .with_rolling_stock_grant(resource_id, RollingStockGrant::Owner)
            .create()
            .await,
        app
            .user("bob", "Bob")
            .with_rolling_stock_grant(resource_id, RollingStockGrant::Reader)
            .create()
            .await
    )]
    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn admin_can_promote_and_demote_anyone_resource_grant(
        #[case] app: TestApp,
        #[case] resource_id: i64,
        #[case] resource_type: ResourceType,
        #[case] alice: authz::identity::User,
        #[case] bob: authz::identity::User,
    ) {
        let admin = app
            .user("admin", "Admin")
            .with_roles([Role::Admin])
            .create()
            .await;

        app.post("/authz/grants")
            .json(&json!({
                "grant": [{
                    "subject_id": bob.id,
                    "resource_type": resource_type,
                    "resource_id": resource_id,
                    "grant": StandardGrant::Owner
                }]
            }))
            .by_user(admin.as_ref())
            .await
            .assert_status(StatusCode::CREATED);
        match resource_type {
            ResourceType::Infra => {
                app.assert_infra_grant(resource_id, bob.id, Some(InfraGrant::Owner))
            }
            ResourceType::RollingStock => {
                app.assert_rolling_stock_grant(resource_id, bob.id, Some(RollingStockGrant::Owner))
                    .await
            }
            // The test is irrelevant for projects as they only have one grant level
            ResourceType::Project => (),
        }

        app.post("/authz/grants")
            .by_user(admin.as_ref())
            .json(&json!({
                "grant": [{
                    "subject_id": bob.id,
                    "resource_type": resource_type,
                    "resource_id": resource_id,
                    "grant": StandardGrant::Writer
                }]
            }))
            .await
            .assert_status(StatusCode::CREATED);
        match resource_type {
            ResourceType::Infra => {
                app.assert_infra_grant(resource_id, alice.id, Some(InfraGrant::Owner));
                app.assert_infra_grant(resource_id, bob.id, Some(InfraGrant::Writer));
            }
            ResourceType::RollingStock => {
                app.assert_rolling_stock_grant(
                    resource_id,
                    alice.id,
                    Some(RollingStockGrant::Owner),
                )
                .await;
                app.assert_rolling_stock_grant(
                    resource_id,
                    bob.id,
                    Some(RollingStockGrant::Writer),
                )
                .await;
            }
            ResourceType::Project => (),
        }
    }

    #[rstest]
    #[case::infra(
        test_app!().build(),
        create_small_infra(&mut app.db_pool().get_ok()).await.id,
        ResourceType::Infra,
        app
            .user("owner", "Owner")
            .with_infra_grant(resource_id, InfraGrant::Owner)
            .create()
            .await
    )]
    #[case::rolling_stock(
        test_app!().build(),
        create_fast_rolling_stock(&mut app.db_pool().get_ok(), "rolling_stock").await.id,
        ResourceType::RollingStock,
        app
            .user("owner", "Owner")
            .with_rolling_stock_grant(resource_id, RollingStockGrant::Owner)
            .create()
            .await
    )]
    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn last_owner_cannot_demote_itself(
        #[case] app: TestApp,
        #[case] resource_id: i64,
        #[case] resource_type: ResourceType,
        #[case] owner: authz::identity::User,
    ) {
        app.post("/authz/grants")
            .json(&json!({
                "grant": [{
                    "subject_id": owner.id,
                    "resource_type": resource_type,
                    "resource_id": resource_id,
                    "grant": StandardGrant::Writer
                }]
            }))
            .by_user(owner.as_ref())
            .await
            .assert_status_forbidden();
        match resource_type {
            ResourceType::Infra => {
                app.assert_infra_grant(resource_id, owner.id, Some(InfraGrant::Owner))
            }
            ResourceType::RollingStock => {
                app.assert_rolling_stock_grant(
                    resource_id,
                    owner.id,
                    Some(RollingStockGrant::Owner),
                )
                .await
            }
            ResourceType::Project => {
                // The test is not relevant for projects: project owners should not be able to
                // demote anyone anyway (including themselves).
                unreachable!("This test should not check the project resource");
            }
        }
    }

    #[rstest]
    #[case::infra(
        test_app!().build(),
        create_small_infra(&mut app.db_pool().get_ok()).await.id,
        ResourceType::Infra,
        app
            .user("tom", "Tom")
            .with_infra_grant(resource_id, InfraGrant::Owner)
            .create()
            .await
    )]
    #[case::rolling_stock(
        test_app!().build(),
        create_fast_rolling_stock(&mut app.db_pool().get_ok(), "rolling_stock").await.id,
        ResourceType::RollingStock,
        app
            .user("tom", "Tom")
            .with_rolling_stock_grant(resource_id, RollingStockGrant::Owner)
            .create()
            .await,
    )]
    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn owner_cannot_demote_last_owner(
        #[case] app: TestApp,
        #[case] resource_id: i64,
        #[case] resource_type: ResourceType,
        #[case] tom: authz::identity::User,
    ) {
        app.post("/authz/grants")
            .json(&json!({
                "grant": [{
                    "subject_id": tom.id,
                    "resource_type": resource_type,
                    "resource_id": resource_id,
                    "grant": StandardGrant::Writer
                }]
            }))
            .by_user(tom.as_ref())
            .await
            .assert_status_forbidden();
        match resource_type {
            ResourceType::Infra => {
                app.assert_infra_grant(resource_id, tom.id, Some(InfraGrant::Owner))
            }
            ResourceType::RollingStock => {
                app.assert_rolling_stock_grant(resource_id, tom.id, Some(RollingStockGrant::Owner))
                    .await
            }
            // Owners cannot demote anyone anyway, tested separately
            ResourceType::Project => (),
        }
    }

    #[rstest]
    #[case::infra(
        test_app!().build(),
        create_small_infra(&mut app.db_pool().get_ok()).await.id,
        ResourceType::Infra,
        app
            .user("owner", "Owner")
            .with_infra_grant(resource_id, InfraGrant::Owner)
            .create()
            .await,
        app
            .user("target", "Target")
            .with_infra_grant(resource_id, InfraGrant::Reader)
            .create()
            .await,
    )]
    #[case::rolling_stock(
        test_app!().build(),
        create_fast_rolling_stock(&mut app.db_pool().get_ok(), "rolling_stock").await.id,
        ResourceType::RollingStock,
        app
            .user("owner", "Owner")
            .with_rolling_stock_grant(resource_id, RollingStockGrant::Owner)
            .create()
            .await,
        app
            .user("target", "Target")
            .with_rolling_stock_grant(resource_id, RollingStockGrant::Reader)
            .create()
            .await,
    )]
    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    // Note: this test is irrelevant to projects as their owners cannot demote anyone
    async fn owner_can_promote_and_demote_anyone_infra_grant(
        #[case] app: TestApp,
        #[case] resource_id: i64,
        #[case] resource_type: ResourceType,
        #[case] owner: authz::identity::User,
        #[case] target: authz::identity::User,
    ) {
        app.post("/authz/grants")
            .json(&json!({
                "grant": [{
                    "subject_id": target.id,
                    "resource_type": resource_type,
                    "resource_id": resource_id,
                    "grant": StandardGrant::Writer
                }]
            }))
            .by_user(owner.as_ref())
            .await
            .assert_status(StatusCode::CREATED);
        match resource_type {
            ResourceType::Infra => {
                app.assert_infra_grant(resource_id, target.id, Some(InfraGrant::Writer));
            }
            ResourceType::RollingStock => {
                app.assert_rolling_stock_grant(
                    resource_id,
                    target.id,
                    Some(RollingStockGrant::Writer),
                )
                .await;
            }
            ResourceType::Project => (),
        }

        app.post("/authz/grants")
            .json(&json!({
                "grant": [{
                    "subject_id": target.id,
                    "resource_type": resource_type,
                    "resource_id": resource_id,
                    "grant": StandardGrant::Reader
                }]
            }))
            .by_user(owner.as_ref())
            .await
            .assert_status(StatusCode::CREATED);
        match resource_type {
            ResourceType::Infra => {
                app.assert_infra_grant(resource_id, target.id, Some(InfraGrant::Reader));
            }
            ResourceType::RollingStock => {
                app.assert_rolling_stock_grant(
                    resource_id,
                    target.id,
                    Some(RollingStockGrant::Reader),
                )
                .await
            }
            ResourceType::Project => (),
        }
    }

    #[rstest]
    #[case::infra(
        test_app!().build(),
        create_small_infra(&mut app.db_pool().get_ok()).await.id,
        ResourceType::Infra,
        app
            .user("writer", "Writer")
            .with_infra_grant(resource_id, InfraGrant::Writer)
            .create()
            .await
    )]
    #[case::rolling_stock(
        test_app!().build(),
        create_fast_rolling_stock(&mut app.db_pool().get_ok(), "rolling_stock").await.id,
        ResourceType::RollingStock,
        app
            .user("writer", "Writer")
            .with_rolling_stock_grant(resource_id, RollingStockGrant::Writer)
            .create()
            .await
    )]
    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn writer_cannot_demote_self_resource_grant(
        #[case] app: TestApp,
        #[case] resource_id: i64,
        #[case] resource_type: ResourceType,
        #[case] writer: authz::identity::User,
    ) {
        app.post("/authz/grants")
            .json(&json!({
                "grant": [{
                    "subject_id": writer.id,
                    "resource_type": resource_type,
                    "resource_id": resource_id,
                    "grant": StandardGrant::Reader
                }]
            }))
            .by_user(writer.as_ref())
            .await
            .assert_status_forbidden();
        match resource_type {
            ResourceType::Infra => {
                app.assert_infra_grant(resource_id, writer.id, Some(InfraGrant::Writer));
            }
            ResourceType::RollingStock => {
                app.assert_rolling_stock_grant(
                    resource_id,
                    writer.id,
                    Some(RollingStockGrant::Writer),
                )
                .await;
            }
            ResourceType::Project => (), // Project owners cannot demote anyone anyway, tested separately
        }
    }

    #[rstest]
    #[case::infra(
        test_app!().build(),
        create_small_infra(&mut app.db_pool().get_ok()).await.id,
        ResourceType::Infra,
        app
            .user("writer", "Writer")
            .with_infra_grant(resource_id, InfraGrant::Writer)
            .create()
            .await
    )]
    #[case::rolling_stock(
        test_app!().build(),
        create_fast_rolling_stock(&mut app.db_pool().get_ok(), "rolling_stock").await.id,
        ResourceType::RollingStock,
        app
            .user("writer", "Writer")
            .with_rolling_stock_grant(resource_id, RollingStockGrant::Writer)
            .create()
            .await
    )]
    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn writer_cannot_promote_self_resource_grant(
        #[case] app: TestApp,
        #[case] resource_id: i64,
        #[case] resource_type: ResourceType,
        #[case] writer: authz::identity::User,
    ) {
        app.post("/authz/grants")
            .json(&json!({
                "grant": [{
                    "subject_id": writer.id,
                    "resource_type": resource_type,
                    "resource_id": resource_id,
                    "grant": StandardGrant::Owner
                }]
            }))
            .by_user(writer.as_ref())
            .await
            .assert_status_forbidden();
        match resource_type {
            ResourceType::Infra => {
                app.assert_infra_grant(resource_id, writer.id, Some(InfraGrant::Writer));
            }
            ResourceType::RollingStock => {
                app.assert_rolling_stock_grant(
                    resource_id,
                    writer.id,
                    Some(RollingStockGrant::Writer),
                )
                .await;
            }
            ResourceType::Project => (), // Projects have only one grant level, there is no promotion
        }
    }

    #[rstest]
    #[case::infra(
        test_app!().build(),
        create_small_infra(&mut app.db_pool().get_ok()).await.id,
        ResourceType::Infra,
        app
            .user("writer", "Writer")
            .with_infra_grant(resource_id, InfraGrant::Writer)
            .create()
            .await,
        app
            .user("reader", "Reader")
            .with_infra_grant(resource_id, InfraGrant::Reader)
            .create()
            .await
    )]
    #[case::rolling_stock(
        test_app!().build(),
        create_fast_rolling_stock(&mut app.db_pool().get_ok(), "rolling_stock").await.id,
        ResourceType::RollingStock,
        app
            .user("writer", "Writer")
            .with_rolling_stock_grant(resource_id, RollingStockGrant::Writer)
            .create()
            .await,
        app
            .user("reader", "Reader")
            .with_rolling_stock_grant(resource_id, RollingStockGrant::Reader)
            .create()
            .await
    )]
    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn writer_can_promote_another_subject_up_to_writer_infra_grant(
        #[case] app: TestApp,
        #[case] resource_id: i64,
        #[case] resource_type: ResourceType,
        #[case] writer: authz::identity::User,
        #[case] reader: authz::identity::User,
    ) {
        app.post("/authz/grants")
            .json(&json!({
                "grant": [{
                    "subject_id": reader.id,
                    "resource_type": resource_type,
                    "resource_id": resource_id,
                    "grant": StandardGrant::Writer
                }]
            }))
            .by_user(writer.as_ref())
            .await
            .assert_status(StatusCode::CREATED);
        match resource_type {
            ResourceType::Infra => {
                app.assert_infra_grant(resource_id, reader.id, Some(InfraGrant::Writer));
            }
            ResourceType::RollingStock => {
                app.assert_rolling_stock_grant(
                    resource_id,
                    reader.id,
                    Some(RollingStockGrant::Writer),
                )
                .await;
            }
            ResourceType::Project => (), // Project resources have no writers, only owners
        }
    }

    #[rstest]
    #[case::infra(
        test_app!().build(),
        create_small_infra(&mut app.db_pool().get_ok()).await.id,
        ResourceType::Infra,
        app
            .user("writer", "Writer")
            .with_infra_grant(resource_id, InfraGrant::Writer)
            .create()
            .await,
        app
            .user("reader", "Reader")
            .with_infra_grant(resource_id, InfraGrant::Reader)
            .create()
            .await
    )]
    #[case::rolling_stock(
        test_app!().build(),
        create_fast_rolling_stock(&mut app.db_pool().get_ok(), "rolling_stock").await.id,
        ResourceType::RollingStock,
        app
            .user("writer", "Writer")
            .with_rolling_stock_grant(resource_id, RollingStockGrant::Writer)
            .create()
            .await,
        app
            .user("reader", "Reader")
            .with_rolling_stock_grant(resource_id, RollingStockGrant::Reader)
            .create()
            .await
    )]
    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn writer_cannot_promote_above_writer_rolling_stock_grant(
        #[case] app: TestApp,
        #[case] resource_id: i64,
        #[case] resource_type: ResourceType,
        #[case] writer: authz::identity::User,
        #[case] reader: authz::identity::User,
    ) {
        app.post("/authz/grants")
            .json(&json!({
                "grant": [{
                    "subject_id": reader.id,
                    "resource_type": resource_type,
                    "resource_id": resource_id,
                    "grant": StandardGrant::Owner
                }]
            }))
            .by_user(writer.as_ref())
            .await
            .assert_status_forbidden();
        match resource_type {
            ResourceType::Infra => {
                app.assert_infra_grant(resource_id, reader.id, Some(InfraGrant::Reader));
            }
            ResourceType::RollingStock => {
                app.assert_rolling_stock_grant(
                    resource_id,
                    reader.id,
                    Some(RollingStockGrant::Reader),
                )
                .await;
            }
            ResourceType::Project => (), // Projects have one grant level, no promotion possible for them
        }
    }

    #[rstest]
    #[case::infra(
        test_app!().build(),
        create_small_infra(&mut app.db_pool().get_ok()).await.id,
        ResourceType::Infra,
        app
            .user("writer", "Writer")
            .with_infra_grant(resource_id, InfraGrant::Writer)
            .create()
            .await,
        app
            .user("equal", "Equal")
            .with_infra_grant(resource_id, InfraGrant::Writer)
            .create()
            .await,
        app
            .user("higher", "Higher")
            .with_infra_grant(resource_id, InfraGrant::Owner)
            .create()
            .await
    )]
    #[case::rolling_stock(
        test_app!().build(),
        create_fast_rolling_stock(&mut app.db_pool().get_ok(), "rolling_stock").await.id,
        ResourceType::RollingStock,
        app
            .user("writer", "Writer")
            .with_rolling_stock_grant(resource_id, RollingStockGrant::Writer)
            .create()
            .await,
        app
            .user("equal", "Equal")
            .with_rolling_stock_grant(resource_id, RollingStockGrant::Writer)
            .create()
            .await,
        app
            .user("higher", "Higher")
            .with_rolling_stock_grant(resource_id, RollingStockGrant::Owner)
            .create()
            .await
    )]
    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn writer_cannot_demote_equal_or_higher_infra_grant_target(
        #[case] app: TestApp,
        #[case] resource_id: i64,
        #[case] resource_type: ResourceType,
        #[case] writer: authz::identity::User,
        #[case] equal: authz::identity::User,
        #[case] higher: authz::identity::User,
    ) {
        app.post("/authz/grants")
            .json(&json!({
                "grant": [{
                    "subject_id": equal.id,
                    "resource_type": resource_type,
                    "resource_id": resource_id,
                    "grant": StandardGrant::Reader
                }]
            }))
            .by_user(writer.as_ref())
            .await
            .assert_status_forbidden();
        app.post("/authz/grants")
            .json(&json!({
                "grant": [{
                    "subject_id": higher.id,
                    "resource_type": resource_type,
                    "resource_id": resource_id,
                    "grant": StandardGrant::Writer
                }]
            }))
            .by_user(writer.as_ref())
            .await
            .assert_status_forbidden();

        match resource_type {
            ResourceType::Infra => {
                app.assert_infra_grant(resource_id, writer.id, Some(InfraGrant::Writer));
                app.assert_infra_grant(resource_id, equal.id, Some(InfraGrant::Writer));
                app.assert_infra_grant(resource_id, higher.id, Some(InfraGrant::Owner));
            }
            ResourceType::RollingStock => {
                app.assert_rolling_stock_grant(
                    resource_id,
                    writer.id,
                    Some(RollingStockGrant::Writer),
                )
                .await;
                app.assert_rolling_stock_grant(
                    resource_id,
                    equal.id,
                    Some(RollingStockGrant::Writer),
                )
                .await;
                app.assert_rolling_stock_grant(
                    resource_id,
                    higher.id,
                    Some(RollingStockGrant::Owner),
                )
                .await;
            }
            ResourceType::Project => (), // Projects have only one grant level, no demotion is possible
        }
    }

    #[rstest]
    #[case::infra(
        test_app!().build(),
        create_small_infra(&mut app.db_pool().get_ok()).await.id,
        ResourceType::Infra,
        app
            .user("alice", "Alice")
            .with_infra_grant(resource_id, InfraGrant::Owner)
            .create()
            .await,
    )]
    #[case::rolling_stock(
        test_app!().build(),
        create_fast_rolling_stock(&mut app.db_pool().get_ok(), "rolling_stock").await.id,
        ResourceType::RollingStock,
        app
            .user("alice", "Alice")
            .with_rolling_stock_grant(resource_id, RollingStockGrant::Owner)
            .create()
            .await,
    )]
    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    // TODO split that test into smaller tests checking respectively that:
    // - Admins can give grants to groups.
    // - Admins can revoke grants to groups.
    // - A user correctly inherits the grants coming from its groups.
    // - Removing a grant on a group doesn't remove the direct grants its members might have on the
    //   resource (?).
    async fn admin_can_give_grants_to_groups(
        #[case] app: TestApp,
        #[case] resource_id: i64,
        #[case] resource_type: ResourceType,
        #[case] alice: authz::identity::User,
    ) {
        let openfga = app.openfga();
        let admin = app
            .user("admin", "Admin")
            .with_roles([Role::Admin])
            .create()
            .await;
        let bob = app.user("bob", "Bob").create().await;
        let alice_and_bob = app
            .group("Alice and Bob")
            .with_members([&alice, &bob])
            .create()
            .await;
        let alice_info = alice.clone();
        let alice = authz::User::from(alice);
        let bob = authz::User::from(bob);
        let alice_and_bob = authz::Group::from(alice_and_bob);

        app.post("/authz/grants")
            .by_user(admin.as_ref())
            .json(&json!({
                "grant": [
                    {
                        "subject_id": *alice_and_bob,
                        "resource_type": resource_type,
                        "resource_id": resource_id,
                        "grant": StandardGrant::Writer
                    },
                    {
                        "subject_id": *bob,
                        "resource_type": resource_type,
                        "resource_id": resource_id,
                        "grant": StandardGrant::Reader
                    }
                ]
            }))
            .await
            .assert_status(StatusCode::CREATED);

        match resource_type {
            ResourceType::Infra => {
                let infra = authz::Infra(resource_id);
                assert_eq!(
                    openfga.infra_direct_grant(alice, infra).await,
                    Some(InfraGrant::Owner)
                ); // still owner
                assert_eq!(
                    openfga.infra_direct_grant(alice_and_bob, infra).await,
                    Some(InfraGrant::Writer)
                ); // direct group grant
                assert_eq!(
                    openfga.infra_direct_grant(bob, infra).await,
                    Some(InfraGrant::Reader)
                ); // direct user grant
                app.assert_infra_grant(resource_id, *bob, Some(InfraGrant::Writer)); // inherited group grant
                app.assert_infra_grant(resource_id, *alice, Some(InfraGrant::Owner)); // inherited group grant superseded by direct user grant
            }
            ResourceType::RollingStock => {
                let rolling_stock = authz::RollingStock(resource_id);
                assert_eq!(
                    openfga
                        .rolling_stock_direct_grant(authz::Subject::user(alice), rolling_stock)
                        .await,
                    Some(RollingStockGrant::Owner)
                ); // still owner
                assert_eq!(
                    openfga
                        .rolling_stock_direct_grant(
                            authz::Subject::group(alice_and_bob),
                            rolling_stock
                        )
                        .await,
                    Some(RollingStockGrant::Writer)
                ); // direct group grant
                assert_eq!(
                    openfga
                        .rolling_stock_direct_grant(authz::Subject::user(bob), rolling_stock)
                        .await,
                    Some(RollingStockGrant::Reader)
                ); // direct user grant
                app.assert_rolling_stock_grant(resource_id, *bob, Some(RollingStockGrant::Writer))
                    .await; // inherited group grant
                app.assert_rolling_stock_grant(resource_id, *alice, Some(RollingStockGrant::Owner))
                    .await; // inherited group grant superseded by direct user grant
            }
            ResourceType::Project => (), // Projects have only one grant, no writer or reader
        }

        app.post("/authz/grants")
            .by_user(alice_info.as_ref())
            .json(&json!({
                "revoke": [
                    {
                        "subject_id": *alice_and_bob,
                        "resource_type": resource_type,
                        "resource_id": resource_id
                    }
                ]
            }))
            .await
            .assert_status_no_content();

        match resource_type {
            ResourceType::Infra => {
                let infra = authz::Infra(resource_id);
                assert_eq!(openfga.infra_direct_grant(alice_and_bob, infra).await, None); // group grant removed
                assert_eq!(
                    openfga.infra_direct_grant(bob, infra).await,
                    Some(InfraGrant::Reader)
                ); // bob's direct grant is still there
            }
            ResourceType::RollingStock => {
                let rolling_stock = authz::RollingStock(resource_id);
                assert_eq!(
                    openfga
                        .rolling_stock_direct_grant(
                            authz::Subject::group(alice_and_bob),
                            rolling_stock
                        )
                        .await,
                    None
                ); // group grant removed
                assert_eq!(
                    openfga
                        .rolling_stock_direct_grant(authz::Subject::user(bob), rolling_stock)
                        .await,
                    Some(RollingStockGrant::Reader)
                ); // bob's direct grant is still there
            }
            ResourceType::Project => (), // projects have only one grant level and no writers
        }
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn admin_can_give_project_grants_to_groups() {
        let app = test_app!().build();
        let openfga = app.openfga();

        let project_id = create_project(&mut app.db_pool().get_ok(), "project")
            .await
            .id;

        let admin = app
            .user("admin", "Admin")
            .with_roles([Role::Admin])
            .create()
            .await;
        let alice_info = app
            .user("alice", "Alice")
            .with_project_grant(project_id, ProjectGrant::Owner)
            .create()
            .await;
        let bob = app.user("bob", "Bob").create().await;
        let alice_and_bob = app
            .group("Alice and Bob")
            .with_members([&alice_info, &bob])
            .create()
            .await;

        let alice = authz::Subject::user(alice_info.id);
        let bob = authz::Subject::user(bob.id);
        let alice_and_bob = authz::Subject::group(alice_and_bob.id);

        app.post("/authz/grants")
            .by_user(admin.as_ref())
            .json(&json!({
                "grant": [
                    {
                        "subject_id": alice_and_bob.id(),
                        "resource_type": ResourceType::Project,
                        "resource_id": project_id,
                        "grant": StandardGrant::Owner
                    },
                ]
            }))
            .await
            .assert_status(StatusCode::CREATED);

        let project = authz::Project(project_id);
        assert_eq!(
            openfga.project_direct_grant(alice, project).await,
            Some(ProjectGrant::Owner)
        );
        assert_eq!(openfga.project_direct_grant(bob, project).await, None);
        assert_eq!(
            openfga.project_direct_grant(alice_and_bob, project).await,
            Some(ProjectGrant::Owner)
        );
        app.assert_project_grant(project_id, alice.id(), Some(ProjectGrant::Owner))
            .await;
        app.assert_project_grant(project_id, bob.id(), Some(ProjectGrant::Owner))
            .await;

        app.post("/authz/grants")
            .by_user(admin.as_ref())
            .json(&json!({
                "revoke": [
                    {
                        "subject_id": alice_and_bob.id(),
                        "resource_type": ResourceType::Project,
                        "resource_id": project_id
                    }
                ]
            }))
            .await
            .assert_status_no_content();

        assert_eq!(
            openfga.project_direct_grant(alice_and_bob, project).await,
            None
        );
        assert_eq!(
            openfga.project_direct_grant(alice, project).await,
            Some(ProjectGrant::Owner)
        );
    }

    #[rstest]
    #[case::infra(
        test_app!().build(),
        create_small_infra(&mut app.db_pool().get_ok()).await.id,
        ResourceType::Infra,
        app
            .user("owner", "Owner")
            .with_infra_grant(resource_id, InfraGrant::Owner)
            .create()
            .await,
    )]
    #[case::rolling_stock(
        test_app!().build(),
        create_fast_rolling_stock(&mut app.db_pool().get_ok(), "rolling_stock").await.id,
        ResourceType::RollingStock,
        app
            .user("owner", "Owner")
            .with_rolling_stock_grant(resource_id, RollingStockGrant::Owner)
            .create()
            .await,
    )]
    #[case::project(
        test_app!().build(),
        create_project(&mut app.db_pool().get_ok(), "project").await.id,
        ResourceType::Project,
        app
            .user("owner", "Owner")
            .with_project_grant(resource_id, ProjectGrant::Owner)
            .create()
            .await,
    )]
    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn user_allowed_to_give_groups_grant(
        #[case] app: TestApp,
        #[case] resource_id: i64,
        #[case] resource_type: ResourceType,
        #[case] owner: authz::identity::User,
    ) {
        let bob = app.user("bob", "Bob").create().await;
        let group = app.group("Group").with_members([&bob]).create().await;

        app.post("/authz/grants")
            .by_user(owner.as_ref())
            .json(&json!({
                "grant": [
                    {
                        "subject_id": group.id,
                        "resource_type": resource_type,
                        "resource_id": resource_id,
                        "grant": StandardGrant::Owner
                    }
                ]
            }))
            .await
            .assert_status_success();

        match resource_type {
            ResourceType::Infra => {
                app.assert_infra_grant(resource_id, bob.id, Some(InfraGrant::Owner));
                app.assert_infra_grant(resource_id, group.id, Some(InfraGrant::Owner));
            }
            ResourceType::RollingStock => {
                app.assert_rolling_stock_grant(resource_id, bob.id, Some(RollingStockGrant::Owner))
                    .await;
                app.assert_rolling_stock_grant(
                    resource_id,
                    group.id,
                    Some(RollingStockGrant::Owner),
                )
                .await;
            }
            ResourceType::Project => {
                app.assert_project_grant(resource_id, bob.id, Some(ProjectGrant::Owner))
                    .await;
                app.assert_project_grant(resource_id, group.id, Some(ProjectGrant::Owner))
                    .await;
            }
        }
    }

    #[rstest]
    #[case::infra(
        test_app!().build(),
        create_small_infra(&mut app.db_pool().get_ok()).await.id,
        ResourceType::Infra,
        app
            .user("owner", "Owner")
            .with_roles([Role::OperationalStudies])
            .with_infra_grant(resource_id, InfraGrant::Owner)
            .create()
            .await,
        app
            .user("writer", "Writer")
            .with_roles([Role::OperationalStudies])
            .with_infra_grant(resource_id, InfraGrant::Writer)
            .create()
            .await,
        app
            .user("spike", "Spike")
            .with_roles([Role::OperationalStudies])
            .with_infra_grant(resource_id, InfraGrant::Writer)
            .create()
            .await,
    )]
    #[case::rolling_stock(
        test_app!().build(),
        create_fast_rolling_stock(&mut app.db_pool().get_ok(), "rolling_stock").await.id,
        ResourceType::RollingStock,
        app
            .user("owner", "Owner")
            .with_roles([Role::OperationalStudies])
            .with_rolling_stock_grant(resource_id, RollingStockGrant::Owner)
            .create()
            .await,
        app
            .user("writer", "Writer")
            .with_roles([Role::OperationalStudies])
            .with_rolling_stock_grant(resource_id, RollingStockGrant::Writer)
            .create()
            .await,
        app
            .user("spike", "Spike")
            .with_roles([Role::OperationalStudies])
            .with_rolling_stock_grant(resource_id, RollingStockGrant::Writer)
            .create()
            .await,
    )]
    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn adding_a_grant_that_already_exists(
        #[case] app: TestApp,
        #[case] resource_id: i64,
        #[case] resource_type: ResourceType,
        #[case] owner: authz::identity::User,
        #[case] writer: authz::identity::User,
        #[case] other_writer: authz::identity::User,
    ) {
        // owner self-reassigns their own grant
        app.post("/authz/grants")
            .by_user(owner.as_ref())
            .json(&json!({
                "grant": [
                    {
                        "subject_id": owner.id,
                        "resource_type": resource_type,
                        "resource_id": resource_id,
                        "grant": StandardGrant::Owner
                    }
                ]
            }))
            .await
            .assert_status(StatusCode::CREATED);

        // owner can reassign writer's grant
        app.post("/authz/grants")
            .by_user(owner.as_ref())
            .json(&json!({
                "grant": [
                    {
                        "subject_id": writer.id,
                        "resource_type": resource_type,
                        "resource_id": resource_id,
                        "grant": StandardGrant::Writer
                    }
                ]
            }))
            .await
            .assert_status(StatusCode::CREATED);

        // writer can reassign their own grant
        app.post("/authz/grants")
            .by_user(writer.as_ref())
            .json(&json!({
                "grant": [
                    {
                        "subject_id": writer.id,
                        "resource_type": resource_type,
                        "resource_id": resource_id,
                        "grant": StandardGrant::Writer
                    }
                ]
            }))
            .await
            .assert_status(StatusCode::CREATED);

        // writer can reassign another writer's grant if it is a no-op
        app.post("/authz/grants")
            .by_user(writer.as_ref())
            .json(&json!({
                "grant": [
                    {
                        "subject_id": other_writer.id,
                        "resource_type": resource_type,
                        "resource_id": resource_id,
                        "grant": StandardGrant::Writer
                    }
                ]
            }))
            .await
            .assert_status(StatusCode::CREATED);
    }

    #[rstest]
    #[case::infra(
        test_app!().build(),
        create_small_infra(&mut app.db_pool().get_ok()).await.id,
        ResourceType::Infra,
    )]
    #[case::rolling_stock(
        test_app!().build(),
        create_fast_rolling_stock(&mut app.db_pool().get_ok(), "rolling_stock").await.id,
        ResourceType::RollingStock,
    )]
    #[case::project(
        test_app!().build(),
        create_project(&mut app.db_pool().get_ok(), "project").await.id,
        ResourceType::Project,
    )]
    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn skipped_authz_can_set_grants(
        #[case] app: TestApp,
        #[case] resource_id: i64,
        #[case] resource_type: ResourceType,
    ) {
        let user = authz::User::from(app.user("user", "User").create().await);
        match resource_type {
            ResourceType::Infra => {
                app.assert_infra_grant(resource_id, user.0, None);
            }
            ResourceType::RollingStock => {
                app.assert_rolling_stock_grant(resource_id, user.0, None)
                    .await;
            }
            ResourceType::Project => app.assert_project_grant(resource_id, user.0, None).await,
        }
        app.post("/authz/grants")
            .skip_authz()
            .json(&json!({
                "grant": [
                    {
                        "subject_id": *user,
                        "resource_type": resource_type,
                        "resource_id": resource_id,
                        "grant": StandardGrant::Owner
                    }
                ]
            }))
            .await
            .assert_status(StatusCode::CREATED);

        match resource_type {
            ResourceType::Infra => {
                assert_eq!(
                    app.openfga()
                        .infra_direct_grant(user, authz::Infra(resource_id))
                        .await,
                    Some(InfraGrant::Owner)
                );
            }
            ResourceType::RollingStock => {
                assert_eq!(
                    app.openfga()
                        .rolling_stock_direct_grant(
                            authz::Subject::User(user),
                            authz::RollingStock(resource_id)
                        )
                        .await,
                    Some(RollingStockGrant::Owner)
                );
            }
            ResourceType::Project => {
                assert_eq!(
                    app.openfga()
                        .project_direct_grant(
                            authz::Subject::User(user),
                            authz::Project(resource_id)
                        )
                        .await,
                    Some(ProjectGrant::Owner)
                );
            }
        }
    }

    #[rstest]
    #[case::infra(
        test_app!().build(),
        create_small_infra(&mut app.db_pool().get_ok()).await.id,
        ResourceType::Infra,
        authz::User::from(
            app.user("user", "User")
                .with_infra_grant(resource_id, InfraGrant::Owner)
                .create()
                .await,
        ),
    )]
    #[case::rolling_stock(
        test_app!().build(),
        create_fast_rolling_stock(&mut app.db_pool().get_ok(), "rolling_stock").await.id,
        ResourceType::RollingStock,
        authz::User::from(
            app.user("user", "User")
                .with_rolling_stock_grant(resource_id, RollingStockGrant::Owner)
                .create()
                .await,
        ),
    )]
    #[case::project(
        test_app!().build(),
        create_project(&mut app.db_pool().get_ok(), "project").await.id,
        ResourceType::Project,
        authz::User::from(
            app.user("user", "User")
                .with_project_grant(resource_id, ProjectGrant::Owner)
                .create()
                .await,
        ),
    )]
    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn skipped_authz_can_remove_grants(
        #[case] app: TestApp,
        #[case] resource_id: i64,
        #[case] resource_type: ResourceType,
        #[case] user: authz::User,
    ) {
        match resource_type {
            ResourceType::Infra => {
                app.assert_infra_grant(resource_id, user.0, Some(InfraGrant::Owner))
            }
            ResourceType::RollingStock => {
                app.assert_rolling_stock_grant(resource_id, user.0, Some(RollingStockGrant::Owner))
                    .await
            }
            ResourceType::Project => {
                app.assert_project_grant(resource_id, user.0, Some(ProjectGrant::Owner))
                    .await
            }
        };
        app.post("/authz/grants")
            .skip_authz()
            .json(&json!({
                "revoke": [
                    {
                        "subject_id": *user,
                        "resource_type": resource_type,
                        "resource_id": resource_id,
                    },
                ]
            }))
            .await
            .assert_status_no_content();

        match resource_type {
            ResourceType::Infra => app.assert_infra_grant(resource_id, user.0, None),
            ResourceType::RollingStock => {
                app.assert_rolling_stock_grant(resource_id, user.0, None)
                    .await
            }
            ResourceType::Project => app.assert_project_grant(resource_id, user.0, None).await,
        };
    }

    #[rstest]
    #[case::infra(
        test_app!().build(),
        create_small_infra(&mut app.db_pool().get_ok()).await.id,
        ResourceType::Infra,
        app
            .user("owner", "Owner")
            .with_roles([Role::OperationalStudies])
            .with_infra_grant(resource_id, InfraGrant::Owner)
            .create()
            .await,
    )]
    #[case::rolling_stock(
        test_app!().build(),
        create_fast_rolling_stock(&mut app.db_pool().get_ok(), "rolling_stock").await.id,
        ResourceType::RollingStock,
        app
            .user("owner", "Owner")
            .with_roles([Role::OperationalStudies])
            .with_rolling_stock_grant(resource_id, RollingStockGrant::Owner)
            .create()
            .await,
    )]
    #[case::project(
        test_app!().build(),
        create_project(&mut app.db_pool().get_ok(), "project").await.id,
        ResourceType::Project,
        app
            .user("owner", "Owner")
            .with_roles([Role::Admin])
            .create()
            .await,
    )]
    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn remove_a_grant_that_doesnt_exist(
        #[case] app: TestApp,
        #[case] resource_id: i64,
        #[case] resource_type: ResourceType,
        #[case] owner: authz::identity::User,
    ) {
        let other = app.user("other", "Other").create().await;
        app.post("/authz/grants")
            .by_user(owner.as_ref())
            .json(&json!({
                "revoke": [
                    {
                        "subject_id": other.id,
                        "resource_type": resource_type,
                        "resource_id": resource_id,
                    },
                ]
            }))
            .await
            .assert_status_no_content();
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn project_owner_can_remove_grant_except_last_owner() {
        let app = test_app!().build();
        let project_id = create_project(&mut app.db_pool().get_ok(), "project")
            .await
            .id;
        let owner = app
            .user("owner", "Owner")
            .with_roles([Role::OperationalStudies])
            .with_project_grant(project_id, ProjectGrant::Owner)
            .create()
            .await;
        let other = app.user("other", "Other").create().await;
        app.post("/authz/grants")
            .by_user(owner.as_ref())
            .json(&json!({
                "revoke": [
                    {
                        "subject_id": other.id,
                        "resource_type": ResourceType::Project,
                        "resource_id": project_id,
                    }
                ]
            }))
            .await
            .assert_status_success();

        let other_owner = app
            .user("other_owner", "OtherOwner")
            .with_roles([Role::OperationalStudies])
            .with_project_grant(project_id, ProjectGrant::Owner)
            .create()
            .await;
        app.post("/authz/grants")
            .by_user(owner.as_ref())
            .json(&json!({
                "revoke": [
                    {
                        "subject_id": other_owner.id,
                        "resource_type": ResourceType::Project,
                        "resource_id": project_id,
                    }
                ]
            }))
            .await
            .assert_status_success();
        // cannot revoke last owner
        app.post("/authz/grants")
            .by_user(owner.as_ref())
            .json(&json!({
                "revoke": [
                    {
                        "subject_id": owner.id,
                        "resource_type": ResourceType::Project,
                        "resource_id": project_id,
                    }
                ]
            }))
            .await
            .assert_status_forbidden();
    }

    #[rstest]
    #[case::restricted_reader(StandardGrant::RestrictedReader)]
    #[case::reader(StandardGrant::Reader)]
    #[case::writer(StandardGrant::Writer)]
    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn invalid_project_grant(#[case] invalid_grant: StandardGrant) {
        let app = test_app!().build();
        let project_id = create_project(&mut app.db_pool().get_ok(), "project")
            .await
            .id;
        let admin = app
            .user("admin", "Admin")
            .with_roles([Role::Admin])
            .create()
            .await;
        let user_id = app
            .user("user", "User")
            .with_roles([Role::OperationalStudies])
            .create()
            .await
            .id;
        app.post("/authz/grants")
            .by_user(admin.as_ref())
            .json(&json!({
                    "grant": [{
                        "subject_id": user_id,
                        "resource_type": ResourceType::Project,
                        "resource_id": project_id,
                        "grant": invalid_grant,
                    }]
            }))
            .await
            .assert_status_unprocessable_entity();
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn whoami_test() {
        let app = test_app!().build();
        let user = app
            .user("test", "test")
            .with_roles([Role::OperationalStudies])
            .create()
            .await;

        let user_data = app
            .get("/authz/me")
            .by_user(user.as_ref())
            .await
            .assert_status_ok()
            .json::<WhoamiResponse>();

        assert_eq!(
            user_data,
            WhoamiResponse {
                id: user.id,
                name: "test".to_string(),
                roles: HashSet::from([Role::OperationalStudies]),
            }
        );
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn whoami_impersonation() {
        let app = test_app!().build();
        let impersonator = app
            .user("impersonator", "Impersonator")
            .with_roles([Role::Admin])
            .create()
            .await;
        let impersonated = app
            .user("impersonated", "Impersonated")
            .with_roles([Role::Stdcm])
            .create()
            .await;

        let user_data = app
            .get("/authz/me")
            .by_user(impersonator.as_ref())
            .impersonate(impersonated.as_ref())
            .await
            .assert_status_ok()
            .json::<WhoamiResponse>();

        assert_eq!(
            user_data,
            WhoamiResponse {
                id: impersonated.id,
                name: "Impersonated".to_string(),
                roles: HashSet::from([Role::Stdcm]),
            }
        );
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn whoami_new_impersonator_always_forbidden() {
        let app = test_app!().build();
        let impersonated = app
            .user("impersonated", "Impersonated")
            .with_roles([Role::Stdcm])
            .create()
            .await;
        let identity = "Who's there?".to_owned();

        app.get("/authz/me")
            .by_user(&authz::identity::UserInfo {
                identities: vec![identity.clone()],
                name: "No one.".to_owned(),
            })
            .impersonate(impersonated.as_ref())
            .await
            .assert_status_forbidden();

        assert_eq!(
            models::User::retrieve_by_identity(&identity, app.db_pool().get_ok()).await,
            Ok(None),
            "new user should not be registered"
        );
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn users_info() {
        let app = test_app!().build();
        let admin = app
            .user("admin", "Admin")
            .with_roles([Role::Admin])
            .create()
            .await;
        let user_1 = app
            .user("user_1", "User 1")
            .with_roles([Role::OperationalStudies])
            .create()
            .await;
        let user_2 = app
            .user("user_2", "User 2")
            .with_roles([Role::Stdcm])
            .create()
            .await;
        let group_1 = app
            .group("group_1")
            .with_members([&user_1, &user_2])
            .create()
            .await;
        let group_2 = app.group("group_2").with_members([&user_2]).create().await;

        let mut users_info = app
            .post("/authz/users/info")
            .by_user(admin.as_ref())
            .json(&json!({
                "ids": [user_1.id],
                "identities": [user_2.info.identities[0].clone()],
            }))
            .await
            .assert_status_ok()
            .json::<Vec<UserInfo>>();

        users_info.sort_by_key(|user| user.id);

        assert_eq!(
            users_info,
            vec![
                UserInfo {
                    id: user_1.id,
                    name: user_1.info.name,
                    identities: user_1.info.identities,
                    roles: HashSet::from([Role::OperationalStudies]),
                    groups: HashSet::from([Group {
                        id: group_1.id,
                        name: group_1.info.name.clone(),
                    }]),
                },
                UserInfo {
                    id: user_2.id,
                    name: user_2.info.name,
                    identities: user_2.info.identities,
                    roles: HashSet::from([Role::Stdcm]),
                    groups: HashSet::from([
                        Group {
                            id: group_1.id,
                            name: group_1.info.name,
                        },
                        Group {
                            id: group_2.id,
                            name: group_2.info.name,
                        },
                    ]),
                },
            ]
        );

        app.post("/authz/users/info")
            .by_user(admin.as_ref())
            .json(&json!({ "ids": [i64::MAX] }))
            .await
            .assert_status_not_found();
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn user_groups_test() {
        let app = test_app!().build();
        let user_1 = app.user("test1", "test1").create().await;
        let user_2 = app.user("test2", "test2").create().await;
        let group_1 = app
            .group("group_1")
            .with_members([&user_1, &user_2])
            .create()
            .await;
        let group_2 = app.group("group_2").with_members([&user_1]).create().await;

        let mut groups_user_1 = app
            .get("/authz/me/groups")
            .by_user(user_1.as_ref())
            .await
            .assert_status_ok()
            .json::<Vec<Group>>();
        let groups_user_2 = app
            .get("/authz/me/groups")
            .by_user(user_2.as_ref())
            .await
            .assert_status_ok()
            .json::<Vec<Group>>();

        groups_user_1.sort_by_key(|g| g.id);

        assert_eq!(
            groups_user_1,
            vec![
                Group {
                    id: group_1.id,
                    name: "group_1".to_string(),
                },
                Group {
                    id: group_2.id,
                    name: "group_2".to_string(),
                }
            ]
        );
        assert_eq!(
            groups_user_2,
            vec![Group {
                id: group_1.id,
                name: "group_1".to_string(),
            }]
        );
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn user_groups_skip_authz() {
        let app = test_app!().build();

        // Without a user in the request
        app.get("/authz/me/groups")
            .skip_authz()
            .await
            .assert_status_unauthorized();
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn create_user() {
        let app = test_app!().build();
        let conn = app.db_pool().get_ok();

        let admin = app
            .user("admin", "Admin")
            .with_roles([Role::Admin])
            .create()
            .await;

        let groups = HashSet::from([
            app.group("group_1").create().await,
            app.group("group_2").create().await,
        ]);

        let create_user_form = CreateUserForm {
            name: "alice".to_string(),
            identities: vec!["identity_1".to_string(), "identity_2".to_string()],
            groups: groups.iter().map(|group| group.id).collect::<HashSet<_>>(),
            roles: HashSet::from([Role::Stdcm, Role::OperationalStudies]),
        };

        let created_user = app
            .post("/authz/users")
            .by_user(admin.as_ref())
            .json(&create_user_form)
            .await
            .assert_status(StatusCode::CREATED)
            .json::<UserInfo>();

        let expected_user_info = UserInfo {
            id: created_user.id, // we don't care about this field in the comparison
            name: create_user_form.name.clone(),
            identities: create_user_form.identities.clone(),
            roles: create_user_form.roles.clone(),
            groups: HashSet::from_iter(groups.iter().map(|group| models::Group {
                id: group.id,
                name: group.info.name.clone(),
            })),
        };
        assert_eq!(created_user, expected_user_info);

        // Check that the tuples of the user groups and roles have been created in openfga:

        let openfga = app.openfga();
        let user_roles = openfga
            .subject_roles(&authz::Subject::user(created_user.id))
            .await;
        assert_eq!(
            user_roles,
            HashSet::from([Role::Stdcm, Role::OperationalStudies])
        );

        let user_groups = openfga.user_groups(authz::User(created_user.id)).await;
        assert_eq!(
            user_groups,
            create_user_form
                .groups
                .into_iter()
                .map(authz::Group)
                .collect::<HashSet<_>>()
        );

        // Check that the created user is persisted matches all the identities that we gave him:

        let users = UserWithIdentities::retrieve_by_identity(
            conn.clone(),
            &created_user
                .identities
                .first()
                .expect("returned user contains no identities"),
        )
        .await
        .unwrap();

        assert_eq!(
            users,
            Some(UserWithIdentities {
                user: models::User {
                    id: created_user.id,
                    name: created_user.name
                },
                identities: created_user.identities
            })
        );
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn create_user_requires_admin_role() {
        let app = test_app!().build();
        let admin = app
            .user("admin", "Admin")
            .with_roles([Role::Admin])
            .create()
            .await;
        let regular_user = app.user("alice", "identity").create().await;

        app.post("/authz/users")
            .by_user(regular_user.as_ref())
            .json(&json!({
                "name": "bob",
                "identities": ["ross"],
                "groups": [],
                "roles": [],
            }))
            .await
            .assert_status_forbidden();

        app.post("/authz/users")
            .by_user(admin.as_ref())
            .json(&json!({
                "name": "bob",
                "identities": ["ross"],
                "groups": [],
                "roles": [],
            }))
            .await
            .assert_status(StatusCode::CREATED);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn create_user_nonexistent_group() {
        let app = test_app!().build();
        let admin = app
            .user("admin", "Admin")
            .with_roles([Role::Admin])
            .create()
            .await;
        let group = app.group("CHOAM").create().await;

        // nonexistent group
        app.post("/authz/users")
            .by_user(admin.as_ref())
            .json(&json!({
                "name": "bob",
                "identities": ["ross"],
                "groups": [group.id, i64::MAX],
                "roles": [Role::OperationalStudies],
            }))
            .await
            .assert_status_not_found();

        // valid groups
        app.post("/authz/users")
            .by_user(admin.as_ref())
            .json(&json!({
                "name": "bob",
                "identities": ["ross"],
                "groups": [group.id],
                "roles": [Role::OperationalStudies, Role::Stdcm],
            }))
            .await
            .assert_status(StatusCode::CREATED);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn create_user_duplicate_identity() {
        let app = test_app!().build();
        let admin = app
            .user("admin", "Admin")
            .with_roles([Role::Admin])
            .create()
            .await;

        let alice = app.user("alice", "identity").create().await;

        app.post("/authz/users")
            .by_user(admin.as_ref())
            .json(&json!({
                "name": "bob",
                "identities": [alice.info.identities.first().unwrap()],
                "groups": [],
                "roles": [],
            }))
            .await
            .assert_status_conflict();
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn create_group() {
        let app = test_app!().build();
        let conn = app.db_pool().get_ok();
        let admin = app
            .user("admin", "Admin")
            .with_roles([Role::Admin])
            .create()
            .await;

        let create_group_form = CreateGroupForm {
            name: "Sharknado Fanclub".to_string(),
            roles: HashSet::from([Role::Stdcm, Role::Admin]),
        };

        let created_group = app
            .put("/authz/groups")
            .by_user(admin.as_ref())
            .json(&create_group_form)
            .await
            .assert_status(StatusCode::CREATED)
            .json::<GroupInfo>();

        // Check that the http response is correct:
        let expected_group = GroupInfo {
            id: created_group.id, // we don't care about that field in the comparison
            name: create_group_form.name.clone(),
            roles: create_group_form.roles.clone(),
        };
        assert_eq!(created_group, expected_group);

        // Check that the group has been correctly persisted in the database:
        let registered_group = models::Group::retrieve(conn, created_group.id)
            .await
            .expect("database error while retrieving the created group")
            .expect("the new group has not been persisted in the database");

        let expected_group = models::Group {
            id: created_group.id,
            name: created_group.name,
        };
        assert_eq!(registered_group, expected_group);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn update_group() {
        let app = test_app!().build();
        let admin = app
            .user("admin", "Admin")
            .with_roles([Role::Admin])
            .create()
            .await;
        let group = app
            .group("Sharknado Fanclub")
            .with_roles([Role::Stdcm, Role::OperationalStudies])
            .create()
            .await;
        let update_group_form = CreateGroupForm {
            name: "Mortal Kombat Fanclub".to_string(),
            roles: HashSet::from([Role::OperationalStudies]),
        };

        let updated_group = app
            .patch(&format!("/authz/groups/{}", group.id))
            .by_user(admin.as_ref())
            .json(&update_group_form)
            .await
            .assert_status_ok()
            .json::<GroupInfo>();

        // The endpoint response body should match the provided input:
        assert_eq!(
            updated_group,
            GroupInfo {
                id: group.id,
                name: update_group_form.name.clone(),
                roles: update_group_form.roles.clone(),
            }
        );

        // The group should have been correctly persisted in the postgres database:
        let group_from_db = models::Group::retrieve(app.db_pool().get_ok(), group.id)
            .await
            .expect("database error while retrieving the updated group")
            .expect("the updated group has not been persisted in the database");
        assert_eq!(
            group_from_db,
            Group {
                id: group.id,
                name: update_group_form.name,
            }
        );

        // the group roles should have been correctly written in OpenFGA:
        assert_eq!(
            app.openfga()
                .subject_roles(&authz::Subject::group(group.id))
                .await,
            update_group_form.roles
        );
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn update_group_requires_admin_role() {
        let app = test_app!().build();
        let regular_user = app.user("bill", "Bill").create().await;
        let group = app
            .group("Blizzard")
            .with_roles([Role::Stdcm])
            .create()
            .await;

        // The endpoint should return a 403 Forbidden:
        app.patch(&format!("/authz/groups/{}", group.id))
            .by_user(regular_user.as_ref())
            .json(&CreateGroupForm {
                name: "Microsoft".to_string(),
                roles: HashSet::from([Role::OperationalStudies]),
            })
            .await
            .assert_status_forbidden();

        // The group should not have been updated in the database:
        let group_from_db = models::Group::retrieve(app.db_pool().get_ok(), group.id)
            .await
            .expect("database error while retrieving the group")
            .expect("the group does not exist in the database");
        assert_eq!(
            group_from_db,
            Group {
                id: group.id,
                name: group.info.name,
            }
        );

        // The group roles in OpenFGA should not have been updated either:
        assert_eq!(
            app.openfga()
                .subject_roles(&authz::Subject::group(group.id))
                .await,
            HashSet::from([Role::Stdcm])
        );
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn update_group_not_found() {
        let app = test_app!().build();
        let admin = app
            .user("admin", "Admin")
            .with_roles([Role::Admin])
            .create()
            .await;
        let missing_group_id = i64::MAX;

        app.patch(&format!("/authz/groups/{missing_group_id}"))
            .by_user(admin.as_ref())
            .json(&CreateGroupForm {
                name: "No such group".to_string(),
                roles: HashSet::from([Role::Stdcm]),
            })
            .await
            .assert_status(StatusCode::NOT_FOUND);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn delete_group() {
        let app = test_app!().build();
        let conn = app.db_pool().get_ok();
        let admin = app
            .user("admin", "Admin")
            .with_roles([Role::Admin])
            .create()
            .await;
        let group = app.group("Antimemetics Division").create().await;

        app.delete(&format!("/authz/groups/{}", group.id))
            .by_user(admin.as_ref())
            .await
            .assert_status(StatusCode::NO_CONTENT);

        // Check that the group has been correctly deleted from the database:
        let group_from_db = models::Group::retrieve(conn, group.id)
            .await
            .expect("database error while retrieving the created group");
        assert!(group_from_db.is_none());
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn delete_group_requires_admin_role() {
        let app = test_app!().build();
        let conn = app.db_pool().get_ok();
        let admin = app
            .user("admin", "Admin")
            .with_roles([Role::Admin])
            .create()
            .await;
        let regular_user = app.user("John Smith", "regular_joe").create().await;
        let group = app.group("Antimemetics Division").create().await;

        // A regular user should not be able to delete the group:

        app.delete(&format!("/authz/groups/{}", group.id))
            .by_user(regular_user.as_ref())
            .await
            .assert_status_forbidden();

        let group_from_db = models::Group::retrieve(conn.clone(), group.id)
            .await
            .expect("database error while retrieving the created group");
        assert_eq!(
            group_from_db,
            Some(Group {
                id: group.id,
                name: group.info.name
            })
        );

        // But an admin can:

        app.delete(&format!("/authz/groups/{}", group.id))
            .by_user(admin.as_ref())
            .await
            .assert_status(StatusCode::NO_CONTENT);

        let group_from_db = models::Group::retrieve(conn, group.id)
            .await
            .expect("database error while retrieving the created group");
        assert!(group_from_db.is_none());
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn list_groups_test() {
        let app = test_app!().build();

        // Create an admin user
        let admin = app
            .user("admin", "Admin")
            .with_roles([Role::Admin])
            .create()
            .await;

        // Create some groups
        let group_1 = app.group("G1").create().await;
        let group_2 = app.group("G2").create().await;
        let group_3 = app.group("G3").create().await;

        // List all groups as admin
        let groups = app
            .get("/authz/groups")
            .by_user(admin.as_ref())
            .await
            .assert_status_ok()
            .json::<Vec<Group>>();

        // Verify all groups are returned
        assert_eq!(groups.len(), 3);
        assert!(groups[0].id == group_1.id && groups[0].name == "G1");
        assert!(groups[1].id == group_2.id && groups[1].name == "G2");
        assert!(groups[2].id == group_3.id && groups[2].name == "G3");
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn list_groups_forbidden_non_admin() {
        let app = test_app!().build();

        // Create a non-admin user
        let user = app
            .user("user", "User")
            .with_roles([Role::OperationalStudies])
            .create()
            .await;

        // Try to list groups as non-admin
        app.get("/authz/groups")
            .by_user(user.as_ref())
            .await
            .assert_status_forbidden();
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn list_users() {
        let app = test_app!().build();

        let admin = app
            .user("admin", "Admin")
            .with_roles([Role::Admin])
            .create()
            .await;

        let user_1 = app
            .user("user1", "User 1")
            .with_roles([Role::OperationalStudies])
            .create()
            .await;
        let user_2 = app
            .user("user2", "User 2")
            .with_roles([Role::Stdcm])
            .create()
            .await;
        let group = app
            .group("Group")
            .with_members([&user_1, &user_2])
            .create()
            .await;
        let group_2 = app
            .group("Group 2")
            .with_roles([Role::OperationalStudies])
            .with_members([&user_2])
            .create()
            .await;

        // List all users as admin
        let users = app
            .get("/authz/users")
            .by_user(admin.as_ref())
            .await
            .assert_status_ok()
            .json::<Vec<FullUserInfo>>();

        // Verify all users are returned
        let expected_users = [
            FullUserInfo {
                id: admin.id,
                name: "Admin".to_string(),
                identities: admin.info.identities.clone(),
                direct_roles: HashSet::from([Role::Admin]),
                effective_roles: HashSet::from([Role::Admin]),
                groups: HashSet::new(),
            },
            FullUserInfo {
                id: user_1.id,
                name: "User 1".to_string(),
                identities: user_1.info.identities.clone(),
                direct_roles: HashSet::from([Role::OperationalStudies]),
                effective_roles: HashSet::from([Role::OperationalStudies]),
                groups: HashSet::from([Group {
                    id: group.id,
                    name: group.info.name.clone(),
                }]),
            },
            FullUserInfo {
                id: user_2.id,
                name: "User 2".to_string(),
                identities: user_2.info.identities.clone(),
                direct_roles: HashSet::from([Role::Stdcm]),
                effective_roles: HashSet::from([Role::Stdcm, Role::OperationalStudies]),
                groups: HashSet::from([
                    Group {
                        id: group.id,
                        name: group.info.name.clone(),
                    },
                    Group {
                        id: group_2.id,
                        name: group_2.info.name.clone(),
                    },
                ]),
            },
        ];

        assert_eq!(users, expected_users);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn list_users_forbidden_non_admin() {
        let app = test_app!().build();

        // Create a non-admin user
        let user = app
            .user("user", "User")
            .with_roles([Role::OperationalStudies])
            .create()
            .await;

        // Try to list users as non-admin
        app.get("/authz/users")
            .by_user(user.as_ref())
            .await
            .assert_status_forbidden();
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn delete_user() {
        let app = test_app!().build();
        let mut conn = app.db_pool().get_ok();

        let admin = app
            .user("admin", "Admin")
            .with_roles([Role::Admin])
            .create()
            .await;
        let user_1 = app.user("user1", "User 1").create().await;
        let user_2 = app.user("user2", "User 2").create().await;
        let user_to_delete = app.user("user_to_delete", "User to Delete").create().await;

        // Delete user_to_delete as admin
        let path = format!("/authz/users/{}", user_to_delete.id);
        app.delete(path.as_str())
            .by_user(admin.as_ref())
            .await
            .assert_status_no_content();

        let users = User::list(&mut conn, SelectionSettings::new())
            .await
            .unwrap();

        let expected_users = vec![
            User {
                id: admin.id,
                name: admin.info.name,
            },
            User {
                id: user_1.id,
                name: user_1.info.name,
            },
            User {
                id: user_2.id,
                name: user_2.info.name,
            },
        ];

        assert_eq!(users, expected_users);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn delete_user_forbidden_non_admin() {
        let app = test_app!().build();
        let user = app
            .user("user", "User")
            .with_roles([Role::OperationalStudies])
            .create()
            .await;

        let user_to_delete = app
            .user("user_to_delete", "User to Delete")
            .with_roles([Role::OperationalStudies])
            .create()
            .await;

        let path = format!("/authz/users/{}", user_to_delete.id);
        app.delete(path.as_str())
            .by_user(user.as_ref())
            .await
            .assert_status_forbidden();
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn update_user() {
        let app = test_app!().build();
        let conn = app.db_pool().get_ok();

        let admin = app
            .user("admin", "Admin")
            .with_roles([Role::Admin])
            .create()
            .await;

        let user = app
            .user("Walter White", "Teacher")
            .with_roles([Role::Stdcm, Role::OperationalStudies])
            .create()
            .await;

        let _group_being_removed = app
            .group("group_1")
            .with_roles([Role::Admin])
            .with_members(vec![&user])
            .create()
            .await;
        let group_being_kept = app
            .group("group_2")
            .with_roles([Role::OperationalStudies])
            .with_members(vec![&user])
            .create()
            .await;
        let group_being_added = app.group("group_3").create().await; // not assigned yet

        let update_user_form = CreateUserForm {
            name: "Heisenberg".to_string(),
            identities: vec![
                "Criminal Mastermind".to_string(),
                "Pork pie hat enthusiast".to_string(),
            ],
            groups: HashSet::from([group_being_kept.clone(), group_being_added.clone()])
                .iter()
                .map(|group| group.id)
                .collect::<HashSet<_>>(),
            roles: HashSet::from([Role::Admin, Role::Stdcm]),
        };

        let created_user = app
            .patch(&format!("/authz/users/{}", user.id))
            .by_user(admin.as_ref())
            .json(&update_user_form)
            .await
            .assert_status_ok()
            .json::<UserInfo>();

        let expected_user_info = UserInfo {
            id: user.id,
            name: "Heisenberg".to_string(),
            identities: vec![
                "Criminal Mastermind".to_string(),
                "Pork pie hat enthusiast".to_string(),
            ],
            roles: HashSet::from([Role::Admin, Role::Stdcm]),
            groups: HashSet::from([group_being_kept.clone(), group_being_added.clone()])
                .iter()
                .map(|group| models::Group {
                    id: group.id,
                    name: group.info.name.clone(),
                })
                .collect::<HashSet<_>>(),
        };
        assert_eq!(created_user, expected_user_info);

        // Check that the tuples of the user groups and roles have been created in openfga:

        let openfga = app.openfga();
        assert_eq!(
            openfga
                .user_direct_roles(authz::User(created_user.id))
                .await,
            HashSet::from([Role::Admin, Role::Stdcm])
        );
        let user_roles = openfga
            .subject_roles(&authz::Subject::user(created_user.id))
            .await;
        assert_eq!(
            user_roles,
            HashSet::from([Role::Admin, Role::Stdcm, Role::OperationalStudies])
        );

        let user_groups = openfga.user_groups(authz::User(created_user.id)).await;
        assert_eq!(
            user_groups,
            [group_being_kept, group_being_added]
                .into_iter()
                .map(|group| authz::Group(group.id))
                .collect::<HashSet<_>>()
        );

        // Check that the created user is persisted and matches its new list of identities:

        let users = UserWithIdentities::retrieve_by_identity(
            conn.clone(),
            &created_user
                .identities
                .first()
                .expect("returned user contains no identities"),
        )
        .await
        .unwrap();

        assert_eq!(
            users,
            Some(UserWithIdentities {
                user: models::User {
                    id: created_user.id,
                    name: created_user.name
                },
                identities: created_user.identities
            })
        );
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn update_user_identity_owned_by_another_user() {
        let app = test_app!().build();
        let conn = app.db_pool().get_ok();

        let admin = app
            .user("admin", "Admin")
            .with_roles([Role::Admin])
            .create()
            .await;

        let user = app.user("Teacher", "Walter White").create().await;
        let other_user = app
            .user("Criminal Mastermind", "Gustavo Fring")
            .create()
            .await;

        // The endpoint call should fail:

        let user_form_stealing_identity = CreateUserForm {
            name: "Heisenberg".to_string(),
            identities: vec![other_user.info.identities[0].clone()],
            groups: HashSet::new(),
            roles: HashSet::new(),
        };

        app.patch(&format!("/authz/users/{}", user.id))
            .by_user(admin.as_ref())
            .json(&user_form_stealing_identity)
            .await
            .assert_status_conflict();

        // The users should not have been updated in the DB:

        let new_walter = UserWithIdentities::retrieve_by_identity(
            conn.clone(),
            &user
                .info
                .identities
                .first()
                .expect("returned user contains no identities"),
        )
        .await
        .unwrap();

        assert_eq!(
            new_walter,
            Some(UserWithIdentities {
                user: models::User {
                    id: user.id,
                    name: user.info.name.clone()
                },
                identities: user.info.identities.clone()
            })
        );

        let new_gustavo = UserWithIdentities::retrieve_by_identity(
            conn.clone(),
            &other_user
                .info
                .identities
                .first()
                .expect("returned user contains no identities"),
        )
        .await
        .unwrap();

        assert_eq!(
            new_gustavo,
            Some(UserWithIdentities {
                user: models::User {
                    id: other_user.id,
                    name: other_user.info.name
                },
                identities: other_user.info.identities
            })
        );

        // The user update should succeed if an unassigned identity is given:

        let user_form_new_identity = CreateUserForm {
            name: "Walter White".to_string(),
            identities: vec!["Teacher".to_string(), "Heisenberg".to_string()],
            groups: HashSet::new(),
            roles: HashSet::new(),
        };

        app.patch(&format!("/authz/users/{}", user.id))
            .by_user(admin.as_ref())
            .json(&user_form_new_identity)
            .await
            .assert_status_ok();

        let new_heisenberg = UserWithIdentities::retrieve_by_identity(
            conn.clone(),
            &user
                .info
                .identities
                .first()
                .expect("returned user contains no identities"),
        )
        .await
        .unwrap();

        assert_eq!(
            new_heisenberg,
            Some(UserWithIdentities {
                user: models::User {
                    id: user.id,
                    name: "Walter White".to_string(),
                },
                identities: vec!["Teacher".to_string(), "Heisenberg".to_string()]
            })
        );
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn update_user_no_identity_provided() {
        let app = test_app!().build();
        let conn = app.db_pool().get_ok();

        let admin = app
            .user("admin", "Admin")
            .with_roles([Role::Admin])
            .create()
            .await;

        let user = app.user("Walter White", "Teacher").create().await;

        let user_form_missing_identities = CreateUserForm {
            name: "Heisenberg".to_string(),
            identities: vec![],
            groups: HashSet::new(),
            roles: HashSet::new(),
        };

        // The user update should fail if no identity is provided:

        app.patch(&format!("/authz/users/{}", user.id))
            .by_user(admin.as_ref())
            .json(&user_form_missing_identities)
            .await
            .assert_status_unprocessable_entity();

        // The user and its identities should not have been altered in the DB:

        let users = UserWithIdentities::retrieve_by_identity(
            conn.clone(),
            &user
                .info
                .identities
                .first()
                .expect("returned user contains no identities"),
        )
        .await
        .unwrap();

        assert_eq!(
            users,
            Some(UserWithIdentities {
                user: models::User {
                    id: user.id,
                    name: user.info.name
                },
                identities: user.info.identities
            })
        );
    }
}
