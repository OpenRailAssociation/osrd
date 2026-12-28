#![allow(
    clippy::duplicated_attributes,
    reason = "False positive, Clippy doesn't seem to understand the `Search` derive macro"
)]

//! Defines the route [search()] that can efficiently search all objects declared
//! in `search.yml` in a generic way
//!
//! # Example
//!
//! We can search all operational points around le Mont St-Michel and the railway
//! station `PNO` in the infra with id #2 with a POST query with the following body:
//!
//! ```yaml
//! {
//!     "object": "operationalpoint",
//!     "query": ["and",
//!                 ["or",
//!                     ["search", ["name"], "mich st"],
//!                     ["search", ["trigram"], "PNO"]],
//!                 ["=", ["infra_id"], 2]]
//! }
//! ```
//!
//! The query will be deserialized, type-checked and converted to a bunch of
//! constraints that will apply to the SQL request that produces the response.
//!
//! The next sections show how the request is processed.
//!
//! # Schema
//!
//! ```text
//!        JSON query from /search payload
//!
//!                     │
//!                     │                   Functions     Trusted columns     Search table
//!                     │                   ────┬────     ───────┬───────     ──────┬─────
//!                     ▼                       │                │                  │
//!                                             │                │                  │
//!         ┌───────────────────────┐           │                │                  │
//!         │Conversion to SearchAst│           │                │                  │
//!         └───────────────────────┘           └────────┐       │      ┌───────────┘
//!                                                      │       │      │
//!                     │                                │       │      │
//!                     ▼                                │       │      │
//!                                                      ▼       ▼      ▼
//!              ┌─────────────┐
//!              │Type checking│ ◄───────────────┬────  Evaluation context
//!              └─────────────┘                 │
//!                                              │
//!                     │                        │
//!                     ▼                        │
//!                                              │
//!            ┌───────────────────┐             │
//!            │Query evaluation   │             │
//!            │- function calls   │ ◄───────────┘
//!            │- SQL AST building │
//!            └───────────────────┘
//!
//!                     │
//!                     ▼
//!     ┌────────────────────────────────┐
//!     │    Conversion to SQL code      │
//!     │(in our case, a where statement)│
//!     └────────────────────────────────┘
//!
//!                     │
//!                     ▼
//!
//! ┌─────────────────────────────────────────┐
//! │String binding to prevent SQL injections │
//! └─────────────────────────────────────────┘
//!
//!                     │
//!                     ▼
//!
//!       ┌────────────────────────────┐
//!       │    Query execution and     │
//!       │endpoint response generation│
//!       └────────────────────────────┘
//!
//!                     │
//!                     │
//!                     │
//!                     ▼
//!
//!       HTTP response w/ search results
//! ```
//!
//! # Configuration file
//!
//! The config file `search.yml` defines:
//!
//! - the name of the searchable objects
//! - the columns that can be used as a search criteria alongside their type
//! - the table with these columns to search into
//! - the data returned for each object that matches the query
//!
//! Example:
//!
//! ```yaml
//! operationalpoint:
//!   table: search_operational_point
//!   columns:
//!     obj_id: string
//!     infra_id: integer
//!     name: string
//!     uic: integer
//!     trigram: string
//!   result:
//!     joins: |
//!       INNER JOIN infra_object_operational_point AS opm ON opm.id = search_operational_point.id
//!       INNER JOIN infra_layer_operational_point AS opl ON opm.obj_id = opl.obj_id AND opm.infra_id = opl.infra_id
//!     columns:
//!       obj_id: opm.obj_id
//!       infra_id: opm.infra_id
//!       uic: opm.data#>>'{extensions,identifier,uic}'
//!       name: opm.data#>>'{extensions,identifier,name}'
//!       trigram: opm.data#>>'{extensions,sncf,trigram}'
//!       ch: opm.data#>>'{extensions,sncf,ch}'
//!       geographic: ST_AsGeoJSON(ST_Transform(opl.geographic, 4326))::json
//! ```
//!
//! In order to create the aforementioned search table (or materialized views), check
//! out the function `run_sql_create_infra_search_table` in API's Django migrations.
//!
//! # Query parsing
//!
//! The query in the payload is a JSON value that represent a boolean expression
//! with operators and function calls in prefix notation. It is first checked
//! and converted to a [search::SearchAst] which is a formalization of the AST.
//!
//! See [search::searchast].
//!
//! # Type checking
//!
//! Before turning the query into SQL code, we need to make sure of two things:
//!
//! 1. The query needs to typecheck. For instance, we disallow using the AND
//!    operator with an operand that is not either a boolean of `null`.
//!    The same goes for the LIKE operator that expects as a second operand
//!    only `null` or a string.
//! 2. The query needs to represent a constraint that can be inserted as a WHERE
//!    clause in the final SQL query. Therefore, the type of the whole query
//!    needs to be a boolean, or `null`.
//!
//! However, to accurately determine the type of every part of the request, we
//! need some extra information:
//!
//! - The type of each column involved in the request: `["=", ["col"], 12]` only
//!   makes sense if the column `col` represents an integer.
//! - The signature of each function in the query: `["like", ["name"], 12]` doesn't
//!   makes sense because the SQL LIKE operator expects a string pattern and
//!   not an integer.
//!
//! The structure that represents that context is [search::QueryContext] which provides
//! the function [search::QueryContext::typecheck_search_query()]. The functions the
//! route [search()] uses are defined by [search::create_processing_context()] and
//! the columns defined in the `search.yml` configuration file are added to
//! that context.
//!
//! If the query type-checks in that particular context, it can be evaluated.
//!
//! # Evaluation
//!
//! In order to turn the ✨type-checked✨ query into an SQL statement, it is "evaluated"
//! within a [search::QueryContext] ; which contains several things:
//!
//! - The list of expected columns and their type. That data is extracted from `search.yml`.
//! - The name of the search table (e.g.: `search_operational_point`). That
//!   information is useful to prevent ambiguities in the SQL query because of
//!   column name conflicts.
//! - The list of functions (or operators) the query can use, their type signatures
//!   (with possible overloads) and their definition.
//!
//! The transformation of the search expression into a valid SQL query occurs
//! in [search::QueryContext::search_ast_to_sql()], which will evaluate every function call,
//! each one using the input arguments to build an SQL expression that will
//! be part of the final SQL query.
//!
//! # SQL query construction and execution
//!
//! The evaluation step produces an [search::sqlquery::SqlQuery] object that can
//! be converted to a string containing valid PostgreSQL code ready to be inserted
//! into the search query's WHERE statement.
//!
//! Now, with the WHERE statement representing all the constraints expressed by our
//! search query ready, we build the rest of the SQL query that will produce
//! the search result to return. To do that the `result:` section
//! of `search.yml` is used. It contains all the data to be returned alongside the SQL
//! code to compute their value. It is also possible to join other tables.
//!
//! The last step is to bind all user strings to the SQL query in order to
//! prevent any SQL injection. That way, no malicious search query can be forged.
//!
//! The SQL request is now complete and ready to be executed in Postgres.
//! The resulting table of the request will then be converted to a JSON array of
//! mappings that constitutes the payload of the HTTP response.

