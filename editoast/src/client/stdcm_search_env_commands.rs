use clap::Args;
use clap::Subcommand;
use database::DbConnection;
use database::DbConnectionPool;
use jiff::SignedDuration;
use jiff::Timestamp;
use models::ElectricalProfileSet;
use models::Infra;
use models::TimetableInheritance;
use models::WorkScheduleGroup;
use models::prelude::*;
use models::scenario::Scenario;
use models::stdcm_search_environment::StdcmSearchEnvironment;
use models::timetable::Timetable;
use schemas::infra::OperationalPointStop;
use std::collections::HashMap;
use std::collections::HashSet;
use std::fs::File;
use std::io::BufReader;
use std::path::PathBuf;
use unit_system::units::millisecond;

#[derive(Subcommand, Debug)]
pub enum StdcmSearchEnvCommands {
    SetFromScenario(SetSTDCMSearchEnvFromScenarioArgs),
    SetFromScratch(SetSTDCMSearchEnvFromScratchArgs),
    Show,
}

pub async fn handle_stdcm_search_env_command(
    command: StdcmSearchEnvCommands,
    db_pool: DbConnectionPool,
) -> anyhow::Result<()> {
    let conn = &mut db_pool.get().await?;
    match command {
        StdcmSearchEnvCommands::SetFromScenario(args) => {
            set_stdcm_search_env_from_scenario(args, conn).await
        }
        StdcmSearchEnvCommands::SetFromScratch(args) => {
            set_stdcm_search_env_from_scratch(args, conn).await
        }
        StdcmSearchEnvCommands::Show => show_stdcm_search_env(conn).await,
    }
}

async fn check_exists<T>(
    conn: &mut DbConnection,
    object_id: i64,
    readable_name: &str,
) -> anyhow::Result<()>
where
    T: Exists<i64>,
    <T as Exists<i64>>::Error: Sync + 'static,
{
    if !T::exists(conn, object_id).await? {
        anyhow::bail!("{readable_name} not found, id: {object_id}");
    }
    Ok(())
}

fn parse_allowed_tracks(
    file_path: Option<PathBuf>,
) -> anyhow::Result<Option<HashMap<String, HashSet<String>>>> {
    match file_path {
        None => Ok(None),
        Some(allowed_tracks_path) => {
            let allowed_tracks_file = File::open(allowed_tracks_path)
                .map_err(|_| anyhow::anyhow!("allowed_tracksfile must exist"))?;

            let allowed_tracks: Option<HashMap<String, HashSet<String>>> =
                serde_json::from_reader(BufReader::new(allowed_tracks_file))
                    .map_err(|_| anyhow::anyhow!("allowed_tracks file can't be read"))?;

            Ok(allowed_tracks)
        }
    }
}

fn parse_forced_op_stops(
    file_path: Option<PathBuf>,
) -> anyhow::Result<Option<HashSet<OperationalPointStop>>> {
    match file_path {
        None => Ok(None),
        Some(forced_op_stops_path) => {
            let forced_op_stops_file = File::open(forced_op_stops_path)
                .map_err(|_| anyhow::anyhow!("forced_op_stops file must exist"))?;

            let forced_op_stops: Option<HashSet<OperationalPointStop>> =
                serde_json::from_reader(BufReader::new(forced_op_stops_file))
                    .map_err(|_| anyhow::anyhow!("forced_op_stops file can't be read"))?;

            Ok(forced_op_stops)
        }
    }
}

fn parse_speed_limit_tags(
    speed_limit_tags: Option<Vec<String>>,
) -> anyhow::Result<HashMap<String, i64>> {
    speed_limit_tags
        .unwrap_or_default()
        .iter()
        .map(|tag| match tag.split_once('|') {
            Some((key, value)) => {
                let speed_tag_name = key.to_string();
                let speed_tag_value = value.parse::<i64>().map_err(|_| {
                    anyhow::anyhow!("Failed to parse speed value as i64 in tag: {}", tag)
                })?;
                Ok((speed_tag_name, speed_tag_value))
            }
            None => anyhow::bail!("Can't parse speed limit tag, format is MA100|100: {}", tag),
        })
        .collect::<Result<HashMap<String, i64>, anyhow::Error>>()
}

