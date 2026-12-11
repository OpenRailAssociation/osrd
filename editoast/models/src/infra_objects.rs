use std::collections::HashSet;
use std::ops::Deref;
use std::ops::DerefMut;

use editoast_derive::Model;
use serde::Deserialize;
use serde::Serialize;

use crate::prelude::*;
use database::DbConnection;
use database::tables::*;
use schemas::primitives::ObjectType;

pub type Domestic = (String, String, Option<String>);

pub trait ModelBackedSchema: Sized {
    type Model: SchemaModel + Into<Self>;
}

pub trait SchemaModel: Model {
    type Schema: ModelBackedSchema;

    const TABLE: &'static str;
    const LAYER_TABLE: Option<&'static str>;

    /// Creates a changeset for this infra object with a random obj_id and no infra_id set
    fn new_from_schema(schema: Self::Schema) -> Changeset<Self>;

    /// Retrieve all objects of this type from the database for a given infra
    async fn find_all<C: Default + std::iter::Extend<Self> + Send>(
        conn: &mut DbConnection,
        infra_id: i64,
    ) -> Result<C, database::DatabaseError>;
}

macro_rules! infra_model {
    ($name:ident, $table:ident, $data:path) => {
        infra_model!(@ $name, $table, None, $data);
    };
    ($name:ident, $table:ident, $layer:expr, $data:path) => {
        infra_model!(@ $name, $table, Some(stringify!($layer)), $data);
    };
    (@ $name:ident, $table:ident, $layer:expr, $data:path) => {
        #[derive(Debug, Clone, Default, Serialize, Deserialize, Model)]
        #[model(table = $table)]
        #[model(preferred = (infra_id, obj_id))]
        #[model(gen(ops = crud, batch_ops = crud, list))]
        pub struct $name {
            pub id: i64,
            pub obj_id: String,
            #[model(json, column = $table::data)]
            pub schema: $data,
            pub infra_id: i64,
        }

        impl ModelBackedSchema for $data {
            type Model = $name;
        }

        impl SchemaModel for $name {
            type Schema = $data;

            const TABLE: &'static str = stringify!($table);
            const LAYER_TABLE: Option<&'static str> = $layer;

            fn new_from_schema(schema: Self::Schema) -> Changeset<Self> {
                // TODO: remove the `id` field of the schemas and replace it by
                // a `models::ObjectId` type, whose `Default` yields a new UUID
                use schemas::primitives::OSRDIdentified;
                let obj_id = schema.get_id().clone();
                Self::changeset().schema(schema).obj_id(obj_id)
            }

            async fn find_all<C: Default + std::iter::Extend<Self> + Send>(
                conn: &mut DbConnection,
                infra_id: i64,
            ) -> Result<C, database::DatabaseError> {
                use diesel::prelude::*;
                use diesel_async::RunQueryDsl;
                use futures::TryStreamExt as _;
                use $table::dsl;
                let stream = $table::table
                    .filter(dsl::infra_id.eq(infra_id))
                    .load_stream(conn.write().await.deref_mut())
                    .await?;
                Ok(futures::TryStreamExt::map_ok(stream, Self::from_row)
                    .try_collect::<C>()
                    .await?)
            }
        }

        impl $name {
            /// Converts all schemas into changesets of this infra object model
            ///
            /// Each changeset will have a random obj_id and the provided infra_id set.
            pub fn from_infra_schemas(
                infra_id: i64,
                schemas: impl IntoIterator<Item = $data>,
            ) -> Vec<Changeset<Self>> {
                schemas
                    .into_iter()
                    .map(|schema| Self::new_from_schema(schema).infra_id(infra_id))
                    .collect()
            }
        }

        impl Deref for $name {
            type Target = $data;

            fn deref(&self) -> &Self::Target {
                &self.schema
            }
        }

        impl DerefMut for $name {
            fn deref_mut(&mut self) -> &mut Self::Target {
                &mut self.schema
            }
        }

        impl AsRef<$data> for $name {
            fn as_ref(&self) -> &$data {
                &self.schema
            }
        }

        impl AsMut<$data> for $name {
            fn as_mut(&mut self) -> &mut $data {
                &mut self.schema
            }
        }

        impl From<$name> for $data {
            fn from(model: $name) -> Self {
                model.schema
            }
        }
    };
}

infra_model!(
    TrackSectionModel,
    infra_object_track_section,
    infra_layer_track_section,
    schemas::infra::TrackSection
);

infra_model!(
    BufferStopModel,
    infra_object_buffer_stop,
    infra_layer_buffer_stop,
    schemas::infra::BufferStop
);