// TODO: the documentation of this file needs to be updated (no more search.yml)

use std::collections::HashSet;
use std::ops::DerefMut as _;

use axum::Extension;
use axum::extract::Json;
use axum::extract::Query;
use axum::extract::State;

use authz::InfraPrivilege;
use authz::Role;
use common::geometry::GeoJsonPoint;
use derive_more::From;
use diesel::QueryableByName;
use diesel::pg::Pg;
use diesel::sql_query;
use diesel::sql_types::Jsonb;
use diesel::sql_types::Text;
#[expect(
    clippy::unused_trait_names,
    reason = "if not in scope, collides with `diesel::prelude::RunQueryDsl`"
)]
use diesel_async::RunQueryDsl;
use editoast_derive::Search;
use editoast_derive::SearchConfigStore;
use editoast_derive::ViewError;
use geos::geojson::Geometry;
use itertools::Itertools as _;
use jiff::Timestamp;
use models::macro_node::OperationalPointReferenceNode;
use schemas::train_schedule::Margins;
use schemas::train_schedule::PathItem;
use schemas::train_schedule::PowerRestrictionItem;
use schemas::train_schedule::ScheduleItem;
use schemas::train_schedule::TrainScheduleOptions;
use search::SearchConfigStore as _;
use search::SearchError;
use search::query_into_sql;
use serde::Deserialize;
use serde::Serialize;
use serde_json::value::Value as JsonValue;
use strum::Display;
use strum::FromRepr;
use thiserror::Error;
use utoipa::ToSchema;

use crate::AppState;
use crate::views::AuthorizerError;
use crate::views::DatabaseError;
use crate::views::pagination::PaginationQueryParams;

#[derive(Debug, Error, ViewError, From)]
#[view_error(path = search)]
pub(in crate::views) enum SearchApiError {
    #[error("object type '{object_type}' is invalid")]
    #[view_error(status = BAD_REQUEST, context)]
    ObjectType { object_type: String },
    #[error("Internal search engine error: {0}")]
    #[view_error(status = BAD_REQUEST)]
    SearchEngineError(#[from] SearchError),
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

/// A search query
#[editoast_derive::title_variants]
#[derive(ToSchema, Serialize)]
#[schema(example = json!(["and", ["like", ["to_string", ["infra_id"]], 2], ["search", ["name"], "plop"]]))]
#[serde(untagged)]
#[expect(unused, reason = "only used as an OpenAPI schema")]
enum SearchQuery {
    Boolean(bool),
    Number(f64),
    Int(i64),
    String(String),
    #[schema(value_type = Object)] // prevents infinite recursion with sub-schema collection
    Array(Vec<Option<SearchQuery>>),
}

/// Object type for query search
#[derive(Debug, Clone, ToSchema, Deserialize, FromRepr, Display)]
#[serde(rename_all = "lowercase")]
enum SearchObjectType {
    Track,
    Signal,
    Project,
    Study,
    Scenario,
    TrainSchedule,
    OperationalPoint,
    User,
    Group,
    MacroNode,
}

/// The payload of a search request
#[derive(Debug, Clone, Deserialize, ToSchema)]
#[schema(example = json!({
    "object": "operationalpoint",
    "query": ["and", ["like", ["to_string", ["infra_id"]], 2], ["search", ["name"], "plop"]]
}))]
pub struct SearchPayload {
    /// The object kind to query - run `editoast search list` to get all possible values
    object: SearchObjectType,
    /// The query to run
    #[schema(value_type = SearchQuery)]
    query: JsonValue,
    /// Whether to return the SQL query instead of executing it
    ///
    /// Only available in debug builds.
    #[serde(default)]
    dry: bool,
}

#[derive(QueryableByName)]
struct SearchDBResult {
    #[diesel(sql_type = Jsonb)]
    result: diesel_json::Json<serde_json::Value>,
}