#[derive(Args, Debug)]
#[command(
    about,
    long_about = "Set the current STDCM search env by copying most data from a scenario"
)]
pub struct SetSTDCMSearchEnvFromScenarioArgs {
    pub scenario_id: i64,
    #[arg(long)]
    pub work_schedule_group_id: Option<i64>,
    /// If omitted, set to the earliest train start time in the timetable
    #[arg(long)]
    pub search_window_begin: Option<Timestamp>,
    /// If omitted, set to the latest train start time in the timetable plus one day
    #[arg(long)]
    pub search_window_end: Option<Timestamp>,
    /// List of operational points
    #[arg(long, num_args = 1.., value_delimiter = ' ')]
    pub operational_points: Option<Vec<i64>>,
    /// List of operational points uuid that are filtered in the result
    #[arg(long, num_args = 1.., value_delimiter = ' ')]
    pub operational_points_id_filtered: Option<Vec<String>>,
    /// List of speed limit tags defined by tag|speed. ex: `MA100|100`
    #[arg(long, num_args = 1.., value_delimiter = ' ')]
    pub speed_limit_tags: Option<Vec<String>>,
    #[arg(long)]
    pub default_speed_limit_tag: Option<String>,
    /// Path to the file that contains the allowed tracks ids for STDCM requests
    pub allowed_tracks_json_path: Option<PathBuf>,
    /// Path to the file that contains the mandatory operational point stops
    pub forced_op_stops_json_path: Option<PathBuf>,
}

async fn set_stdcm_search_env_from_scenario(
    args: SetSTDCMSearchEnvFromScenarioArgs,
    conn: &mut DbConnection,
) -> anyhow::Result<()> {
    if let Some(work_schedule_group_id) = args.work_schedule_group_id {
        check_exists::<WorkScheduleGroup>(conn, work_schedule_group_id, "Work Schedule Group")
            .await?;
    }

    let scenario = Scenario::retrieve_or_fail(conn.clone(), args.scenario_id, || {
        anyhow::anyhow!("Scenario not found, id: {}", args.scenario_id)
    })
    .await?;

    let Some(timetable_id) = scenario.timetable_ids(conn).await?.into_iter().next() else {
        anyhow::bail!("Scenario {} is not linked to any timetable", scenario.id);
    };

    let (begin, end) = resolve_search_window(
        timetable_id,
        args.search_window_begin,
        args.search_window_end,
        conn,
    )
    .await?;

    StdcmSearchEnvironment::changeset()
        .infra_id(scenario.infra_id)
        .electrical_profile_set_id(scenario.electrical_profile_set_id)
        .work_schedule_group_id(args.work_schedule_group_id)
        .timetable_id(timetable_id)
        .search_window_begin(begin.into())
        .search_window_end(end.into())
        .enabled_from(Timestamp::now().into())
        .enabled_until((Timestamp::now() + SignedDuration::from_hours(1000 * 24)).into())
        .allowed_tracks(parse_allowed_tracks(args.allowed_tracks_json_path)?)
        .speed_limit_tags(parse_speed_limit_tags(args.speed_limit_tags)?)
        .default_speed_limit_tag(args.default_speed_limit_tag)
        .operational_points(args.operational_points.unwrap_or_default())
        .operational_points_id_filtered(args.operational_points_id_filtered.unwrap_or_default())
        .forced_op_stops(parse_forced_op_stops(args.forced_op_stops_json_path)?)
        .create(conn)
        .await?;

    println!("✅ STDCM search environment set up successfully");
    Ok(())
}