infra_model!(
    ElectrificationModel,
    infra_object_electrification,
    infra_layer_electrification,
    schemas::infra::Electrification
);

infra_model!(
    DetectorModel,
    infra_object_detector,
    infra_layer_detector,
    schemas::infra::Detector
);

infra_model!(
    OperationalPointModel,
    infra_object_operational_point,
    infra_layer_operational_point,
    schemas::infra::OperationalPoint
);

infra_model!(RouteModel, infra_object_route, schemas::infra::Route);

infra_model!(
    SignalModel,
    infra_object_signal,
    infra_layer_signal,
    schemas::infra::Signal
);

infra_model!(
    SwitchModel,
    infra_object_switch,
    infra_layer_switch,
    schemas::infra::Switch
);

infra_model!(
    SpeedSectionModel,
    infra_object_speed_section,
    infra_layer_speed_section,
    schemas::infra::SpeedSection
);

infra_model!(
    SwitchTypeModel,
    infra_object_extended_switch_type,
    schemas::infra::SwitchType
);

infra_model!(
    NeutralSectionModel,
    infra_object_neutral_section,
    infra_layer_neutral_section,
    schemas::infra::NeutralSection
);

infra_model!(
    LevelCrossingModel,
    infra_object_level_crossing,
    infra_layer_level_crossing,
    schemas::infra::LevelCrossing
);

// Used to re-export all models in a single module for easier imports
pub mod models {
    pub use super::BufferStopModel;
    pub use super::DetectorModel;
    pub use super::ElectrificationModel;
    pub use super::LevelCrossingModel;
    pub use super::NeutralSectionModel;
    pub use super::OperationalPointModel;
    pub use super::RouteModel;
    pub use super::SignalModel;
    pub use super::SpeedSectionModel;
    pub use super::SwitchModel;
    pub use super::SwitchTypeModel;
    pub use super::TrackSectionModel;
}

pub fn get_table(object_type: &ObjectType) -> &'static str {
    match object_type {
        ObjectType::TrackSection => TrackSectionModel::TABLE,
        ObjectType::BufferStop => BufferStopModel::TABLE,
        ObjectType::Electrification => ElectrificationModel::TABLE,
        ObjectType::Detector => DetectorModel::TABLE,
        ObjectType::OperationalPoint => OperationalPointModel::TABLE,
        ObjectType::Route => RouteModel::TABLE,
        ObjectType::Signal => SignalModel::TABLE,
        ObjectType::Switch => SwitchModel::TABLE,
        ObjectType::SpeedSection => SpeedSectionModel::TABLE,
        ObjectType::SwitchType => SwitchTypeModel::TABLE,
        ObjectType::NeutralSection => NeutralSectionModel::TABLE,
        ObjectType::LevelCrossing => LevelCrossingModel::TABLE,
    }
}

/// Returns the layer table name of the given object type
///
/// Returns `None` for objects that doesn't have a layer such as routes or switch types.
pub fn get_geometry_layer_table(object_type: &ObjectType) -> Option<&'static str> {
    match object_type {
        ObjectType::TrackSection => TrackSectionModel::LAYER_TABLE,
        ObjectType::BufferStop => BufferStopModel::LAYER_TABLE,
        ObjectType::Electrification => ElectrificationModel::LAYER_TABLE,
        ObjectType::Detector => DetectorModel::LAYER_TABLE,
        ObjectType::OperationalPoint => OperationalPointModel::LAYER_TABLE,
        ObjectType::Route => RouteModel::LAYER_TABLE,
        ObjectType::Signal => SignalModel::LAYER_TABLE,
        ObjectType::Switch => SwitchModel::LAYER_TABLE,
        ObjectType::SpeedSection => SpeedSectionModel::LAYER_TABLE,
        ObjectType::SwitchType => SwitchTypeModel::LAYER_TABLE,
        ObjectType::NeutralSection => NeutralSectionModel::LAYER_TABLE,
        ObjectType::LevelCrossing => LevelCrossingModel::LAYER_TABLE,
    }
}

