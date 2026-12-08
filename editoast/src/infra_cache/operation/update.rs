use std::ops::DerefMut as _;

use database::DbConnection;
use diesel::QueryableByName;
use diesel::result::Error as DieselError;
use diesel::sql_query;
use diesel::sql_types::BigInt;
use diesel::sql_types::Json;
use diesel::sql_types::Jsonb;
use diesel::sql_types::Text;
#[expect(
    clippy::unused_trait_names,
    reason = "if not in scope, collides with `diesel::prelude::RunQueryDsl`"
)]
use diesel_async::RunQueryDsl;
use json_patch::Patch;
use schemas::infra::InfraObject;
use schemas::primitives::OSRDIdentified as _;
use schemas::primitives::ObjectType;
use serde::Deserialize;
use serde::Serialize;
use serde_json::Value;
use serde_json::from_value;
use serde_json::json;

use super::OperationError;
use models::infra_objects::get_table;

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize, utoipa::ToSchema)]
#[serde(deny_unknown_fields)]
pub struct UpdateOperation {
    pub obj_id: String,
    pub obj_type: ObjectType,
    #[schema(inline)]
    pub railjson_patch: Patch,
}

impl UpdateOperation {
    pub async fn apply(
        &self,
        infra_id: i64,
        conn: &mut DbConnection,
    ) -> Result<InfraObject, OperationError> {
        // Load object

        let mut obj: DataObject = match sql_query(format!(
            "SELECT data FROM {} WHERE infra_id = $1 AND obj_id = $2",
            get_table(&self.obj_type)
        ))
        .bind::<BigInt, _>(infra_id)
        .bind::<Text, _>(&self.obj_id)
        .get_result(conn.write().await.deref_mut())
        .await
        {
            Ok(obj) => obj,
            Err(DieselError::NotFound) => {
                return Err(OperationError::ObjectNotFound {
                    obj_id: self.obj_id.clone(),
                    infra_id,
                });
            }
            Err(err) => return Err(err.into()),
        };

        // Apply and check patch
        let railjson_obj = obj.patch_and_check(self)?;

        // Save new object
        match sql_query(format!(
            "UPDATE {} SET data = $1 WHERE infra_id = $2 AND obj_id = $3",
            get_table(&self.obj_type)
        ))
        .bind::<Json, _>(obj.data)
        .bind::<BigInt, _>(infra_id)
        .bind::<Text, _>(&self.obj_id)
        .execute(conn.write().await.deref_mut())
        .await
        {
            Ok(1) => Ok(railjson_obj),
            Ok(_) => Err(OperationError::ObjectNotFound {
                obj_id: self.obj_id.clone(),
                infra_id,
            }),
            Err(err) => Err(err.into()),
        }
    }
}

#[derive(QueryableByName)]
struct DataObject {
    #[diesel(sql_type = Jsonb)]
    data: Value,
}

impl DataObject {
    /// This function will patch the data object given an update operation.
    /// It will also check that the id of the id of the object is untouched and that the resulted data is valid.
    pub fn patch_and_check(
        &mut self,
        update: &UpdateOperation,
    ) -> Result<InfraObject, OperationError> {
        json_patch::patch(&mut self.data, &update.railjson_patch).map_err(|err| {
            OperationError::InvalidPatch {
                error: err.to_string(),
            }
        })?;

        let value = json!({
            "railjson": self.data,
            "obj_type": update.obj_type.to_string(),
        });

        let obj_railjson = match from_value::<InfraObject>(value) {
            Ok(obj) => obj,
            Err(err) => {
                return Err(OperationError::InvalidPatch {
                    error: err.to_string(),
                });
            }
        };

        if obj_railjson.get_id() != &update.obj_id {
            return Err(OperationError::ModifyId);
        }

        Ok(obj_railjson)
    }
}