#[derive(Args, Debug)]
#[command(
    about,
    long_about = "Set the current STDCM search env by specifying each attribute"
)]
pub struct SetSTDCMSearchEnvFromScratchArgs {
    #[arg(long)]
    pub infra_id: i64,
    #[arg(long)]
    pub electrical_profile_set_id: Option<i64>,
    #[arg(long)]
    pub work_schedule_group_id: Option<i64>,
    #[arg(long)]
    pub timetable_id: i64,
    /// List of operational points
    #[arg(long, num_args = 1.., value_delimiter = ' ')]
    pub operational_points: Option<Vec<i64>>,
    /// List of operational points uuid that are filtered in the result
    #[arg(long, num_args = 1.., value_delimiter = ' ')]
    pub operational_points_id_filtered: Option<Vec<String>>,
    /// List of speed limit tags
    #[arg(long, num_args = 1.., value_delimiter = ' ')]
    pub speed_limit_tags: Option<Vec<String>>,
    #[arg(long)]
    pub default_speed_limit_tag: Option<String>,
    /// If omitted, set to the earliest train start time in the timetable
    #[arg(long)]
    pub search_window_begin: Option<Timestamp>,
    /// If omitted, set to the latest train start time in the timetable plus one day
    #[arg(long)]
    pub search_window_end: Option<Timestamp>,
    /// Path to the file that contains the allowed tracks ids for STDCM requests
    pub allowed_tracks_json_path: Option<PathBuf>,
    /// Path to the file that contains the mandatory operational point stops
    pub forced_op_stops_json_path: Option<PathBuf>,
}

async fn set_stdcm_search_env_from_scratch(
    args: SetSTDCMSearchEnvFromScratchArgs,
    conn: &mut DbConnection,
) -> anyhow::Result<()> {
    check_exists::<Timetable>(conn, args.timetable_id, "Timetable").await?;

    check_exists::<Infra>(conn, args.infra_id, "Infra").await?;

    if let Some(electrical_profile_set_id) = args.electrical_profile_set_id {
        check_exists::<ElectricalProfileSet>(
            conn,
            electrical_profile_set_id,
            "Electrical Profile Set",
        )
        .await?;
    }

    if let Some(work_schedule_group_id) = args.work_schedule_group_id {
        check_exists::<WorkScheduleGroup>(conn, work_schedule_group_id, "Work Schedule Group")
            .await?;
    }

    let (begin, end) = resolve_search_window(
        args.timetable_id,
        args.search_window_begin,
        args.search_window_end,
        conn,
    )
    .await?;

    StdcmSearchEnvironment::changeset()
        .infra_id(args.infra_id)
        .electrical_profile_set_id(args.electrical_profile_set_id)
        .work_schedule_group_id(args.work_schedule_group_id)
        .timetable_id(args.timetable_id)
        .search_window_begin(begin.into())
        .search_window_end(end.into())
        .enabled_from(Timestamp::now().into())
        .enabled_until((Timestamp::now() + SignedDuration::from_hours(1000 * 24)).into())
        .operational_points(args.operational_points.unwrap_or_default())
        .operational_points_id_filtered(args.operational_points_id_filtered.unwrap_or_default())
        .allowed_tracks(parse_allowed_tracks(args.allowed_tracks_json_path)?)
        .speed_limit_tags(parse_speed_limit_tags(args.speed_limit_tags)?)
        .default_speed_limit_tag(args.default_speed_limit_tag)
        .forced_op_stops(parse_forced_op_stops(args.forced_op_stops_json_path)?)
        .create(conn)
        .await?;

    println!("✅ STDCM search environment set up successfully");
    Ok(())
}