impl OperationalPointModel {
    /// Retrieve a list of operational points from the database
    #[tracing::instrument(skip(conn), err)]
    pub async fn retrieve_from_uic(
        conn: &mut DbConnection,
        infra_id: i64,
        uic: &[u32],
    ) -> Result<Vec<Self>, database::DatabaseError> {
        use database::tables::infra_object_operational_point::dsl;
        use diesel::dsl::sql;
        use diesel::prelude::*;
        use diesel::sql_types::*;
        #[expect(
            clippy::unused_trait_names,
            reason = "if not in scope, collides with `diesel::prelude::RunQueryDsl`"
        )]
        use diesel_async::RunQueryDsl;

        if uic.is_empty() {
            // We know the result of the SQL query is going to be empty, avoid sending it.
            return Ok(Vec::new());
        }

        let uic: Vec<i64> = uic.iter().map(|&u| i64::from(u)).collect();

        Ok(dsl::infra_object_operational_point
            .filter(dsl::infra_id.eq(infra_id))
            .filter(sql::<Nullable<BigInt>>("NULLIF(data->>'uic', 'null')::int").eq_any(uic))
            .load(&mut conn.write().await)
            .await?
            .into_iter()
            .map(Self::from_row)
            .collect())
    }

    #[tracing::instrument(skip(conn), err)]
    pub async fn retrieve_from_domestics(
        conn: &mut DbConnection,
        infra_id: i64,
        domestics: &[Domestic],
    ) -> Result<Vec<Self>, database::DatabaseError> {
        use database::tables::infra_object_operational_point::dsl;
        use diesel::dsl::sql;
        use diesel::prelude::*;
        use diesel::sql_types::*;
        #[expect(
            clippy::unused_trait_names,
            reason = "if not in scope, collides with `diesel::prelude::RunQueryDsl`"
        )]
        use diesel_async::RunQueryDsl;

        if domestics.is_empty() {
            // We know the result of the SQL query is going to be empty, avoid sending it.
            return Ok(Vec::new());
        }
        let mut query = dsl::infra_object_operational_point.into_boxed();
        for (country_code, main_code, secondary_code) in domestics {
            query = query.or_filter(
                dsl::infra_id.eq(infra_id).and(
                    sql::<Text>("data->>'main_code'").eq(main_code).and(
                        sql::<Text>("data->>'country_code'").eq(country_code).and(
                            // `IS NOT DISTINCT FROM` so that a missing secondary code matches one
                            sql::<Nullable<Text>>("data->>'secondary_code'")
                                .is_not_distinct_from(secondary_code),
                        ),
                    ),
                ),
            )
        }
        Ok(query
            .load(&mut conn.write().await)
            .await?
            .into_iter()
            .map(Self::from_row)
            .collect())
    }

    /// Retrieve the list of operational points that match the given (object) IDs
    ///
    /// Use this instead of [`OperationalPointModel::retrieve_batch_unchecked`]
    /// when all the operational points are known to be in the same infra.
    #[tracing::instrument(skip(conn), err)]
    pub async fn retrieve_from_ids(
        conn: &mut DbConnection,
        infra_id: i64,
        ids: &[String],
    ) -> Result<Vec<Self>, database::DatabaseError> {
        use database::tables::infra_object_operational_point::dsl;
        use diesel::prelude::*;
        #[expect(
            clippy::unused_trait_names,
            reason = "if not in scope, collides with `diesel::prelude::RunQueryDsl`"
        )]
        use diesel_async::RunQueryDsl;

        if ids.is_empty() {
            // We know the result of the SQL query is going to be empty, avoid sending it.
            return Ok(Vec::new());
        }

        Ok(dsl::infra_object_operational_point
            .filter(dsl::infra_id.eq(infra_id))
            .filter(dsl::obj_id.eq_any(ids))
            .load(&mut conn.write().await)
            .await?
            .into_iter()
            .map(Self::from_row)
            .collect())
    }
}

impl TrackSectionModel {
    /// Checks the existence of a list of track section ids.
    /// Returns only existing ids.
    #[tracing::instrument(skip(conn), err)]
    pub async fn exists_from_ids(
        conn: &mut DbConnection,
        infra_id: i64,
        ids: &[String],
    ) -> Result<HashSet<String>, database::DatabaseError> {
        use database::tables::infra_object_track_section::dsl;
        use diesel::prelude::*;
        #[expect(
            clippy::unused_trait_names,
            reason = "if not in scope, collides with `diesel::prelude::RunQueryDsl`"
        )]
        use diesel_async::RunQueryDsl;

        if ids.is_empty() {
            // We know the result of the SQL query is going to be empty, avoid sending it.
            return Ok(Default::default());
        }

        Ok(dsl::infra_object_track_section
            .select(dsl::obj_id)
            .filter(dsl::infra_id.eq(infra_id))
            .filter(dsl::obj_id.eq_any(ids))
            .load::<String>(&mut conn.write().await)
            .await?
            .into_iter()
            .collect())
    }
}

#[cfg(test)]
mod tests_persist {
    use super::*;
    use crate::Infra;