/// Returns all infra objects of some type according to a hierarchical query.
///
/// # Payload
///
///     {
///         "object": string,
///         "query": query,
///         "dry": boolean, # default: false
///     }
///
/// Where:
/// - `object` can be any search object declared in `search.yml`
/// - `query` is a JSON document which can be deserialized into a [search::SearchAst].
///   Check out examples below.
///
/// # Response
///
/// The response structure depends on the `object`.
///
/// # Query language
///
/// The query itself is defined using a language made up of nested JSON arrays.
/// It will be parsed and transformed into a PostgreSQL WHERE statement.
/// The language consist of a single boolean expression of comparison statements
/// in prefix notation. For example, the query `["like", ["name"], "%ari%"]`
/// will generate a WHERE statement like `WHERE "name" LIKE '%ari%'`.
/// For more information on the query language itself, check out examples below.
///
/// # Available functions
///
/// See [search::create_processing_context()].
///
/// # A few query examples
///
/// * The railway station PNO: `["=", ["trigram"], "pno"]`
/// * The railway stations with either "Paris" or "Lyon" (or both) in their name:
///   `["or", ["search", ["name"], "Paris"], ["search", ["name"], "Lyon"]]`
/// * All railway stations with "Paris" in their name but not PNO :
///   `["and", ["search", ["name"], "Paris"], ["not", ["=", ["trigram"], "pno"]]]`
///
/// See [search::SearchAst] for a more detailed view of the query language.
#[editoast_derive::route]
#[utoipa::path(
    post, path = "",
    tag = "search",
    params(PaginationQueryParams<1000>),
    request_body = SearchPayload,
    responses(
        (status = 200, body = Vec<SearchResultItem>, description = "The search results"),
        SearchApiError
    )
)]
pub(in crate::views) async fn search(
    State(AppState {
        db_pool, openfga, ..
    }): State<AppState>,
    Extension(authn_state): Extension<crate::authentication::State>,
    Query(PaginationQueryParams { page, page_size }): Query<PaginationQueryParams<1000>>,
    Json(SearchPayload { object, query, dry }): Json<SearchPayload>,
) -> Result<Json<serde_json::Value>, SearchApiError> {
    let required_role = match object {
        SearchObjectType::Track
        | SearchObjectType::Signal
        | SearchObjectType::Project
        | SearchObjectType::Study
        | SearchObjectType::Scenario
        | SearchObjectType::MacroNode => Some(authz::Role::OperationalStudies),
        SearchObjectType::TrainSchedule
        | SearchObjectType::OperationalPoint
        | SearchObjectType::User
        | SearchObjectType::Group => None,
    };

    if let Some(required_role) = required_role
        && !matches!(authn_state, crate::authentication::State::Skip)
        && !authn_state.roles().contains(&required_role)
        && !authn_state.roles().contains(&Role::Admin)
    {
        return Err(SearchApiError::from(AuthorizerError::Forbidden));
    }

    let search_config =
        SearchConfigFinder::find(object.to_string().to_lowercase()).ok_or_else(|| {
            SearchApiError::ObjectType {
                object_type: object.to_string(),
            }
        })?;
    let offset = (page - 1) * page_size;
    let (sql, bindings) = query_into_sql(
        query,
        &search_config,
        page_size as i64,
        offset as i64,
        "result",
    )
    .map_err(SearchApiError::from)?;

    let mut query = sql_query(sql).into_boxed();
    for string in bindings {
        query = query.bind::<Text, _>(string);
    }

    if cfg!(debug_assertions) && dry {
        tracing::debug!("not running query");
        let query = diesel::debug_query::<Pg, _>(&query).to_string();
        return Ok(Json(serde_json::to_value(query).unwrap()));
    }

    let objects = query
        .load::<SearchDBResult>(&mut db_pool.get().await?.write().await.deref_mut())
        .await?;
    let results = objects.into_iter().map(|r| r.result.0).collect();
    let results = filter_authorized_results(results, &object, &authn_state, &openfga).await?;
    Ok(Json(serde_json::to_value(results).unwrap()))
}

/// Removes the results the user is not allowed to see
///
/// The filtering happens after the query: the number of results of a page is bounded,
/// unlike the number of projects or infras a user can access.
async fn filter_authorized_results(
    results: Vec<JsonValue>,
    object: &SearchObjectType,
    authn_state: &crate::authentication::State,
    openfga: &fga::Client,
) -> Result<Vec<JsonValue>, AuthorizerError> {
    let crate::authentication::State::Authenticated { user, .. } = authn_state else {
        return Ok(results);
    };
    let authorizer = authn_state.authorizer(openfga);
    match object {
        SearchObjectType::Project => {
            let projects = resource_ids(&results, "id").map(authz::Project).collect();
            let authorized_projects = authz::v2::project_access_filter(*user, projects)
                .run::<AuthorizerError, _>(&authorizer)
                .await?
                .into_iter()
                .map(|project| project.0)
                .collect();
            Ok(retain_authorized(results, "id", &authorized_projects))
        }
        SearchObjectType::Track | SearchObjectType::Signal | SearchObjectType::OperationalPoint => {
            let infras = resource_ids(&results, "infra_id")
                .map(authz::Infra)
                .collect();
            let authorized_infras =
                authz::v2::infra_privilege_filter(*user, infras, InfraPrivilege::CanRestrictedRead)
                    .run::<AuthorizerError, _>(&authorizer)
                    .await?
                    .into_iter()
                    .map(|infra| infra.0)
                    .collect();
            Ok(retain_authorized(results, "infra_id", &authorized_infras))
        }
        SearchObjectType::Study
        | SearchObjectType::Scenario
        | SearchObjectType::MacroNode
        | SearchObjectType::TrainSchedule
        | SearchObjectType::User
        | SearchObjectType::Group => Ok(results),
    }
}

/// The distinct values of the integer `field` of the results
fn resource_ids<'a>(results: &'a [JsonValue], field: &'a str) -> impl Iterator<Item = i64> + 'a {
    results
        .iter()
        .filter_map(move |result| result.get(field)?.as_i64())
        .unique()
}

/// Keeps the results whose integer `field` is authorized
///
/// A result without this field is not shown.
fn retain_authorized(
    results: Vec<JsonValue>,
    field: &str,
    authorized_ids: &HashSet<i64>,
) -> Vec<JsonValue> {
    results
        .into_iter()
        .filter(|result| {
            result
                .get(field)
                .and_then(JsonValue::as_i64)
                .is_some_and(|id| authorized_ids.contains(&id))
        })
        .collect()
}

// because while the name and type information of the fields are read by the macro,
// they might not be explicitly used in the code. (Their JSON representation extracted
// from the DB query is directly forwarded into the endpoint response, so these
// structs are never deserialized, hence their "non-usage".)
//
// These structs also derive Serialize because utoipa reads some `#[serde(...)]`
// annotations to alter the schema. That's not ideal since none of them are ever
// serialized, but that's life.

#[derive(Search, Serialize, ToSchema)]
#[search(
    table = "search_track",
    column(name = "infra_id", data_type = "INT"),
    column(name = "line_code", data_type = "INT"),
    column(name = "line_name", data_type = "TEXT")
)]
/// A search result item for a query with `object = "track"`
///
// **IMPORTANT**: Please note that any modification to this struct should be reflected in [models::Infra::clone]
pub(super) struct SearchResultItemTrack {
    #[search(sql = "search_track.infra_id")]
    infra_id: i64,
    #[search(sql = "search_track.unprocessed_line_name")]
    line_name: String,
    #[search(sql = "search_track.line_code")]
    line_code: i64,
}

