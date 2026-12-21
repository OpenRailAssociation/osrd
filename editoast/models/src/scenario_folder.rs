use editoast_derive::Model;
use jiff::Timestamp;
use serde::Deserialize;
use serde::Serialize;
use utoipa::ToSchema;

use crate::tags::Tags;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Model, ToSchema)]
#[model(table = database::tables::scenario_folder)]
#[model(gen(ops = crud, list))]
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