    macro_rules! test_persist {
        ($obj:ident, $test_fn:ident) => {
            #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
            async fn $test_fn() {
                let db_pool = database::DbConnectionPool::for_tests();
                let railjson = schemas::fixtures::small_infra();
                let infra = Infra::changeset()
                    .name("small_infra".to_owned())
                    .last_railjson_version()
                    .persist(railjson, &mut db_pool.get_ok())
                    .await
                    .unwrap();
                let schemas = (0..10).map(|_| Default::default());
                let changesets = $obj::from_infra_schemas(infra.id, schemas);
                assert!(
                    $obj::create_batch::<_, Vec<_>>(&mut db_pool.get_ok(), changesets)
                        .await
                        .is_ok()
                );
            }
        };
    }

    test_persist!(TrackSectionModel, persist_track_section_model);
    test_persist!(BufferStopModel, persist_buffer_stop_model);
    test_persist!(ElectrificationModel, persist_electrification_model);
    test_persist!(DetectorModel, persist_detector_model);
    test_persist!(OperationalPointModel, persist_operational_point_model);
    test_persist!(RouteModel, persist_route_model);
    test_persist!(SignalModel, persist_signal_model);
    test_persist!(SwitchModel, persist_switch_model);
    test_persist!(SpeedSectionModel, persist_speed_section_model);
    test_persist!(SwitchTypeModel, persist_switch_type_model);
    test_persist!(NeutralSectionModel, persist_neutral_section_model);
    test_persist!(LevelCrossingModel, persist_level_crossing_model);
}

#[cfg(test)]
mod tests_retrieve {
    use std::collections::HashMap;

    use database::DbConnectionPool;
    use pretty_assertions::assert_eq;

    use super::*;
    use crate::Infra;

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn from_main_codes() {
        let db_pool = DbConnectionPool::for_tests();
        let railjson = schemas::fixtures::small_infra();
        let small_infra = Infra::changeset()
            .name("small_infra".to_owned())
            .last_railjson_version()
            .persist(railjson, &mut db_pool.get_ok())
            .await
            .unwrap();
        let domestics = vec![
            ("FR".to_string(), "MES".to_string(), Some("BV".to_string())),
            ("FR".to_string(), "WS".to_string(), Some("BV".to_string())),
        ];
        let res = OperationalPointModel::retrieve_from_domestics(
            &mut db_pool.get_ok(),
            small_infra.id,
            &domestics,
        )
        .await
        .expect("Failed to retrieve operational points");

        assert_eq!(res.len(), 2);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn from_domestics_without_secondary_code() {
        let db_pool = DbConnectionPool::for_tests();
        let railjson = schemas::fixtures::small_infra();
        let small_infra = Infra::changeset()
            .name("small_infra".to_owned())
            .last_railjson_version()
            .persist(railjson, &mut db_pool.get_ok())
            .await
            .unwrap();
        let op_without_secondary_code = schemas::infra::OperationalPoint {
            id: "No_secondary_code".into(),
            parts: vec![],
            weight: None,
            name: "No secondary code".into(),
            uic: None,
            plc: None,
            country_code: "FR".into(),
            main_code: "NOSC".into(),
            secondary_code: None,
            is_passenger_station: true,
            secondary_name: None,
            extras: HashMap::default(),
        };
        OperationalPointModel::new_from_schema(op_without_secondary_code)
            .infra_id(small_infra.id)
            .create(&mut db_pool.get_ok())
            .await
            .unwrap();
        // West_station has the `BV` secondary code, it must not match a missing one
        let domestics = vec![
            ("FR".to_string(), "NOSC".to_string(), None),
            ("FR".to_string(), "WS".to_string(), None),
        ];
        let res = OperationalPointModel::retrieve_from_domestics(
            &mut db_pool.get_ok(),
            small_infra.id,
            &domestics,
        )
        .await
        .expect("Failed to retrieve operational points");

        let ids = res.iter().map(|op| op.obj_id.as_str()).collect::<Vec<_>>();
        assert_eq!(ids, ["No_secondary_code"]);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn from_uic() {
        let db_pool = DbConnectionPool::for_tests();
        let railjson = schemas::fixtures::small_infra();
        let small_infra = Infra::changeset()
            .name("small_infra".to_owned())
            .last_railjson_version()
            .persist(railjson, &mut db_pool.get_ok())
            .await
            .unwrap();
        let uic = vec![8711, 8722];
        let res =
            OperationalPointModel::retrieve_from_uic(&mut db_pool.get_ok(), small_infra.id, &uic)
                .await
                .expect("Failed to retrieve operational points");

        assert_eq!(res.len(), 2);
    }
}