#[derive(Search, Serialize, ToSchema, Debug)]
#[cfg_attr(test, derive(serde::Deserialize))]
#[search(
    table = "search_operational_point",
    distinct_on = "(infra_id, obj_id)",
    migration(src_table = "infra_object_operational_point"),
    joins = "
        INNER JOIN infra_object_operational_point AS OP ON OP.id = search_operational_point.id
        LEFT JOIN infra_layer_operational_point AS lay ON OP.obj_id = lay.obj_id AND OP.infra_id = lay.infra_id",
    column(
        name = "obj_id",
        data_type = "varchar(255)",
        sql = "infra_object_operational_point.obj_id",
    ),
    column(
        name = "infra_id",
        data_type = "integer",
        sql = "infra_object_operational_point.infra_id",
    ),
    column(
        name = "uic",
        data_type = "integer",
        sql = "(infra_object_operational_point.data->>'uic')::integer",
    ),
    column(
        name = "main_code",
        data_type = "varchar(255)",
        sql = "infra_object_operational_point.data->>'main_code'",
    ),
    column(
        name = "secondary_code",
        data_type = "text",
        sql = "infra_object_operational_point.data->>'secondary_code'",
    ),
    column(
        name = "name",
        data_type = "text",
        sql = "infra_object_operational_point.data->>'name'",
        textual_search,
    ),
    column(
        name = "is_passenger_station",
        data_type = "boolean",
        sql = "(infra_object_operational_point.data->>'is_passenger_station')::boolean",
    ),
    column(
        name = "secondary_name",
        data_type = "text",
        sql = "infra_object_operational_point.data->>'secondary_name'",
    ),
    column(
        name = "country_code",
        data_type = "text",
        sql = "infra_object_operational_point.data->>'country_code'",
    )
)]
/// A search result item for a query with `object = "operationalpoint"`
///
// **IMPORTANT**: Please note that any modification to this struct should be reflected in [models::Infra::clone]
pub(super) struct SearchResultItemOperationalPoint {
    #[search(sql = "OP.obj_id")]
    obj_id: String,
    #[search(sql = "OP.infra_id")]
    infra_id: i64,
    #[search(sql = "OP.data->'uic'")]
    uic: Option<i64>,
    #[search(sql = "OP.data#>>'{main_code}'")]
    main_code: String,
    #[search(sql = "OP.data#>>'{secondary_code}'")]
    secondary_code: Option<String>,
    #[search(sql = "OP.data#>>'{name}'")]
    name: String,
    #[search(sql = "OP.data->'is_passenger_station'")]
    is_passenger_station: bool,
    #[search(sql = "OP.data#>>'{secondary_name}'")]
    secondary_name: Option<String>,
    #[search(sql = "OP.data#>>'{country_code}'")]
    country_code: String,
    #[search(sql = "ST_AsGeoJSON(ST_Transform(lay.geographic, 4326))::json")]
    #[schema(value_type = Option<GeoJsonPoint>)]
    geographic: Option<Geometry>,
    #[search(sql = "OP.data->'parts'")]
    track_sections: Vec<SearchResultItemOperationalPointTrackSections>,
}
#[derive(Serialize, ToSchema, Debug)]
#[cfg_attr(test, derive(serde::Deserialize))]
pub(super) struct SearchResultItemOperationalPointTrackSections {
    track: String,
    position: f64,
}

#[derive(Search, Serialize, ToSchema)]
#[search(
    table = "search_signal",
    migration(
        src_table = "infra_object_signal",
        query_joins = "
            INNER JOIN infra_object_track_section AS track_section
            ON track_section.infra_id = infra_object_signal.infra_id
                AND track_section.obj_id = infra_object_signal.data->>'track'",
    ),
    column(
        name = "label",
        data_type = "text",
        sql = "infra_object_signal.data->'extensions'->'sncf'->>'label'",
        textual_search
    ),
    column(
        name = "line_name",
        data_type = "text",
        sql = "track_section.data->'extensions'->'sncf'->>'line_name'",
        textual_search
    ),
    column(
        name = "infra_id",
        data_type = "integer",
        sql = "infra_object_signal.infra_id"
    ),
    column(
        name = "obj_id",
        data_type = "VARCHAR(255)",
        sql = "infra_object_signal.obj_id"
    ),
    column(
        name = "signaling_systems",
        data_type = "TEXT[]",
        sql = "ARRAY(SELECT jsonb_path_query(infra_object_signal.data, '$.logical_signals[*].signaling_system')->>0)"
    ),
    column(
        name = "settings",
        data_type = "TEXT[]",
        sql = "ARRAY(SELECT jsonb_path_query(infra_object_signal.data, '$.logical_signals[*].settings.keyvalue().key')->>0)"
    ),
    column(
        name = "line_code",
        data_type = "integer",
        sql = "(track_section.data->'extensions'->'sncf'->>'line_code')::integer"
    ),
    joins = "
        INNER JOIN infra_object_signal AS sig ON sig.id = search_signal.id
        INNER JOIN infra_object_track_section AS track_section ON track_section.obj_id = sig.data->>'track' AND track_section.infra_id = sig.infra_id
        INNER JOIN infra_layer_signal AS lay ON lay.infra_id = sig.infra_id AND lay.obj_id = sig.obj_id"
)]
/// A search result item for a query with `object = "signal"`
///
// **IMPORTANT**: Please note that any modification to this struct should be reflected in [models::Infra::clone]
pub(super) struct SearchResultItemSignal {
    #[search(sql = "sig.obj_id")]
    obj_id: String,
    #[search(sql = "sig.infra_id")]
    infra_id: i64,
    #[search(sql = "sig.data->'extensions'->'sncf'->>'label'")]
    label: String,
    #[search(sql = "search_signal.signaling_systems")]
    signaling_systems: Vec<String>,
    #[search(sql = "search_signal.settings")]
    settings: Vec<String>,
    #[search(sql = "search_signal.line_code")]
    line_code: u64,
    #[search(sql = "track_section.data->'extensions'->'sncf'->>'line_name'")]
    line_name: String,
    #[search(sql = "ST_AsGeoJSON(ST_Transform(lay.geographic, 4326))::json")]
    #[schema(value_type = GeoJsonPoint)]
    geographic: Geometry,
    #[search(sql = "lay.signaling_system")]
    sprite_signaling_system: Option<String>,
    #[search(sql = "lay.sprite")]
    sprite: Option<String>,
}

#[derive(Search, Serialize, ToSchema)]
#[search(
    table = "search_project",
    joins = "INNER JOIN project ON project.id = search_project.id",
    column(name = "id", data_type = "integer"),
    column(name = "name", data_type = "string"),
    column(name = "description", data_type = "string"),
    column(name = "tags", data_type = "string")
)]
/// A search result item for a query with `object = "project"`
pub(super) struct SearchResultItemProject {
    #[search(sql = "project.id")]
    id: u64,
    #[search(sql = "project.image_id")]
    #[schema(required)]
    image: Option<u64>,
    #[search(sql = "project.name")]
    name: String,
    #[search(
        sql = "(SELECT COUNT(study.id) FROM study WHERE search_project.id = study.project_id)"
    )]
    studies_count: u64,
    #[search(sql = "project.description")]
    description: String,
    #[search(sql = "project.last_modification")]
    last_modification: Timestamp,
    #[search(sql = "project.tags")]
    tags: Vec<String>,
}

