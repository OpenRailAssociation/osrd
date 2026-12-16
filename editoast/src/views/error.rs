use std::collections::HashMap;

use axum::http;
use axum::http::StatusCode;
use axum::response::IntoResponse as _;
use itertools::Itertools as _;
use utoipa::openapi::ContentBuilder;
use utoipa::openapi::KnownFormat;
use utoipa::openapi::ObjectBuilder;
use utoipa::openapi::OneOfBuilder;
use utoipa::openapi::RefOr;
use utoipa::openapi::ResponseBuilder;
use utoipa::openapi::ResponsesBuilder;
use utoipa::openapi::Schema;
use utoipa::openapi::SchemaFormat;
use utoipa::openapi::Type;
use utoipa::openapi::schema::SchemaType;

/// Describes a view error and provides the necessary information to build the API response
///
/// Not meant to be implemented directly. Use the `derive(ViewError)` proc-macro instead.
pub(in crate::views) trait ViewError:
    std::error::Error + utoipa::IntoResponses + Sized
{
    fn responses() -> Vec<OpenApiResponse>;
    fn label(&self) -> &'static str;
    fn status(&self) -> http::StatusCode;
    fn context(self) -> HashMap<String, serde_json::Value>;

    fn unique_label(&self) -> String {
        format!("editoast:{}", self.label())
    }

    fn utoipa_responses() -> utoipa::openapi::Responses {
        let responses = <Self as ViewError>::responses()
            .into_iter()
            .into_group_map_by(|res| res.status)
            .into_iter()
            .map(|(code, responses)| {
                let schema = match responses.as_slice() {
                    [response] => response.as_schema(),
                    _ => responses
                        .into_iter()
                        .fold(OneOfBuilder::new(), |builder, response| {
                            builder.item(response.as_schema())
                        })
                        .into(),
                };
                let response = ResponseBuilder::new()
                    .content(
                        "application/json",
                        ContentBuilder::new().schema(Some(schema)).build(),
                    )
                    .build();
                (code.as_str().to_owned(), response)
            });
        ResponsesBuilder::new()
            .responses_from_iter(responses)
            .build()
    }

    fn into_response(self) -> axum::response::Response {
        EditoastError::from(self).into_response()
    }
}