async fn resolve_search_window(
    timetable_id: i64,
    search_window_begin: Option<Timestamp>,
    search_window_end: Option<Timestamp>,
    conn: &mut DbConnection,
) -> anyhow::Result<(Timestamp, Timestamp)> {
    let (begin, end) = if let (Some(begin), Some(end)) = (search_window_begin, search_window_end) {
        (begin, end)
    } else {
        let timetable_ids =
            TimetableInheritance::list_timetable_ids_from_root(conn, timetable_id).await?;
        let start_times = Timetable::gather_start_times(timetable_ids, conn).await?;

        let (Some(min), Some(max)) = (
            start_times
                .iter()
                .min_by_key(|t| millisecond::i64::from(**t)),
            start_times
                .iter()
                .max_by_key(|t| millisecond::i64::from(**t)),
        ) else {
            let error_msg =
                "Timetable specified contains no train. Please fully specify search window.";
            anyhow::bail!("{error_msg}");
        };

        let begin = search_window_begin
            .unwrap_or(Timestamp::from_millisecond(millisecond::i64::from(*min)).unwrap());
        let end = search_window_end.unwrap_or(
            Timestamp::from_millisecond(millisecond::i64::from(*max)).unwrap()
                + SignedDuration::from_hours(24),
        );
        (begin, end)
    };

    if begin >= end {
        anyhow::bail!("Resolved window is empty: begin ({begin}) >= end ({end})");
    }

    Ok((begin, end))
}