#[derive(Search, Serialize, ToSchema)]
#[search(
    table = "search_user",
    migration(src_table = "authn_user"),
    joins = "INNER JOIN authn_user ON authn_user.id = search_user.id",
    column(
        name = "name",
        data_type = "TEXT",
        sql = "authn_user.name",
        textual_search
    )
)]
/// A search result item for a query with `object = "user"`
pub(super) struct SearchResultItemUser {
    #[search(sql = "authn_user.id")]
    id: u64,
    #[search(sql = "authn_user.name")]
    name: String,
}

#[derive(Search, Serialize, ToSchema, Deserialize)]
#[search(
    table = "search_group",
    migration(src_table = "authn_group"),
    joins = "INNER JOIN authn_group ON authn_group.id = search_group.id",
    column(
        name = "name",
        data_type = "TEXT",
        sql = "authn_group.name",
        textual_search
    )
)]
/// A search result item for a query with `object = "group"`
pub(super) struct SearchResultItemGroup {
    #[search(sql = "authn_group.id")]
    id: u64,
    #[search(sql = "authn_group.name")]
    name: String,
}

#[derive(Search, Serialize, ToSchema)]
#[search(
    table = "search_study",
    migration(src_table = "study"),
    joins = "INNER JOIN study ON study.id = search_study.id",
    column(name = "name", data_type = "TEXT", sql = "study.name"),
    column(name = "description", data_type = "TEXT", sql = "study.description"),
    column(
        name = "tags",
        data_type = "TEXT",
        sql = "osrd_prepare_for_search_tags(study.tags)"
    ),
    column(name = "project_id", data_type = "INTEGER", sql = "study.project_id")
)]
/// A search result item for a query with `object = "study"`
pub(super) struct SearchResultItemStudy {
    #[search(sql = "study.id")]
    id: u64,
    #[search(sql = "study.project_id")]
    project_id: u64,
    #[search(sql = "study.name")]
    name: String,
    #[search(
        sql = "(SELECT COUNT(scenario.id) FROM scenario WHERE search_study.id = scenario.study_id)"
    )]
    scenarios_count: u64,
    #[search(sql = "study.description")]
    #[schema(required)]
    description: Option<String>,
    #[search(sql = "study.last_modification")]
    last_modification: Timestamp,
    #[search(sql = "study.tags")]
    tags: Vec<String>,
    #[search(sql = "study.budget")]
    #[schema(required)]
    budget: Option<u32>,
    #[search(sql = "study.business_code")]
    #[schema(required)]
    business_code: Option<String>,
    #[search(sql = "study.service_code")]
    #[schema(required)]
    service_code: Option<String>,
    #[search(sql = "study.study_type")]
    #[schema(required)]
    study_type: Option<String>,
}

#[derive(Search, Serialize, ToSchema)]
#[cfg_attr(test, derive(serde::Deserialize))]
#[search(
    table = "search_scenario",
    migration(src_table = "scenario"),
    joins = "
        INNER JOIN scenario ON scenario.id = search_scenario.id
        INNER JOIN study ON study.id = scenario.study_id
        INNER JOIN infra ON infra.id = scenario.infra_id",
    column(
        name = "name",
        data_type = "TEXT",
        sql = "scenario.name",
        textual_search
    ),
    column(
        name = "description",
        data_type = "TEXT",
        sql = "scenario.description",
        textual_search
    ),
    column(
        name = "tags",
        data_type = "TEXT",
        sql = "osrd_prepare_for_search_tags(scenario.tags)"
    ),
    column(name = "study_id", data_type = "INTEGER", sql = "scenario.study_id")
)]
/// A search result item for a query with `object = "scenario"`
pub(super) struct SearchResultItemScenario {
    #[search(sql = "scenario.id")]
    id: u64,
    #[search(sql = "scenario.study_id")]
    study_id: u64,
    #[search(sql = "scenario.name")]
    name: String,
    #[search(sql = "scenario.electrical_profile_set_id")]
    #[schema(required)]
    electrical_profile_set_id: Option<u64>,
    #[search(sql = "scenario.infra_id")]
    infra_id: u64,
    #[search(sql = "infra.name")]
    infra_name: String,
    #[search(sql = r#"(
        SELECT COUNT(*)
        FROM train_schedule AS trains
        WHERE trains.timetable_id IN (
            SELECT scenario_timetable.timetable_id
            FROM scenario_timetable
            WHERE scenario_timetable.scenario_id = scenario.id
        )
        OR trains.timetable_id IN (
            SELECT timetable_inheritance.inner_timetable_id
            FROM timetable_inheritance
            INNER JOIN scenario_timetable AS scenario_tt
            ON scenario_tt.timetable_id = timetable_inheritance.outer_timetable_id
            WHERE scenario_tt.scenario_id = scenario.id
        )
        )"#)]
    train_schedules_count: u64,
    #[search(sql = "scenario.description")]
    description: String,
    #[search(sql = "scenario.last_modification")]
    last_modification: Timestamp,
    #[search(sql = "scenario.tags")]
    tags: Vec<String>,
}

#[derive(Search, Serialize, ToSchema)]
#[cfg_attr(test, derive(serde::Deserialize))]
#[search(
    table = "search_macro_node",
    migration(src_table = "macro_node"),
    joins = "INNER JOIN macro_node ON macro_node.id = search_macro_node.id",
    column(
        name = "short_name",
        data_type = "TEXT",
        sql = "macro_node.short_name",
        textual_search
    ),
    column(
        name = "full_name",
        data_type = "TEXT",
        sql = "macro_node.full_name",
        textual_search
    ),
    column(
        name = "scenario_id",
        data_type = "BIGINT",
        sql = "macro_node.scenario_id"
    )
)]
/// A search result item for a query with `object = "macronode"`
pub(super) struct SearchResultItemMacroNode {
    #[search(sql = "macro_node.id")]
    id: u64,
    #[search(sql = "macro_node.scenario_id")]
    scenario_id: u64,
    #[search(sql = "macro_node.position_x")]
    position_x: i64,
    #[search(sql = "macro_node.position_y")]
    position_y: i64,
    #[search(sql = "macro_node.short_name")]
    #[schema(required)]
    short_name: Option<String>,
    #[search(sql = "macro_node.full_name")]
    #[schema(required)]
    full_name: Option<String>,
    #[search(sql = "macro_node.labels")]
    labels: Vec<Option<String>>,
    #[search(sql = "macro_node.node_location")]
    node_location: OperationalPointReferenceNode,
    #[search(sql = "macro_node.is_collapsed")]
    is_collapsed: bool,
}