#[cfg(test)]
mod tests {
    use approx::assert_relative_eq;
    use diesel::sql_query;
    use diesel::sql_types::Double;
    use diesel::sql_types::Text;
    #[expect(
        clippy::unused_trait_names,
        reason = "if not in scope, collides with `diesel::prelude::RunQueryDsl`"
    )]
    use diesel_async::RunQueryDsl;
    use pretty_assertions::assert_eq;

    use database::DbConnection;
    use models::Infra;
    use models::prelude::*;
    use schemas::infra::InfraObject;
    use schemas::infra::Signal;
    use schemas::infra::SpeedSection;
    use schemas::infra::Switch;
    use schemas::primitives::OSRDObject;
    use serde_json::from_str;
    use std::ops::DerefMut as _;

    use super::UpdateOperation;
    use crate::infra_cache::operation::OperationError;
    use crate::infra_cache::operation::create::apply_create_operation;
    use database::DbConnectionPool;
    use schemas::infra::TrackSection;
    use schemas::primitives::OSRDIdentified as _;
    use schemas::primitives::ObjectType;

    async fn create_empty_infra(conn: &mut DbConnection) -> Infra {
        Infra::changeset()
            .name("empty_infra".to_owned())
            .last_railjson_version()
            .create(conn)
            .await
            .expect("Failed to create empty infra")
    }

    async fn create_infra_object<T>(
        conn: &mut DbConnection,
        infra_id: i64,
        object: T,
    ) -> InfraObject
    where
        T: Into<InfraObject> + OSRDObject,
    {
        let object_type = object.get_type();
        let railjson_object: InfraObject = object.into();
        let result = apply_create_operation(&railjson_object, infra_id, conn).await;
        assert!(result.is_ok(), "Failed to create a {object_type}");
        railjson_object
    }

    #[derive(QueryableByName)]
    struct Value {
        #[diesel(sql_type = Double)]
        val: f64,
    }

    #[derive(QueryableByName)]
    struct Label {
        #[diesel(sql_type = Text)]
        label: String,
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn valid_update_track() {
        let db_pool = DbConnectionPool::for_tests();
        let infra = create_empty_infra(&mut db_pool.get_ok()).await;
        let track =
            create_infra_object(&mut db_pool.get_ok(), infra.id, TrackSection::default()).await;
        let update_track = UpdateOperation {
            obj_id: track.get_id().clone(),
            obj_type: ObjectType::TrackSection,
            railjson_patch: from_str(
                r#"[
                    { "op": "replace", "path": "/length", "value": 80.0 }
                  ]"#,
            )
            .unwrap(),
        };

        assert!(
            update_track
                .apply(infra.id, &mut db_pool.get_ok())
                .await
                .is_ok()
        );

        let updated_length = sql_query(format!(
                "SELECT (data->>'length')::float as val FROM infra_object_track_section WHERE obj_id = '{}' AND infra_id = {}",
                track.get_id(),
                infra.id
            ))
            .get_result::<Value>(db_pool.get_ok().write().await.deref_mut()).await.unwrap();

        assert_relative_eq!(updated_length.val, 80.0);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn invalid_update_track() {
        let db_pool = DbConnectionPool::for_tests();
        let infra = create_empty_infra(&mut db_pool.get_ok()).await;
        let track =
            create_infra_object(&mut db_pool.get_ok(), infra.id, TrackSection::default()).await;
        let update_track = UpdateOperation {
            obj_id: track.get_id().clone(),
            obj_type: ObjectType::TrackSection,
            railjson_patch: from_str(
                r#"[
                    { "op": "replace", "path": "/id", "value": "impossible_track" }
                  ]"#,
            )
            .unwrap(),
        };
        let res = update_track.apply(infra.id, &mut db_pool.get_ok()).await;

        assert!(res.is_err());
        assert!(matches!(res.unwrap_err(), OperationError::ModifyId));
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn valid_update_signal() {
        let db_pool = DbConnectionPool::for_tests();
        let infra = create_empty_infra(&mut db_pool.get_ok()).await;
        let signal = create_infra_object(&mut db_pool.get_ok(), infra.id, Signal::default()).await;
        let update_signal = UpdateOperation {
            obj_id: signal.get_id().clone(),
            obj_type: ObjectType::Signal,
            railjson_patch: from_str(
                r#"[
                    { "op": "replace", "path": "/sight_distance", "value": 15.0 }
                  ]"#,
            )
            .unwrap(),
        };

        assert!(
            update_signal
                .apply(infra.id, &mut db_pool.get_ok())
                .await
                .is_ok()
        );

        let updated_length = sql_query(format!(
                "SELECT (data->>'sight_distance')::float as val FROM infra_object_signal WHERE obj_id = '{}' AND infra_id = {}",
                signal.get_id(),
                infra.id
            ))
            .get_result::<Value>(db_pool.get_ok().write().await.deref_mut()).await.unwrap();

        assert_relative_eq!(updated_length.val, 15.0);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn valid_update_switch_extension() {
        let db_pool = DbConnectionPool::for_tests();
        let infra = create_empty_infra(&mut db_pool.get_ok()).await;
        let switch = create_infra_object(&mut db_pool.get_ok(), infra.id, Switch::default()).await;
        let update_switch = UpdateOperation {
                obj_id: switch.get_id().clone(),
                obj_type: ObjectType::Switch,
                railjson_patch: from_str(
                    r#"[
                        { "op": "add", "path": "/extensions/sncf", "value": {"label": "Switch Label"} }
                  ]"#,
                )
                .unwrap(),
            };

        assert!(
            update_switch
                .apply(infra.id, &mut db_pool.get_ok())
                .await
                .is_ok()
        );

        let updated_comment = sql_query(format!(
                "SELECT (data->'extensions'->'sncf'->>'label') as label FROM infra_object_switch WHERE obj_id = '{}' AND infra_id = {}",
                switch.get_id(),
                infra.id
            ))
            .get_result::<Label>(db_pool.get_ok().write().await.deref_mut()).await.unwrap();

        assert_eq!(updated_comment.label, "Switch Label");
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn valid_update_speed() {
        let db_pool = DbConnectionPool::for_tests();
        let infra = create_empty_infra(&mut db_pool.get_ok()).await;
        let speed =
            create_infra_object(&mut db_pool.get_ok(), infra.id, SpeedSection::default()).await;
        let update_speed = UpdateOperation {
            obj_id: speed.get_id().clone(),
            obj_type: ObjectType::SpeedSection,
            railjson_patch: from_str(
                r#"[
                        { "op": "replace", "path": "/speed_limit", "value": 80.0 }
                  ]"#,
            )
            .unwrap(),
        };

        assert!(
            update_speed
                .apply(infra.id, &mut db_pool.get_ok())
                .await
                .is_ok()
        );

        let updated_speed = sql_query(format!(
                "SELECT (data->>'speed_limit')::float as val FROM infra_object_speed_section WHERE obj_id = '{}' AND infra_id = {}",
                speed.get_id(),
                infra.id
            ))
            .get_result::<Value>(db_pool.get_ok().write().await.deref_mut()).await.unwrap();

        assert_relative_eq!(updated_speed.val, 80.0);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn wrong_id_update_track() {
        let db_pool = DbConnectionPool::for_tests();
        let infra = create_empty_infra(&mut db_pool.get_ok()).await;
        let update_track = UpdateOperation {
            obj_id: "non_existent_id".to_string(),
            obj_type: ObjectType::TrackSection,
            railjson_patch: from_str(
                r#"[
                    { "op": "replace", "path": "/length", "value": 80.0 }
                  ]"#,
            )
            .unwrap(),
        };
        let res = update_track.apply(infra.id, &mut db_pool.get_ok()).await;

        assert!(res.is_err());
        assert!(matches!(
            res.unwrap_err(),
            OperationError::ObjectNotFound { .. }
        ));
    }
}
