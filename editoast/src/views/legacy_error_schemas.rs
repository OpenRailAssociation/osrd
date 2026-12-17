//! Injects legacy EditoastErrors in an OpenAPI.
//! Remove this module once `ViewError` is everywhere.

use itertools::Itertools as _;

use crate::error::ErrorDefinition;

fn error_context_to_openapi_object(error_def: &ErrorDefinition) -> utoipa::openapi::Object {
    let mut context = utoipa::openapi::Object::new();
    context.title = Some(format!("{}Context", error_def.get_schema_name()));
    // We write openapi properties by alpha order, to keep the same yml file
    for prop_name in error_def.get_context().keys().sorted() {
        let prop_type = &error_def.get_context()[prop_name];
        let utoipa_type = match prop_type.as_ref() {
            "bool" => utoipa::openapi::schema::Type::Boolean,
            "isize" | "i8" | "i16" | "i32" | "i64" | "usize" | "u8" | "u16" | "u32" | "u64" => {
                utoipa::openapi::schema::Type::Integer
            }
            "f8" | "f16" | "f32" | "f64" => utoipa::openapi::schema::Type::Number,
            "Vec" => utoipa::openapi::schema::Type::Array,
            "char" | "String" => utoipa::openapi::schema::Type::String,
            _ => utoipa::openapi::schema::Type::Object,
        };
        context.properties.insert(
            prop_name.clone(),
            utoipa::openapi::ObjectBuilder::new()
                .schema_type(utoipa::openapi::schema::SchemaType::Type(utoipa_type))
                .into(),
        );
        context.required.push(prop_name.clone());
    }
    context
}

// Add errors in openapi schema
pub(crate) fn add_legacy_error_schemas(openapi: &mut utoipa::openapi::OpenApi) {
    // Building the generic editoast error
    let mut editoast_error = utoipa::openapi::OneOf::new();
    editoast_error.description = Some("Generated error type for Editoast".to_string());
    editoast_error.discriminator = Some(utoipa::openapi::Discriminator::new("type"));

    // Adding all error type to openapi
    // alpha sorted by name, to keep the same file (there is no order guarantee with inventory)
    let mut errors: Vec<&ErrorDefinition> = vec![];
    for error_def in inventory::iter::<ErrorDefinition> {
        errors.push(error_def);
    }
    errors.sort_by(|a, b| a.namespace.cmp(b.namespace).then(a.id.cmp(b.id)));
    for error_def in errors {
        openapi.components.as_mut().unwrap().schemas.insert(
            error_def.get_schema_name(),
            utoipa::openapi::ObjectBuilder::new()
                .property(
                    "type",
                    utoipa::openapi::ObjectBuilder::new()
                        .schema_type(utoipa::openapi::schema::SchemaType::Type(
                            utoipa::openapi::schema::Type::String,
                        ))
                        .enum_values(Some([error_def.id])),
                )
                .property(
                    "status",
                    utoipa::openapi::ObjectBuilder::new()
                        .schema_type(utoipa::openapi::schema::SchemaType::Type(
                            utoipa::openapi::schema::Type::Integer,
                        ))
                        .enum_values(Some([error_def.status])),
                )
                .property(
                    "message",
                    utoipa::openapi::ObjectBuilder::new().schema_type(
                        utoipa::openapi::schema::SchemaType::Type(
                            utoipa::openapi::schema::Type::String,
                        ),
                    ),
                )
                .property("context", error_context_to_openapi_object(error_def))
                .required("type")
                .required("status")
                .required("message")
                .into(),
        );

        // Adding the ref of the error to the generic error
        editoast_error.items.push(
            utoipa::openapi::Ref::new(format!(
                "#/components/schemas/{}",
                error_def.get_schema_name()
            ))
            .into(),
        );
    }

    // Adding generic error to openapi
    openapi.components.as_mut().unwrap().schemas.insert(
        String::from("EditoastError"),
        utoipa::openapi::OneOfBuilder::from(editoast_error).into(),
    );
}