#[derive(serde::Serialize, serde::Deserialize)]
#[serde(remote = "StatusCode")]
pub struct StatusCodeRemoteDef(#[serde(getter = "StatusCode::as_u16")] u16);

impl From<StatusCodeRemoteDef> for StatusCode {
    fn from(def: StatusCodeRemoteDef) -> Self {
        StatusCode::from_u16(def.0).unwrap()
    }
}

#[derive(Debug, serde::Serialize)]
#[cfg_attr(test, derive(PartialEq, Eq))]
pub(in crate::views) struct EditoastError {
    pub(in crate::views) r#type: String,
    #[serde(with = "StatusCodeRemoteDef")]
    pub(in crate::views) status: http::StatusCode,
    pub(in crate::views) message: String,
    pub(in crate::views) context: HashMap<String, serde_json::Value>,
}

impl<T: ViewError> From<T> for EditoastError {
    fn from(error: T) -> Self {
        Self {
            r#type: error.unique_label(),
            status: error.status(),
            message: error.to_string(),
            context: error.context(),
        }
    }
}

impl axum::response::IntoResponse for EditoastError {
    fn into_response(self) -> axum::response::Response {
        (self.status, axum::Json(self)).into_response()
    }
}

pub(in crate::views) struct OpenApiResponse {
    pub(in crate::views) label: &'static str,
    pub(in crate::views) status: http::StatusCode,
    pub(in crate::views) message_template: Option<&'static str>,
    pub(in crate::views) context: Vec<ContextEntry>,
}

pub(in crate::views) struct ContextEntry {
    pub(in crate::views) key: &'static str,
    pub(in crate::views) schema: RefOr<Schema>,
}

impl OpenApiResponse {
    fn as_schema(&self) -> RefOr<Schema> {
        let context = self
            .context
            .iter()
            .fold(ObjectBuilder::new(), |builder, entry| {
                builder
                    .property(entry.key.to_owned(), entry.schema.clone())
                    .required(entry.key.to_owned())
            })
            .build();
        let unique_label = format!("editoast:{}", self.label);
        RefOr::T(Schema::Object(
            ObjectBuilder::new()
                .description(self.message_template)
                .property(
                    "type",
                    ObjectBuilder::new()
                        .schema_type(SchemaType::Type(Type::String))
                        .enum_values(Some([unique_label])),
                )
                .required("type")
                .property(
                    "status",
                    ObjectBuilder::new()
                        .schema_type(SchemaType::Type(Type::Integer))
                        .format(Some(SchemaFormat::KnownFormat(KnownFormat::Int32)))
                        .enum_values(Some([self.status.as_u16()])),
                )
                .required("status")
                .property(
                    "message",
                    ObjectBuilder::new().schema_type(SchemaType::Type(Type::String)),
                )
                .required("message")
                .property("context", RefOr::T(Schema::Object(context)))
                .required("context")
                .build(),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use editoast_derive::ViewError;

    impl EditoastError {
        fn new(r#type: &str, status: u16, message: &str) -> Self {
            Self {
                r#type: r#type.to_string(),
                status: http::StatusCode::from_u16(status).unwrap(),
                message: message.to_string(),
                context: Default::default(),
            }
        }

        fn context(mut self, key: &str, value: impl serde::Serialize) -> Self {
            self.context
                .insert(key.to_string(), serde_json::to_value(value).unwrap());
            self
        }
    }

    #[test]
    fn generic_view_error() {
        #[derive(Debug, thiserror::Error, ViewError)]
        #[error("{detail}: {name}")]
        #[view_error(status = BAD_REQUEST)]
        struct Generic<'a, T: std::fmt::Display + std::fmt::Debug> {
            name: &'a str,
            detail: T,
        }

        assert_eq!(
            EditoastError::from(Generic {
                name: "request",
                detail: "invalid".to_owned(),
            }),
            EditoastError::new("editoast:generic", 400, "invalid: request")
        );
    }

    #[test]
    fn forwarded_generic_view_error() {
        #[derive(Debug, thiserror::Error, ViewError)]
        #[error("{detail}: {value}")]
        #[view_error(path = inner, status = IM_A_TEAPOT)]
        struct Inner<'a, T: std::fmt::Display + std::fmt::Debug> {
            detail: &'a str,
            value: T,
        }

        #[derive(Debug, thiserror::Error, ViewError)]
        #[error(transparent)]
        struct Wrapper<'a, T: std::fmt::Display + std::fmt::Debug>(#[view_error] Inner<'a, T>);

        assert_eq!(
            EditoastError::from(Wrapper(Inner {
                detail: "forwarded",
                value: "value".to_owned(),
            })),
            EditoastError::new("editoast:inner", 418, "forwarded: value")
        );
    }

    mod unit_struct {
        use super::*;

        use pretty_assertions::assert_eq;

        #[test]
        fn default() {
            #[derive(Debug, thiserror::Error, ViewError)]
            #[error("ohno")]
            struct Unit;

            assert_eq!(
                EditoastError::from(Unit),
                EditoastError::new("editoast:unit", 500, "ohno")
            );
        }

        #[test]
        fn attributes() {
            #[derive(Debug, thiserror::Error, ViewError)]
            #[error("ohno")]
            #[view_error(path = custom, status = NOT_FOUND, context)]
            struct Unit;

            assert_eq!(
                EditoastError::from(Unit),
                EditoastError::new("editoast:custom", 404, "ohno")
            );
        }
    }

    mod newtype {
        use super::*;

        use pretty_assertions::assert_eq;

        #[test]
        fn attributes_and_context() {
            #[derive(Debug, thiserror::Error, ViewError)]
            #[error("value: {0}")]
            #[view_error(path = custom, status = UNAUTHORIZED, context)]
            struct Newtype(String);

            assert_eq!(
                EditoastError::from(Newtype("foo".to_owned())),
                EditoastError::new("editoast:custom", 401, "value: foo").context("0", "foo")
            );
        }

        #[test]
        fn transparent_source_is_excluded_from_context() {
            #[derive(Debug, thiserror::Error, ViewError)]
            #[error(transparent)]
            #[view_error(context)]
            struct Transparent(#[from] std::io::Error);

            assert_eq!(
                EditoastError::from(Transparent(std::io::Error::other("io failure"))),
                EditoastError::new("editoast:transparent", 500, "io failure")
            );
        }

        #[test]
        fn forwarded_view_error() {
            #[derive(Debug, thiserror::Error, ViewError)]
            #[error("inner error: {detail}")]
            #[view_error(path = inner, status = IM_A_TEAPOT, context)]
            struct InnerError {
                detail: String,
            }

            #[derive(Debug, thiserror::Error, ViewError)]
            #[error(transparent)]
            struct Wrapper(#[view_error] InnerError);

            assert_eq!(
                EditoastError::from(Wrapper(InnerError {
                    detail: "forwarded".to_owned(),
                })),
                EditoastError::new("editoast:inner", 418, "inner error: forwarded")
                    .context("detail", "forwarded")
            );
        }

        #[test]
        fn forwarded_view_error_preserves_variant_label() {
            #[derive(Debug, thiserror::Error, ViewError)]
            enum Inner {
                #[error("inner variant")]
                Variant,
            }

            #[derive(Debug, thiserror::Error, ViewError)]
            #[error(transparent)]
            struct Wrapper(#[view_error] Inner);

            assert_eq!(
                EditoastError::from(Wrapper(Inner::Variant)),
                EditoastError::new("editoast:inner:variant", 500, "inner variant")
            );
        }
    }

    mod tuple {
        use super::*;

        use pretty_assertions::assert_eq;

        #[test]
        fn context() {
            #[derive(Debug, thiserror::Error, ViewError)]
            #[error("tuple: {0}, {1}")]
            #[view_error(path = custom, status = BAD_REQUEST, context)]
            struct Tuple(String, u32);

            assert_eq!(
                EditoastError::from(Tuple("foo".to_string(), 42)),
                EditoastError::new("editoast:custom", 400, "tuple: foo, 42")
                    .context("0", "foo")
                    .context("1", 42)
            );
        }

        #[test]
        fn source_is_excluded_from_context() {
            #[derive(Debug, thiserror::Error, ViewError)]
            #[error("tuple error: {1}")]
            #[view_error(context)]
            struct Tuple(#[source] std::io::Error, String);

            assert_eq!(
                EditoastError::from(Tuple(
                    std::io::Error::other("io failure"),
                    "context".to_owned(),
                )),
                EditoastError::new("editoast:tuple", 500, "tuple error: context")
                    .context("1", "context")
            );
        }

        #[test]
        fn forwarded_view_error_with_additional_field() {
            #[derive(Debug, thiserror::Error, ViewError)]
            #[error("inner error: {detail}")]
            #[view_error(path = inner, status = IM_A_TEAPOT, context)]
            struct InnerError {
                detail: String,
            }

            #[derive(Debug, thiserror::Error, ViewError)]
            #[error("{0}")]
            struct Wrapper(#[view_error] InnerError, String);

            assert_eq!(
                EditoastError::from(Wrapper(
                    InnerError {
                        detail: "forwarded".to_owned(),
                    },
                    "ignored".to_owned(),
                )),
                EditoastError::new("editoast:inner", 418, "inner error: forwarded")
                    .context("detail", "forwarded")
            );
        }
    }

    mod named {
        use super::*;

        use pretty_assertions::assert_eq;

        #[test]
        fn attributes_and_context() {
            #[derive(Debug, thiserror::Error, ViewError)]
            #[error("incident {incident_id}: {cause}; fix: {fix}")]
            #[view_error(path = custom, status = SERVICE_UNAVAILABLE, context)]
            struct Named {
                cause: String,
                fix: String,
                incident_id: u64,
            }

            assert_eq!(
                EditoastError::from(Named {
                    cause: "failure".to_owned(),
                    fix: "retry".to_owned(),
                    incident_id: 42,
                }),
                EditoastError::new("editoast:custom", 503, "incident 42: failure; fix: retry",)
                    .context("cause", "failure")
                    .context("fix", "retry")
                    .context("incident_id", 42)
            );
        }

        #[test]
        fn implicit_source_is_excluded_from_context() {
            #[derive(Debug, thiserror::Error, ViewError)]
            #[error("named error: {context}")]
            #[view_error(context)]
            struct Named {
                source: std::io::Error,
                context: String,
            }

            assert_eq!(
                EditoastError::from(Named {
                    source: std::io::Error::other("io failure"),
                    context: "details".to_owned(),
                }),
                EditoastError::new("editoast:named", 500, "named error: details")
                    .context("context", "details")
            );
        }

        #[test]
        fn forwarded_view_error_with_additional_field() {
            #[derive(Debug, thiserror::Error, ViewError)]
            #[error("inner error: {detail}")]
            #[view_error(path = inner, status = IM_A_TEAPOT, context)]
            struct InnerError {
                detail: String,
            }

            #[derive(Debug, thiserror::Error, ViewError)]
            #[error("{inner}")]
            struct Wrapper {
                #[view_error]
                inner: InnerError,
                ignored: String,
            }

            assert_eq!(
                EditoastError::from(Wrapper {
                    inner: InnerError {
                        detail: "forwarded".to_owned(),
                    },
                    ignored: "ignored".to_owned(),
                }),
                EditoastError::new("editoast:inner", 418, "inner error: forwarded")
                    .context("detail", "forwarded")
            );
        }
    }

    mod enums {
        use super::*;

        mod c_like {
            use super::*;

            use pretty_assertions::assert_eq;

            #[test]
            fn variants() {
                #[derive(Debug, thiserror::Error, ViewError)]
                #[view_error(path = ColorErrors)]
                enum Color {
                    #[error("red")]
                    #[view_error(path = RED_ERROR)]
                    Red,
                    #[error("green")]
                    Green,
                    #[error("blue")]
                    BlueError,
                }

                assert_eq!(
                    EditoastError::from(Color::Red),
                    EditoastError::new("editoast:color:red", 500, "red")
                );
                assert_eq!(
                    EditoastError::from(Color::Green),
                    EditoastError::new("editoast:color:green", 500, "green")
                );
                assert_eq!(
                    EditoastError::from(Color::BlueError),
                    EditoastError::new("editoast:color:blue", 500, "blue")
                );
            }
        }

        mod mixed {
            use super::*;

            use pretty_assertions::assert_eq;

            #[test]
            fn variants() {
                #[derive(Debug, thiserror::Error, ViewError)]
                #[view_error(path = mixed, context)]
                enum Mixed {
                    #[error("unit")]
                    #[view_error(path = custom_unit)]
                    Unit,
                    #[error("newtype: {0}")]
                    #[view_error(status = BAD_REQUEST)]
                    Newtype(String),
                    #[error("tuple: {0}, {1}")]
                    Tuple(String, u32),
                    #[error("incident {incident_id}: {cause}")]
                    Rich { cause: String, incident_id: u64 },
                }

                assert_eq!(
                    EditoastError::from(Mixed::Unit),
                    EditoastError::new("editoast:mixed:custom_unit", 500, "unit")
                );
                assert_eq!(
                    EditoastError::from(Mixed::Newtype("foo".to_owned())),
                    EditoastError::new("editoast:mixed:newtype", 400, "newtype: foo")
                        .context("0", "foo")
                );
                assert_eq!(
                    EditoastError::from(Mixed::Tuple("foo".to_owned(), 42)),
                    EditoastError::new("editoast:mixed:tuple", 500, "tuple: foo, 42")
                        .context("0", "foo")
                        .context("1", 42)
                );
                assert_eq!(
                    EditoastError::from(Mixed::Rich {
                        cause: "failure".to_owned(),
                        incident_id: 42,
                    }),
                    EditoastError::new("editoast:mixed:rich", 500, "incident 42: failure")
                        .context("cause", "failure")
                        .context("incident_id", 42)
                );
            }

            #[test]
            fn sources_are_excluded_from_context() {
                #[derive(Debug, thiserror::Error, ViewError)]
                #[view_error(context)]
                enum Sources {
                    #[error("implicit source: {context}")]
                    Implicit {
                        source: std::io::Error,
                        context: String,
                    },
                    #[error("explicit source: {context}")]
                    Explicit {
                        #[source]
                        error: std::io::Error,
                        context: String,
                    },
                    #[error("from: {0}")]
                    From(#[from] std::io::Error),
                    #[error(transparent)]
                    Transparent(std::io::Error),
                }

                assert_eq!(
                    EditoastError::from(Sources::Implicit {
                        source: std::io::Error::other("io failure"),
                        context: "details".to_owned(),
                    }),
                    EditoastError::new(
                        "editoast:sources:implicit",
                        500,
                        "implicit source: details",
                    )
                    .context("context", "details")
                );
                assert_eq!(
                    EditoastError::from(Sources::Explicit {
                        error: std::io::Error::other("io failure"),
                        context: "details".to_owned(),
                    }),
                    EditoastError::new(
                        "editoast:sources:explicit",
                        500,
                        "explicit source: details",
                    )
                    .context("context", "details")
                );
                assert_eq!(
                    EditoastError::from(Sources::From(std::io::Error::other("io failure"))),
                    EditoastError::new("editoast:sources:from", 500, "from: io failure")
                );
                assert_eq!(
                    EditoastError::from(Sources::Transparent(std::io::Error::other("io failure"))),
                    EditoastError::new("editoast:sources:transparent", 500, "io failure")
                );
            }

            #[test]
            fn derive_more_conversion_is_not_a_source() {
                #[derive(Debug, thiserror::Error, serde::Serialize, utoipa::ToSchema)]
                #[error("conversion error: {0}")]
                struct ConversionError(String);

                #[derive(Debug, thiserror::Error, ViewError, derive_more::From)]
                #[view_error(context)]
                enum Error {
                    #[error("derive_more: {0}")]
                    #[from(ConversionError)]
                    DeriveMore(ConversionError),
                }

                assert_eq!(
                    EditoastError::from(Error::DeriveMore(ConversionError("details".to_owned()))),
                    EditoastError::new(
                        "editoast:error:derive_more",
                        500,
                        "derive_more: conversion error: details",
                    )
                    .context("0", "details")
                );
            }

            #[test]
            fn forwarded_view_errors() {
                #[derive(Debug, thiserror::Error, ViewError)]
                #[error("inner error: {detail}")]
                #[view_error(path = inner, status = IM_A_TEAPOT, context)]
                struct InnerError {
                    detail: String,
                }

                #[derive(Debug, thiserror::Error, ViewError)]
                #[view_error(context)]
                enum Wrapper {
                    #[error(transparent)]
                    Transparent(#[view_error] InnerError),
                    #[error("{0}")]
                    From(
                        #[from]
                        #[view_error]
                        InnerError,
                    ),
                    #[error("{inner}")]
                    Source {
                        #[source]
                        #[view_error]
                        inner: InnerError,
                    },
                    #[error("{0}")]
                    Plain(#[view_error] InnerError),
                    #[error("{0}")]
                    Tuple(#[view_error] InnerError, String),
                    #[error("{inner}")]
                    Named {
                        #[view_error]
                        inner: InnerError,
                        ignored: String,
                    },
                    #[error("own error: {detail}")]
                    #[view_error(status = BAD_REQUEST)]
                    Own { detail: String },
                }

                assert_eq!(
                    EditoastError::from(Wrapper::Transparent(InnerError {
                        detail: "transparent".to_owned(),
                    })),
                    EditoastError::new("editoast:inner", 418, "inner error: transparent")
                        .context("detail", "transparent")
                );
                assert_eq!(
                    EditoastError::from(Wrapper::From(InnerError {
                        detail: "from".to_owned(),
                    })),
                    EditoastError::new("editoast:inner", 418, "inner error: from")
                        .context("detail", "from")
                );
                assert_eq!(
                    EditoastError::from(Wrapper::Source {
                        inner: InnerError {
                            detail: "source".to_owned(),
                        },
                    }),
                    EditoastError::new("editoast:inner", 418, "inner error: source")
                        .context("detail", "source")
                );
                assert_eq!(
                    EditoastError::from(Wrapper::Plain(InnerError {
                        detail: "plain".to_owned(),
                    })),
                    EditoastError::new("editoast:inner", 418, "inner error: plain")
                        .context("detail", "plain")
                );
                assert_eq!(
                    EditoastError::from(Wrapper::Tuple(
                        InnerError {
                            detail: "tuple".to_owned(),
                        },
                        "ignored".to_owned(),
                    )),
                    EditoastError::new("editoast:inner", 418, "inner error: tuple")
                        .context("detail", "tuple")
                );
                assert_eq!(
                    EditoastError::from(Wrapper::Named {
                        inner: InnerError {
                            detail: "named".to_owned(),
                        },
                        ignored: "ignored".to_owned(),
                    }),
                    EditoastError::new("editoast:inner", 418, "inner error: named")
                        .context("detail", "named")
                );
                assert_eq!(
                    EditoastError::from(Wrapper::Own {
                        detail: "details".to_owned(),
                    }),
                    EditoastError::new("editoast:wrapper:own", 400, "own error: details",)
                        .context("detail", "details")
                );
            }
        }
    }
}