#[derive(Search, Serialize, ToSchema)]
#[cfg_attr(test, derive(serde::Deserialize))]
#[search(
    table = "train_schedule",
    column(name = "timetable_id", data_type = "integer"),
    column(name = "train_name", data_type = "string"),
    column(name = "start_time", data_type = "integer")
)]
/// A search result item for a query with `object = "trainschedule"`
pub(super) struct SearchResultItemTrainSchedule {
    #[search(sql = "train_schedule.id")]
    id: u64,
    #[search(sql = "train_schedule.train_name")]
    train_name: String,
    #[search(sql = "train_schedule.labels")]
    labels: Vec<Option<String>>,
    #[search(sql = "train_schedule.rolling_stock_name")]
    rolling_stock_name: String,
    #[search(sql = "train_schedule.timetable_id")]
    timetable_id: i64,
    /// For calendar timetables: elapsed ms since 1970-01-01T00:00:00Z.
    /// For hourly timetables: elapsed ms since the timetable start.
    #[search(sql = "train_schedule.start_time")]
    start_time: i64,
    #[search(sql = "train_schedule.schedule")]
    schedule: Vec<ScheduleItem>,
    #[search(sql = "train_schedule.margins")]
    margins: Margins,
    #[search(sql = "train_schedule.initial_speed")]
    initial_speed: f64,
    #[search(sql = "train_schedule.comfort")]
    comfort: i64,
    #[search(sql = "train_schedule.path")]
    path: Vec<PathItem>,
    #[search(sql = "train_schedule.constraint_distribution")]
    constraint_distribution: i64,
    #[search(sql = "train_schedule.speed_limit_tag")]
    speed_limit_tag: Option<String>,
    #[search(sql = "train_schedule.power_restrictions")]
    power_restrictions: Vec<PowerRestrictionItem>,
    #[search(sql = "train_schedule.options")]
    options: TrainScheduleOptions,
}

/// See [search::SearchConfigStore::find]
#[derive(SearchConfigStore)]
#[search_config_store(
    object(name = "track", config = SearchResultItemTrack),
    object(name = "operationalpoint", config = SearchResultItemOperationalPoint),
    object(name = "signal", config = SearchResultItemSignal),
    object(name = "project", config = SearchResultItemProject),
    object(name = "study", config = SearchResultItemStudy),
    object(name = "scenario", config = SearchResultItemScenario),
    object(name = "trainschedule", config = SearchResultItemTrainSchedule),
    object(name = "user", config = SearchResultItemUser),
    object(name = "group", config = SearchResultItemGroup),
    object(name = "macronode", config = SearchResultItemMacroNode),
)]
pub struct SearchConfigFinder;

#[cfg(test)]
pub mod tests {
    use std::collections::HashMap;
    use std::str::FromStr as _;

    use models::infra_objects::SchemaModel as _;
    use models::prelude::Create as _;
    use models::prelude::CreateBatch as _;
    use models::prelude::Model as _;
    use pretty_assertions::assert_eq;

    use schemas::infra::OperationalPoint;
    use schemas::infra::TrackOffset;
    use schemas::primitives::Identifier;
    use schemas::primitives::NonBlankString;
    use serde_json::json;

