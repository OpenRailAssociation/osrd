use std::ops::DerefMut as _;

use diesel::prelude::*;
#[expect(
    clippy::unused_trait_names,
    reason = "if not in scope, collides with `diesel::prelude::RunQueryDsl`"
)]
use diesel_async::RunQueryDsl;
use itertools::Itertools as _;
use serde::Serialize;
use utoipa::ToSchema;

use database::DbConnection;
use database::tables::project;
use database::tables::rolling_stock;
use database::tables::scenario;
use database::tables::scenario_timetable;
use database::tables::study;
use database::tables::timetable_inheritance;
use database::tables::train_schedule;

use super::RollingStock;

#[derive(Debug, Serialize, ToSchema)]
#[cfg_attr(
    any(test, feature = "testing"),
    derive(PartialEq, Eq, PartialOrd, Ord, serde::Deserialize)
)]
pub struct ScenarioReference {
    pub project_id: i64,
    pub project_name: String,
    pub study_id: i64,
    pub study_name: String,
    pub scenario_id: i64,
    pub scenario_name: String,
}

impl From<SchedulesFromRollingStock> for ScenarioReference {
    fn from(value: SchedulesFromRollingStock) -> Self {
        let (project_id, project_name, study_id, study_name, scenario_id, scenario_name) = value;
        ScenarioReference {
            project_id,
            project_name,
            study_id,
            study_name,
            scenario_id,
            scenario_name,
        }
    }
}

type SchedulesFromRollingStock = (i64, String, i64, String, i64, String);

impl RollingStock {
    pub async fn get_usage(
        &self,
        conn: &mut DbConnection,
    ) -> Result<Vec<ScenarioReference>, database::DatabaseError> {
        let schedules: Vec<_> = train_schedule::table
            .inner_join(
                rolling_stock::table.on(train_schedule::rolling_stock_name.eq(rolling_stock::name)),
            )
            .left_join(
                timetable_inheritance::table
                    .on(train_schedule::timetable_id.eq(timetable_inheritance::inner_timetable_id)),
            )
            .inner_join(
                scenario_timetable::table
                    .on(scenario_timetable::timetable_id
                        .eq(train_schedule::timetable_id)
                        .or(timetable_inheritance::outer_timetable_id
                            .eq(scenario_timetable::timetable_id)))
                    .inner_join(
                        scenario::table
                            .on(scenario_timetable::scenario_id.eq(scenario::id))
                            .inner_join(study::table.inner_join(project::table)),
                    ),
            )
            .select((
                project::id,
                project::name,
                study::id,
                study::name,
                scenario::id,
                scenario::name,
            ))
            .filter(rolling_stock::id.eq(self.id))
            .distinct()
            .load::<SchedulesFromRollingStock>(conn.write().await.deref_mut())
            .await?;
        let schedules = schedules.into_iter().map_into().collect();
        Ok(schedules)
    }
}