async fn show_stdcm_search_env(conn: &mut DbConnection) -> anyhow::Result<()> {
    let search_env = StdcmSearchEnvironment::retrieve_latest_enabled(conn).await;
    if let Some(search_env) = search_env {
        println!("{search_env:#?}");

        let n_trains = Timetable::train_schedules_count_batch(conn, &[search_env.timetable_id])
            .await?
            .remove(&search_env.timetable_id)
            .unwrap_or_default();
        println!("🚆 Number of trains in timetable: {n_trains}");
    } else {
        println!("🔎 No STDCM search environment has been set up yet")
    };
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::str::FromStr as _;

    use crate::client::generate_temp_file;
    use crate::fixtures::create_electrical_profile_set;
    use crate::fixtures::create_empty_infra;
    use crate::fixtures::create_scenario_fixtures_set;
    use crate::fixtures::create_timetable;
    use crate::fixtures::create_timetable_with_train_schedule_set;
    use crate::fixtures::create_work_schedule_group;
    use crate::fixtures::simple_paced_train_changeset;

    use super::*;
    use database::DbConnection;
    use database::DbConnectionPool;
    use rstest::rstest;
    use schemas::fixtures::ms_since_epoch;
    use serde_json::json;
    use unit_system::quantities::Offset;

    fn make_datetime(s: &str) -> Timestamp {
        Timestamp::from_str(s).unwrap()
    }

    async fn create_trains_from_start_times(
        start_times: Vec<Offset>,
        timetable_id: i64,
        conn: &mut DbConnection,
    ) {
        for start_time in start_times {
            simple_paced_train_changeset(timetable_id)
                .start_time(start_time)
                .create(conn)
                .await
                .expect("Should be able to create paced trains");
        }
    }

    #[rstest]
    #[case::both_none(
        None,
        None,
        make_datetime("2000-01-01 11:59:59Z"),
        make_datetime("2000-02-03 00:00:01Z")
    )]
    #[case::begin_none(
        None,
        Some(make_datetime("2000-02-01 00:00:00Z")),
        make_datetime("2000-01-01 11:59:59Z"),
        make_datetime("2000-02-01 00:00:00Z")
    )]
    #[case::end_none(
        Some(make_datetime("2000-02-01 08:00:00Z")),
        None,
        make_datetime("2000-02-01 08:00:00Z"),
        make_datetime("2000-02-03 00:00:01Z")
    )]
    #[case::both_some(
        Some(make_datetime("2000-02-01 08:00:00Z")),
        Some(make_datetime("2000-05-22 09:00:50Z")),
        make_datetime("2000-02-01 08:00:00Z"),
        make_datetime("2000-05-22 09:00:50Z")
    )]
    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn resolve_search_window_works(
        #[case] search_window_begin: Option<Timestamp>,
        #[case] search_window_end: Option<Timestamp>,
        #[case] expected_begin: Timestamp,
        #[case] expected_end: Timestamp,
    ) {
        let db_pool = DbConnectionPool::for_tests();
        let conn = &mut db_pool.get_ok();

        let (timetable, train_schedule_set) = create_timetable_with_train_schedule_set(conn).await;

        let train_schedule_set_start_times = vec![
            ms_since_epoch("2000-01-01T12:00:00Z"),
            ms_since_epoch("2000-02-02T00:00:00Z"),
            ms_since_epoch("2000-01-01T11:59:59Z"), // earliest
        ];
        // The train schedules owned directly by the timetable are also considered
        let own_start_times = vec![
            ms_since_epoch("2000-01-15T08:59:59Z"),
            ms_since_epoch("2000-02-02T00:00:01Z"), // latest
            ms_since_epoch("2000-01-19T17:00:00Z"),
        ];

        create_trains_from_start_times(
            train_schedule_set_start_times,
            train_schedule_set.timetable_id,
            conn,
        )
        .await;
        create_trains_from_start_times(own_start_times, timetable.id, conn).await;

        let (begin, end) =
            resolve_search_window(timetable.id, search_window_begin, search_window_end, conn)
                .await
                .unwrap();

        assert_eq!(begin, expected_begin);
        assert_eq!(end, expected_end);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn fail_resolve_search_window_on_empty_timetable() {
        let db_pool = DbConnectionPool::for_tests();
        let conn = &mut db_pool.get_ok();

        let timetable = create_timetable(conn).await;

        assert!(
            resolve_search_window(timetable.id, None, None, conn)
                .await
                .is_err()
        );
    }

    #[rstest]
    #[case::both_some(
        Some(make_datetime("2000-02-01 08:00:00Z")),
        Some(make_datetime("2000-02-01 00:00:00Z"))
    )]
    #[case::end_none(Some(make_datetime("2000-03-01 00:00:00Z")), None)]
    #[case::begin_none(None, Some(make_datetime("2000-01-01 08:00:00Z")))]
    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn resolve_search_window_incompatible_dates(
        #[case] search_window_begin: Option<Timestamp>,
        #[case] search_window_end: Option<Timestamp>,
    ) {
        let db_pool = DbConnectionPool::for_tests();
        let conn = &mut db_pool.get_ok();

        let (timetable, train_schedule_set) = create_timetable_with_train_schedule_set(conn).await;

        let start_times = vec![
            ms_since_epoch("2000-01-01T12:00:00Z"),
            ms_since_epoch("2000-02-02T00:00:01Z"),
        ];

        create_trains_from_start_times(start_times, train_schedule_set.timetable_id, conn).await;

        assert!(
            resolve_search_window(timetable.id, search_window_begin, search_window_end, conn)
                .await
                .is_err()
        );
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn stdcm_set_search_env_from_scenario_with_allowed_tracks() {
        let db_pool = DbConnectionPool::for_tests();
        let conn = &mut db_pool.get_ok();

        let scenario_fixture_set =
            create_scenario_fixtures_set(conn, "test_stdcm_set_search_env_from_scenario").await;

        let work_schedule_group = create_work_schedule_group(conn).await;

        let start_times = vec![
            ms_since_epoch("2000-01-01T12:00:00Z"),
            ms_since_epoch("2000-02-02T08:00:00Z"),
        ];

        create_trains_from_start_times(
            start_times,
            scenario_fixture_set.train_schedule_set.timetable_id,
            conn,
        )
        .await;

        let allowed_tracks_json = json!({
            "GA" : ["1","2","3"],
            "GB" : ["3","4","5"]
        });

        let allowed_tracks: HashMap<String, HashSet<String>> =
            serde_json::from_value(allowed_tracks_json).expect("Failed to parse allowed_tracks");
        let allowed_tracks_file = generate_temp_file(&allowed_tracks);

        let operational_points = Vec::from([1, 2, 3, 4]);
        let operational_points_id_filtered =
            Vec::from(["uuid-1".to_string(), "uuid-2".to_string()]);
        let speed_limit_tags = Vec::from(["MA80|80".to_string(), "MA90|90".to_string()]);
        let default_speed_limit_tag = "MA90".to_string();

        let args = SetSTDCMSearchEnvFromScenarioArgs {
            scenario_id: scenario_fixture_set.scenario.id,
            work_schedule_group_id: Some(work_schedule_group.id),
            search_window_begin: None,
            search_window_end: None,
            operational_points: Some(operational_points.clone()),
            operational_points_id_filtered: Some(operational_points_id_filtered.clone()),
            speed_limit_tags: Some(speed_limit_tags),
            default_speed_limit_tag: Some(default_speed_limit_tag.clone()),
            allowed_tracks_json_path: Some(allowed_tracks_file.path().to_path_buf()),
            forced_op_stops_json_path: None,
        };

        let result = set_stdcm_search_env_from_scenario(args, conn).await;
        assert!(result.is_ok());

        let search_env = StdcmSearchEnvironment::retrieve_latest_enabled(conn).await;

        assert!(search_env.is_some());
        let search_env = search_env.unwrap();

        assert_eq!(
            search_env.search_window_begin,
            make_datetime("2000-01-01 12:00:00Z").into()
        );
        assert_eq!(
            search_env.search_window_end,
            make_datetime("2000-02-03 08:00:00Z").into()
        );

        assert_eq!(search_env.allowed_tracks, Some(allowed_tracks));
        assert_eq!(search_env.operational_points.to_vec(), operational_points);
        assert_eq!(
            search_env.operational_points_id_filtered.to_vec(),
            operational_points_id_filtered
        );
        assert_eq!(
            search_env.speed_limit_tags,
            vec![("MA80".to_string(), 80), ("MA90".to_string(), 90),]
                .into_iter()
                .collect::<HashMap<String, i64>>()
        );
        assert_eq!(
            search_env.default_speed_limit_tag,
            Some(default_speed_limit_tag)
        );
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn set_stdcm_search_env_from_scratch_works() {
        let db_pool = DbConnectionPool::for_tests();
        let conn = &mut db_pool.get_ok();

        let (timetable, train_schedule_set) = create_timetable_with_train_schedule_set(conn).await;
        let infra = create_empty_infra(conn).await;
        let work_schedule_group = create_work_schedule_group(conn).await;
        let electrical_profile_set = create_electrical_profile_set(conn).await;

        let start_times = vec![
            ms_since_epoch("2000-01-01T12:00:00Z"),
            ms_since_epoch("2000-02-02T08:00:00Z"),
        ];

        create_trains_from_start_times(start_times, train_schedule_set.timetable_id, conn).await;
        let operational_points = Vec::from([1, 2, 3, 4]);
        let operational_points_id_filtered =
            Vec::from(["uuid-1".to_string(), "uuid-2".to_string()]);
        let speed_limit_tags = Vec::from(["MA80|80".to_string(), "MA90|90".to_string()]);
        let default_speed_limit_tag = "MA90".to_string();

        let args = SetSTDCMSearchEnvFromScratchArgs {
            infra_id: infra.id,
            electrical_profile_set_id: Some(electrical_profile_set.id),
            work_schedule_group_id: Some(work_schedule_group.id),
            timetable_id: timetable.id,
            search_window_begin: None,
            search_window_end: None,
            operational_points: Some(operational_points.clone()),
            operational_points_id_filtered: Some(operational_points_id_filtered.clone()),
            speed_limit_tags: Some(speed_limit_tags),
            default_speed_limit_tag: Some(default_speed_limit_tag.clone()),
            allowed_tracks_json_path: None,
            forced_op_stops_json_path: None,
        };

        let result = set_stdcm_search_env_from_scratch(args, conn).await;
        assert!(result.is_ok());

        let search_env = StdcmSearchEnvironment::retrieve_latest_enabled(conn).await;

        assert!(search_env.is_some());
        let search_env = search_env.unwrap();

        assert_eq!(
            search_env.search_window_begin,
            make_datetime("2000-01-01 12:00:00Z").into()
        );
        assert_eq!(
            search_env.search_window_end,
            make_datetime("2000-02-03 08:00:00Z").into()
        );

        assert_eq!(search_env.operational_points.to_vec(), operational_points);
        assert_eq!(
            search_env.operational_points_id_filtered.to_vec(),
            operational_points_id_filtered
        );
        assert_eq!(
            search_env.speed_limit_tags,
            vec![("MA80".to_string(), 80), ("MA90".to_string(), 90),]
                .into_iter()
                .collect::<HashMap<String, i64>>()
        );
        assert_eq!(
            search_env.default_speed_limit_tag,
            Some(default_speed_limit_tag)
        );
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn stdcm_set_search_env_from_scenario_with_forced_op_stops() {
        let db_pool = DbConnectionPool::for_tests();
        let conn = &mut db_pool.get_ok();

        let scenario_fixture_set =
            create_scenario_fixtures_set(conn, "test_stdcm_set_search_env_from_scenario").await;

        let work_schedule_group = create_work_schedule_group(conn).await;

        let start_times = vec![
            ms_since_epoch("2000-01-01T12:00:00Z"),
            ms_since_epoch("2000-02-02T08:00:00Z"),
        ];

        create_trains_from_start_times(
            start_times,
            scenario_fixture_set.train_schedule_set.timetable_id,
            conn,
        )
        .await;

        let forced_op_stops_json = json!(
            [
                {
                    "id": "North_station",
                    "stop_type" : "INFRA_FORCED_STOP"
                },
                {
                    "id": "South_station",
                    "stop_type" : "INFRA_OVERTAKE_STOP"
                }
            ]
        );

        let forced_op_stops: HashSet<OperationalPointStop> =
            serde_json::from_value(forced_op_stops_json).expect("Failed to parse forced_op_stops");
        let forced_op_stops_file = generate_temp_file(&forced_op_stops);

        let operational_points = Vec::from([1, 2, 3, 4]);
        let operational_points_id_filtered =
            Vec::from(["uuid-1".to_string(), "uuid-2".to_string()]);
        let speed_limit_tags = Vec::from(["MA80|80".to_string(), "MA90|90".to_string()]);
        let default_speed_limit_tag = "MA90".to_string();

        let args = SetSTDCMSearchEnvFromScenarioArgs {
            scenario_id: scenario_fixture_set.scenario.id,
            work_schedule_group_id: Some(work_schedule_group.id),
            search_window_begin: None,
            search_window_end: None,
            operational_points: Some(operational_points.clone()),
            operational_points_id_filtered: Some(operational_points_id_filtered.clone()),
            speed_limit_tags: Some(speed_limit_tags),
            default_speed_limit_tag: Some(default_speed_limit_tag.clone()),
            allowed_tracks_json_path: None,
            forced_op_stops_json_path: Some(forced_op_stops_file.path().to_path_buf()),
        };

        let result = set_stdcm_search_env_from_scenario(args, conn).await;
        assert!(result.is_ok());

        let search_env = StdcmSearchEnvironment::retrieve_latest_enabled(conn).await;

        assert!(search_env.is_some());
        let search_env = search_env.unwrap();

        assert_eq!(
            search_env.search_window_begin,
            make_datetime("2000-01-01 12:00:00Z").into()
        );
        assert_eq!(
            search_env.search_window_end,
            make_datetime("2000-02-03 08:00:00Z").into()
        );

        assert_eq!(search_env.forced_op_stops, Some(forced_op_stops));
        assert_eq!(search_env.operational_points.to_vec(), operational_points);
        assert_eq!(
            search_env.operational_points_id_filtered.to_vec(),
            operational_points_id_filtered
        );
        assert_eq!(
            search_env.speed_limit_tags,
            vec![("MA80".to_string(), 80), ("MA90".to_string(), 90),]
                .into_iter()
                .collect::<HashMap<String, i64>>()
        );
        assert_eq!(
            search_env.default_speed_limit_tag,
            Some(default_speed_limit_tag)
        );
    }
}