    use super::*;
    use crate::fixtures::create_project;
    use crate::fixtures::create_scenario_fixtures_set;
    use crate::fixtures::create_simple_paced_train;
    use crate::fixtures::create_small_infra;
    use crate::fixtures::create_timetable_with_train_schedule_set;
    use crate::fixtures::create_train_schedule_set;
    use crate::generated_data::InfraGeneratedData as _;
    use crate::views::test_app;
    use crate::views::test_app::TestRequestExt as _;
    use infra_cache::InfraCache;
    use models::scenario_timetable::ScenarioTimetable;

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn search_trainschedule_post_found() {
        let app = test_app!().skip_authz().build();
        let pool = app.db_pool();

        // Create a train_schedule_set in the database
        let train_schedule_set = create_train_schedule_set(&mut pool.get_ok()).await;

        // Add a train_schedule in the database
        let train = create_simple_paced_train(&mut pool.get_ok(), train_schedule_set.id).await;

        // The body
        let response: Vec<SearchResultItemTrainSchedule> = app
            .post("/search")
            .json(&json!({
                "object": "trainschedule",
                "query": ["and", ["=", ["train_name"], train.train_name],
                                 ["=", ["timetable_id"], train_schedule_set.id]],
            }))
            .await
            .assert_status_ok()
            .json();

        assert_eq!(response.len(), 1);
        assert_eq!(response[0].train_name, train.train_name);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn search_trainschedule_post_not_found() {
        let app = test_app!().skip_authz().build();
        let pool = app.db_pool();

        // Create a train_schedule_set in the database
        let train_schedule_set = create_train_schedule_set(&mut pool.get_ok()).await;

        // Add a train_schedule in the database
        create_simple_paced_train(&mut pool.get_ok(), train_schedule_set.id).await;

        let train_name = "NonExistingTrain";

        // The body
        let response: Vec<SearchResultItemTrainSchedule> = app
            .post("/search")
            .json(&json!({
                "object": "trainschedule",
                "query": ["and", ["=", ["train_name"], train_name],
                                 ["=", ["timetable_id"], train_schedule_set.id]],
            }))
            .await
            .assert_status_ok()
            .json();

        assert_eq!(response.len(), 0);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn search_scenario_train_schedules_count() {
        let app = test_app!().skip_authz().build();
        let pool = app.db_pool();

        let fixtures = create_scenario_fixtures_set(&mut pool.get_ok(), "search_scenario").await;
        create_simple_paced_train(&mut pool.get_ok(), fixtures.train_schedule_set.id).await;

        // Link a second timetable (with its own train) to the same scenario
        let (timetable, train_schedule_set) =
            create_timetable_with_train_schedule_set(&mut pool.get_ok()).await;
        ScenarioTimetable::changeset()
            .scenario_id(fixtures.scenario.id)
            .timetable_id(timetable.id)
            .create(&mut pool.get_ok())
            .await
            .expect("Failed to link scenario to timetable");
        create_simple_paced_train(&mut pool.get_ok(), train_schedule_set.id).await;

        // Add a train directly in the timetable of the scenario
        create_simple_paced_train(&mut pool.get_ok(), fixtures.timetable.id).await;

        let response: Vec<SearchResultItemScenario> = app
            .post("/search")
            .json(&json!({
                "object": "scenario",
                "query": ["=", ["study_id"], fixtures.scenario.study_id],
            }))
            .await
            .assert_status_ok()
            .json();

        assert_eq!(response.len(), 1);
        assert_eq!(response[0].id, fixtures.scenario.id as u64);
        assert_eq!(response[0].train_schedules_count, 3);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn search_trainschedule_start_time_range() {
        let app = test_app!().skip_authz().build();
        let pool = app.db_pool();

        let train_schedule_set = create_train_schedule_set(&mut pool.get_ok()).await;
        // Fixture train has start_time = 2023-12-21T08:51:30Z
        let train = create_simple_paced_train(&mut pool.get_ok(), train_schedule_set.id).await;

        let day_start = Timestamp::from_str("2023-12-21T00:00:00Z")
            .unwrap()
            .as_millisecond();
        let next_day = Timestamp::from_str("2023-12-22T00:00:00Z")
            .unwrap()
            .as_millisecond();

        let response: Vec<SearchResultItemTrainSchedule> = app
            .post("/search")
            .json(&json!({
                "object": "trainschedule",
                "query": ["and",
                    ["=", ["timetable_id"], train_schedule_set.id],
                    [">=", ["start_time"], day_start],
                    ["<",  ["start_time"], next_day],
                ],
            }))
            .await
            .assert_status_ok()
            .json();

        assert_eq!(response.len(), 1);
        assert_eq!(response[0].train_name, train.train_name);

        let response: Vec<SearchResultItemTrainSchedule> = app
            .post("/search")
            .json(&json!({
                "object": "trainschedule",
                "query": ["and",
                    ["=", ["timetable_id"], train_schedule_set.id],
                    [">=", ["start_time"], next_day],
                ],
            }))
            .await
            .assert_status_ok()
            .json();

        assert_eq!(response.len(), 0);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn search_operational_point_found_all() {
        let app = test_app!().build();
        let pool = app.db_pool();
        let mut infra = create_small_infra(&mut pool.get_ok()).await;
        let cache = InfraCache::load(&mut pool.get_ok(), &infra).await.unwrap();
        let user = app
            .user("test", "Test")
            .with_roles([Role::OperationalStudies])
            .with_infra_grant(infra.id, authz::InfraGrant::Reader)
            .create()
            .await;

        assert!(infra.refresh(pool, false, &cache).await.unwrap());
        // The body
        let response: Vec<SearchResultItemOperationalPoint> = app
            .post("/search")
            .by_user(user.as_ref())
            .json(&json!({
                "object": "operationalpoint",
                "query": ["and", ["ilike", ["main_code"], "%s%"],
                                 ["=", ["infra_id"], infra.id]]
            }))
            .await
            .assert_status_ok()
            .json();

        assert_eq!(response.len(), 9);
        assert!(
            response
                .iter()
                .all(|operational_point| operational_point.geographic.is_some())
        );
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn search_operational_point_found_some() {
        let app = test_app!().build();
        let pool = app.db_pool();
        let mut infra = create_small_infra(&mut pool.get_ok()).await;
        let cache = InfraCache::load(&mut pool.get_ok(), &infra).await.unwrap();
        let user = app
            .user("test", "Test")
            .with_roles([Role::OperationalStudies])
            .with_infra_grant(infra.id, authz::InfraGrant::Reader)
            .create()
            .await;

        assert!(infra.refresh(pool, false, &cache).await.unwrap());
        // The body
        let response: Vec<SearchResultItemOperationalPoint> = app
            .post("/search")
            .by_user(user.as_ref())
            .json(&json!({
                "object": "operationalpoint",
                "query": ["and", ["ilike", ["main_code"], "%w%"],
                                 ["=", ["infra_id"], infra.id]],
            }))
            .await
            .assert_status_ok()
            .json();

        assert_eq!(response.len(), 4);
        assert!(
            response
                .iter()
                .all(|operational_point| operational_point.geographic.is_some())
        );
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn search_operational_point_not_found() {
        let app = test_app!().build();
        let pool = app.db_pool();
        let mut infra = create_small_infra(&mut pool.get_ok()).await;
        let cache = InfraCache::load(&mut pool.get_ok(), &infra).await.unwrap();
        let user = app
            .user("test", "Test")
            .with_roles([Role::OperationalStudies])
            .with_infra_grant(infra.id, authz::InfraGrant::Reader)
            .create()
            .await;

        assert!(infra.refresh(pool, false, &cache).await.unwrap());
        let response: Vec<SearchResultItemOperationalPoint> = app
            .post("/search")
            .by_user(user.as_ref())
            .json(&json!({
                "object": "operationalpoint",
                "query": ["and", ["like", ["main_code"], "ml"],
                                 ["=", ["infra_id"], infra.id]],
            }))
            .await
            .assert_status_ok()
            .json();

        assert_eq!(response.len(), 0);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn search_operational_point_without_geographic() {
        let app = test_app!().build();
        let pool = app.db_pool();
        let mut infra = create_small_infra(&mut pool.get_ok()).await;
        let cache = InfraCache::load(&mut pool.get_ok(), &infra).await.unwrap();
        let user = app
            .user("test", "Test")
            .with_roles([Role::OperationalStudies])
            .with_infra_grant(infra.id, authz::InfraGrant::Reader)
            .create()
            .await;

        // Create an operational point without any part and so without geographic
        let op_without_geo = OperationalPoint {
            id: Identifier("Lost_station".to_string()),
            parts: vec![],
            weight: None,
            name: NonBlankString("Lost_station".to_string()),
            uic: None,
            plc: None,
            country_code: NonBlankString("FR".to_string()),
            main_code: NonBlankString("LS".to_string()),
            secondary_code: Some(NonBlankString("BV".to_string())),
            is_passenger_station: true,
            secondary_name: Some(NonBlankString("0".to_string())),
            extras: HashMap::default(),
        };

        // clone to use it in the search request below
        let op_main_code = op_without_geo.main_code.clone();
        // Add the previous operational point to the infra
        models::OperationalPointModel::create_batch::<_, Vec<_>>(
            &mut pool.get_ok(),
            [models::OperationalPointModel::new_from_schema(op_without_geo).infra_id(infra.id)],
        )
        .await
        .unwrap();

        assert!(infra.refresh(pool, false, &cache).await.unwrap());
        let response: Vec<SearchResultItemOperationalPoint> = app
            .post("/search")
            .by_user(user.as_ref())
            .json(&json!({
                "object": "operationalpoint",
                "query": ["and", ["=", ["main_code"], op_main_code],
                                 ["=", ["infra_id"], infra.id]],
            }))
            .await
            .assert_status_ok()
            .json();

        assert_eq!(response.len(), 1);
        assert_eq!(response[0].geographic, None);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn search_group() {
        let app = test_app!().build();
        let pool = app.db_pool();
        let user = app.user("test_user", "Test User").create().await;
        let group_name = "test".to_string();
        models::Group::changeset()
            .name(group_name.clone())
            .create(&mut pool.get_ok())
            .await
            .unwrap();
        let response: Vec<SearchResultItemGroup> = app
            .post("/search")
            .by_user(user.as_ref())
            .json(&json!({
                "object": "group",
                "query": ["=", ["name"], group_name],
            }))
            .await
            .assert_status_ok()
            .json();

        assert_eq!(response.len(), 1);
        assert_eq!(response[0].name, group_name);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn search_project_hides_projects_without_access() {
        let app = test_app!().build();
        let pool = app.db_pool();
        let mut projects = Vec::new();
        for name in ["searched project granted", "searched project hidden"] {
            projects.push(create_project(&mut pool.get_ok(), name).await.id);
        }
        let user = app
            .user("user", "User")
            .with_roles([Role::OperationalStudies])
            .with_project_grant(projects[0], authz::ProjectGrant::Owner)
            .create()
            .await;
        let admin = app
            .user("admin", "Admin")
            .with_roles([Role::Admin])
            .create()
            .await;

        for (user, expected_projects) in [(user, &projects[..1]), (admin, &projects[..])] {
            let response: Vec<JsonValue> = app
                .post("/search")
                .by_user(user.as_ref())
                .json(&json!({
                    "object": "project",
                    "query": ["search", ["name"], "searched project"],
                }))
                .await
                .assert_status_ok()
                .json();
            let project_ids = response
                .iter()
                .map(|project| project["id"].as_i64().unwrap())
                .sorted()
                .collect_vec();
            assert_eq!(project_ids, expected_projects);
        }
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn search_macro_node() {
        let app = test_app!().skip_authz().build();
        let pool = app.db_pool();
        let fixtures = create_scenario_fixtures_set(&mut pool.get_ok(), "test_scenario").await;
        let scenario_id = fixtures.scenario.id;
        models::MacroNode::create_batch::<_, Vec<_>>(
            &mut pool.get_ok(),
            [("PNO", "Paris Nord", 0), ("LYS", "Lyon Saint-Exupéry", 1)].map(
                |(short_name, full_name, offset)| {
                    models::MacroNode::changeset()
                        .scenario_id(scenario_id)
                        .position_x(0)
                        .position_y(0)
                        .full_name(Some(full_name.to_string()))
                        .labels(models::tags::Tags::default())
                        .short_name(Some(short_name.to_string()))
                        .node_location(OperationalPointReferenceNode::TrackOffset(
                            TrackOffset::new("track", offset),
                        ))
                        .is_collapsed(false)
                },
            ),
        )
        .await
        .unwrap();

        for (query, expected_short_name) in [
            (json!(["search", ["short_name"], "pno"]), "PNO"),
            (json!(["search", ["full_name"], "exupery"]), "LYS"),
        ] {
            let response: Vec<SearchResultItemMacroNode> = app
                .post("/search")
                .json(&json!({
                    "object": "macronode",
                    "query": ["and", query, ["=", ["scenario_id"], scenario_id]],
                }))
                .await
                .assert_status_ok()
                .json();

            assert_eq!(response.len(), 1);
            assert_eq!(response[0].scenario_id, scenario_id as u64);
            assert_eq!(response[0].short_name.as_deref(), Some(expected_short_name));
        }

        let response: Vec<SearchResultItemMacroNode> = app
            .post("/search")
            .json(&json!({
                "object": "macronode",
                "query": ["and", ["search", ["full_name"], "paris"],
                                 ["=", ["scenario_id"], scenario_id + 1]],
            }))
            .await
            .assert_status_ok()
            .json();

        assert_eq!(response.len(), 0);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn search_infra_objects_hides_infras_without_access() {
        let app = test_app!().build();
        let pool = app.db_pool();
        let mut infras = Vec::new();
        for _ in 0..2 {
            let mut infra = create_small_infra(&mut pool.get_ok()).await;
            let cache = InfraCache::load(&mut pool.get_ok(), &infra).await.unwrap();
            assert!(infra.refresh(pool.clone(), false, &cache).await.unwrap());
            infras.push(infra.id);
        }
        let user = app
            .user("user", "User")
            .with_roles([Role::OperationalStudies])
            .with_infra_grant(infras[0], authz::InfraGrant::Reader)
            .create()
            .await;
        let admin = app
            .user("admin", "Admin")
            .with_roles([Role::Admin])
            .create()
            .await;

        for object in ["track", "signal", "operationalpoint"] {
            for (user, expected_infras) in [
                (&user, HashSet::from([infras[0]])),
                (&admin, HashSet::from([infras[0], infras[1]])),
            ] {
                let response: Vec<JsonValue> = app
                    .post("/search")
                    .by_user(user.as_ref())
                    .json(&json!({
                        "object": object,
                        "query": ["or", ["=", ["infra_id"], infras[0]],
                                        ["=", ["infra_id"], infras[1]]],
                    }))
                    .await
                    .assert_status_ok()
                    .json();
                let infra_ids: HashSet<i64> = response
                    .iter()
                    .map(|result| result["infra_id"].as_i64().unwrap())
                    .collect();
                assert_eq!(infra_ids, expected_infras, "{object} search");
            }
        }
    }
}
