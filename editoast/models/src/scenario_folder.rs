use std::ops::DerefMut as _;

use database::DbConnection;
use diesel::QueryableByName;
use diesel::sql_query;
use diesel::sql_types::BigInt;
use diesel::sql_types::Text;
use diesel_async::RunQueryDsl as _;
use editoast_derive::Model;
use jiff::Timestamp;
use serde::Deserialize;
use serde::Serialize;
use utoipa::ToSchema;

use crate::tags::Tags;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Model, ToSchema)]
#[model(table = database::tables::scenario_folder)]
#[model(gen(ops = crud, list))]
#[model(error(update = Error))]
pub struct ScenarioFolder {
    pub id: i64,
    pub name: String,
    pub created_at: Timestamp,
    pub created_by: Option<i64>,
    #[model(remote = "Vec<Option<String>>")]
    pub tags: Tags,
    pub parent_id: Option<i64>,
    pub image_id: Option<i64>,
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("A folder cannot be its own ancestor")]
    ParentCycle,
    #[error(transparent)]
    Database(crate::Error),
}

impl From<crate::Error> for Error {
    fn from(e: crate::Error) -> Self {
        match e {
            crate::Error::CheckViolation { constraint }
                if constraint == "scenario_folder_parent_cycle" =>
            {
                Self::ParentCycle
            }
            e => Self::Database(e),
        }
    }
}

impl ScenarioFolder {
    pub async fn path(&self, conn: &mut DbConnection) -> Result<String, database::DatabaseError> {
        #[derive(QueryableByName)]
        struct ScenarioFolderPath {
            #[diesel(sql_type = Text)]
            path: String,
        }

        let ScenarioFolderPath { path } = sql_query(include_str!(
            "scenario_folder/sql/get_scenario_folder_path.sql"
        ))
        .bind::<BigInt, _>(self.id)
        .get_result(conn.write().await.deref_mut())
        .await?;
        Ok(path)
    }
}
