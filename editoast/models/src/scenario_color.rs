use std::io::Write as _;
use std::str::FromStr as _;

use database::tables::sql_types;
use diesel::deserialize::FromSql;
use diesel::deserialize::FromSqlRow;
use diesel::expression::AsExpression;
use diesel::pg::Pg;
use diesel::pg::PgValue;
use diesel::serialize::Output;
use diesel::serialize::ToSql;
use serde::Deserialize;
use serde::Serialize;
use strum::Display;
use strum::EnumString;
use utoipa::ToSchema;

#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    Default,
    Serialize,
    Deserialize,
    ToSchema,
    EnumString,
    Display,
    FromSqlRow,
    AsExpression,
)]
#[diesel(sql_type = sql_types::ScenarioColor)]
#[strum(serialize_all = "SCREAMING_SNAKE_CASE")]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ScenarioColor {
    #[default]
    Grey,
    Yellow,
    Orange,
    Red,
    Blue,
    Purple,
    Green,
    Brown,
}

impl FromSql<sql_types::ScenarioColor, Pg> for ScenarioColor {
    fn from_sql(value: PgValue) -> diesel::deserialize::Result<Self> {
        let s = std::str::from_utf8(value.as_bytes()).map_err(|_| "Invalid UTF-8 data")?;
        Self::from_str(s).map_err(|_| "Unrecognized enum variant for ScenarioColor".into())
    }
}

impl ToSql<sql_types::ScenarioColor, Pg> for ScenarioColor {
    fn to_sql<'b>(&'b self, out: &mut Output<'b, '_, Pg>) -> diesel::serialize::Result {
        out.write_all(self.to_string().as_bytes())?;
        Ok(diesel::serialize::IsNull::No)
    }
}
