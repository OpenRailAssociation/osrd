use diesel::prelude::*;
use diesel::sql_query;
#[expect(
    clippy::unused_trait_names,
    reason = "if not in scope, collides with `diesel::prelude::RunQueryDsl`"
)]
use diesel_async::RunQueryDsl;
use editoast_derive::Model;
use itertools::Itertools as _;
use schemas::timetable::InnerTimetable;
use serde::Deserialize;
use serde::Serialize;
use std::collections::HashMap;
use std::ops::DerefMut as _;
use unit_system::quantities::Offset;
use unit_system::units::millisecond;
use utoipa::ToSchema;

use database::DbConnection;

use crate::Scenario;
use crate::timetable_inheritance::TimetableRanges;
use crate::timetable_type::TimetableType;

#[derive(Debug, Default, Clone, Model, Queryable, Selectable)]
#[cfg_attr(test, derive(serde::Deserialize))]
#[model(table = database::tables::timetable)]
#[model(gen(ops = crud, batch_ops = r, list))]
#[diesel(table_name = database::tables::timetable)]
pub struct Timetable {
    pub id: i64,
    pub timetable_type: TimetableType,
    /// Whether this timetable is the one of a train schedule set
    pub is_train_schedule_set: bool,
    pub catalog_entry_id: Option<i64>,
    pub name: Option<String>,
    pub description: String,
    pub published: bool,
}

impl Timetable {
    pub async fn list_inners_timetables_batch(
        conn: &mut DbConnection,
        timetable_ids: &[i64],
    ) -> Result<HashMap<i64, Vec<InnerTimetable>>, database::DatabaseError> {
        use database::tables::timetable;
        use database::tables::timetable_inheritance;

        let raw_inners: Vec<(i64, Timetable, Option<TimetableRanges>)> =
            timetable_inheritance::table
                .filter(timetable_inheritance::outer_timetable_id.eq_any(timetable_ids))
                .inner_join(
                    timetable::table
                        .on(timetable::id.eq(timetable_inheritance::inner_timetable_id)),
                )
                .order_by(timetable_inheritance::id.asc())
                .select((
                    timetable_inheritance::outer_timetable_id,
                    Timetable::as_select(),
                    timetable_inheritance::ranges,
                ))
                .load(conn.write().await.deref_mut())
                .await?;
        let inners = raw_inners
            .into_iter()
            .map(|(outer_id, timetable, ranges)| {
                (
                    outer_id,
                    InnerTimetable {
                        timetable: timetable.into(),
                        ranges: ranges.map(|ranges| ranges.0),
                    },
                )
            })
            .into_group_map();

        Ok(inners)
    }
}

impl From<Timetable> for schemas::timetable::Timetable {
    fn from(timetable: Timetable) -> Self {
        Self {
            id: timetable.id,
            timetable_type: *timetable.timetable_type,
            is_train_schedule_set: timetable.is_train_schedule_set,
            catalog_entry_id: timetable.catalog_entry_id,
            name: timetable.name,
            description: timetable.description,
            published: timetable.published,
        }
    }
}

impl Timetable {
    pub async fn train_schedules_count_batch(
        conn: &mut DbConnection,
        timetable_ids: &[i64],
    ) -> Result<HashMap<i64, u64>, database::DatabaseError> {
        use database::tables::timetable_inheritance;
        use database::tables::train_schedule;
        use diesel::dsl::count_star;

        let own_train_counts = train_schedule::table
            .filter(train_schedule::timetable_id.eq_any(timetable_ids))
            .group_by(train_schedule::timetable_id)
            .select((train_schedule::timetable_id, count_star()))
            .load(conn.write().await.deref_mut())
            .await?;

        let inherited_train_counts = timetable_inheritance::table
            .filter(timetable_inheritance::outer_timetable_id.eq_any(timetable_ids))
            .inner_join(
                train_schedule::table
                    .on(train_schedule::timetable_id.eq(timetable_inheritance::inner_timetable_id)),
            )
            .group_by(timetable_inheritance::outer_timetable_id)
            .select((timetable_inheritance::outer_timetable_id, count_star()))
            .load(conn.write().await.deref_mut())
            .await?;

        Ok(own_train_counts
            .into_iter()
            .chain(inherited_train_counts)
            .map(|(timetable_id, count): (i64, i64)| (timetable_id, count as u64))
            .into_grouping_map()
            .sum())
    }

    pub async fn gather_start_times(
        timetable_ids: Vec<i64>,
        conn: &mut DbConnection,
    ) -> Result<Vec<Offset>, database::DatabaseError> {
        use database::tables::train_schedule;

        let start_times_milliseconds = train_schedule::dsl::train_schedule
            .select(train_schedule::dsl::start_time)
            .filter(train_schedule::timetable_id.eq_any(timetable_ids))
            .load(conn.write().await.deref_mut())
            .await
            .map_err(database::DatabaseError::from)?;
        Ok(start_times_milliseconds
            .into_iter()
            .map(|s| millisecond::i64::new(s))
            .collect())
    }

    /// Deletes timetables that are neither published nor referenced by any Scenario, StdcmSearchEnvironment,
    /// SearchJourneyEnvironment or remaining Timetable
    /// Returns the number of deleted timetables
    pub async fn delete_orphaned(
        conn: &mut DbConnection,
    ) -> Result<usize, database::DatabaseError> {
        sql_query(
            "WITH RECURSIVE alive(id) AS (
                SELECT timetable.id FROM timetable
                WHERE timetable.published
                    OR EXISTS (
                        SELECT 1 FROM scenario_timetable
                        WHERE scenario_timetable.timetable_id = timetable.id
                    )
                    OR EXISTS (
                        SELECT 1 FROM stdcm_search_environment
                        WHERE stdcm_search_environment.timetable_id = timetable.id
                    )
                    OR EXISTS (
                        SELECT 1 FROM search_journey_environment_timetable
                        WHERE search_journey_environment_timetable.timetable_id = timetable.id
                    )
                UNION
                SELECT timetable_inheritance.inner_timetable_id
                FROM timetable_inheritance
                INNER JOIN alive ON alive.id = timetable_inheritance.outer_timetable_id
            )
            DELETE FROM timetable
            WHERE NOT EXISTS (SELECT 1 FROM alive WHERE alive.id = timetable.id)",
        )
        .execute(conn.write().await.deref_mut())
        .await
        .map_err(Into::into)
    }
}

#[derive(Debug, Clone, Deserialize, Serialize, ToSchema)]
pub struct TimetableSummary {
    pub id: i64,
    pub r#type: TimetableType,
    pub name: Option<String>,
}

impl TimetableSummary {
    pub async fn from_scenario(
        scenario: &Scenario,
        conn: &mut DbConnection,
    ) -> Result<Vec<Self>, database::DatabaseError> {
        use database::tables::scenario_timetable;
        use database::tables::timetable;

        let result = timetable::table
            .select((timetable::id, timetable::timetable_type, timetable::name))
            .inner_join(scenario_timetable::table)
            .filter(scenario_timetable::scenario_id.eq(scenario.id))
            .load::<(i64, TimetableType, Option<String>)>(conn.write().await.deref_mut())
            .await?
            .into_iter()
            .map(|(id, timetable_type, name)| TimetableSummary {
                id,
                r#type: timetable_type,
                name,
            })
            .collect();
        Ok(result)
    }
}
