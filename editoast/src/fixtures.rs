use database::DbConnection;
use jiff::SignedDuration as JiffDuration;

use models::CatalogEntry;
use models::ElectricalProfileSet;
use models::SubCategory;
use models::TimetableInheritance;
use models::WorkSchedule;
use models::WorkScheduleGroup;
use models::prelude::*;
use models::project::Project;
use models::rolling_stock::RollingStock;
use models::scenario::Scenario;
use models::scenario_folder::ScenarioFolder;
use models::scenario_timetable::ScenarioTimetable;
use models::study::Study;
use models::tags::Tags;
use models::timetable::Timetable;
use models::towed_rolling_stock::TowedRollingStock;
use models::train_schedule_exception::TrainScheduleException;
use schemas::TrainScheduleExceptionChangeGroups;
use schemas::infra::InfraObject;
use schemas::paced_train::Paced;
use schemas::paced_train::TrainNameChangeGroup;
use schemas::paced_train::TrainSchedule;
use schemas::primitives::OSRDObject;
use schemas::rolling_stock::SubCategoryColor;

use infra_cache::operation::create::apply_create_operation;
use jiff::Timestamp;
use models::Infra;

pub async fn create_project(conn: &mut DbConnection, name: &str) -> Project {
    Project::fake(name)
        .create(conn)
        .await
        .expect("Failed to create project")
}

pub async fn create_study(conn: &mut DbConnection, name: &str, project_id: i64) -> Study {
    Study::fake(name, project_id)
        .create(conn)
        .await
        .expect("Failed to create study")
}

pub async fn create_scenario_folder(
    conn: &mut DbConnection,
    name: &str,
    parent_id: Option<i64>,
) -> ScenarioFolder {
    ScenarioFolder::changeset()
        .name(name.to_owned())
        .created_at(Timestamp::now())
        .tags(Tags::default())
        .parent_id(parent_id)
        .create(conn)
        .await
        .expect("Failed to create folder")
}

/// Returns a tuple of (timetable, included train_schedule_set)
pub async fn create_timetable_with_train_schedule_set(
    conn: &mut DbConnection,
) -> (Timetable, Timetable) {
    let timetable = create_timetable(conn).await;
    let train_schedule_set = create_train_schedule_set(conn).await;
    let _ =
        include_train_schedule_set_in_timetable(conn, train_schedule_set.id, timetable.id).await;
    (timetable, train_schedule_set)
}

/// Returns a tuple of (timetable, train_schedule_set) for an hourly timetable
pub async fn create_hourly_timetable_with_train_schedule_set(
    conn: &mut DbConnection,
) -> (Timetable, Timetable) {
    // The train schedule set type must match the timetable type (DB constraint).
    let timetable = create_hourly_timetable(conn).await;
    let train_schedule_set = create_hourly_train_schedule_set(conn).await;
    let _ =
        include_train_schedule_set_in_timetable(conn, train_schedule_set.id, timetable.id).await;
    (timetable, train_schedule_set)
}

pub async fn create_timetable_with_simple_paced_train(
    conn: &mut DbConnection,
) -> (Timetable, models::TrainSchedule) {
    let (timetable, train_schedule_set) = create_timetable_with_train_schedule_set(conn).await;
    let train_schedule = create_simple_paced_train(conn, train_schedule_set.id).await;

    (timetable, train_schedule)
}

/// Returns a tuple of (outer_timetable, inner_timetable), named "outer" and "inner":
/// the outer timetable has one train and includes the inner one, which has two trains
pub async fn create_timetable_with_inner_and_trains(
    conn: &mut DbConnection,
) -> (Timetable, Timetable) {
    let (outer_timetable, train_schedule_set) =
        create_timetable_with_train_schedule_set(conn).await;
    let outer_timetable = Timetable::changeset()
        .name(Some("outer".into()))
        .update(conn, outer_timetable.id)
        .await
        .expect("Failed to name outer timetable")
        .expect("The outer timetable should exist");
    let inner_timetable = Timetable::changeset()
        .name(Some("inner".into()))
        .update(conn, train_schedule_set.id)
        .await
        .expect("Failed to name inner timetable")
        .expect("The inner timetable should exist");
    create_simple_paced_train(conn, outer_timetable.id).await;
    create_simple_paced_train(conn, inner_timetable.id).await;
    create_simple_paced_train(conn, inner_timetable.id).await;

    (outer_timetable, inner_timetable)
}

pub async fn create_timetable(conn: &mut DbConnection) -> Timetable {
    Timetable::changeset()
        .create(conn)
        .await
        .expect("Failed to create timetable")
}

pub async fn create_train_schedule_set(conn: &mut DbConnection) -> Timetable {
    Timetable::changeset()
        .is_train_schedule_set(true)
        .name(None)
        .create(conn)
        .await
        .expect("Failed to create train schedule set")
}

pub async fn create_hourly_timetable(conn: &mut DbConnection) -> Timetable {
    Timetable::changeset()
        .timetable_type(models::timetable_type::TimetableType(
            schemas::timetable_type::TimetableType::Hourly,
        ))
        .create(conn)
        .await
        .expect("Failed to create hourly timetable")
}

pub async fn create_hourly_train_schedule_set(conn: &mut DbConnection) -> Timetable {
    Timetable::changeset()
        .is_train_schedule_set(true)
        .name(None)
        .timetable_type(models::timetable_type::TimetableType(
            schemas::timetable_type::TimetableType::Hourly,
        ))
        .create(conn)
        .await
        .expect("Failed to create hourly train schedule set")
}

pub async fn create_daily_timetable(conn: &mut DbConnection) -> Timetable {
    Timetable::changeset()
        .timetable_type(models::timetable_type::TimetableType(
            schemas::timetable_type::TimetableType::Daily,
        ))
        .create(conn)
        .await
        .expect("Failed to create daily timetable")
}

pub async fn create_daily_train_schedule_set(conn: &mut DbConnection) -> Timetable {
    Timetable::changeset()
        .is_train_schedule_set(true)
        .name(None)
        .timetable_type(models::timetable_type::TimetableType(
            schemas::timetable_type::TimetableType::Daily,
        ))
        .create(conn)
        .await
        .expect("Failed to create daily train schedule set")
}

pub async fn create_catalog_entry_with_name(conn: &mut DbConnection, name: &str) -> CatalogEntry {
    CatalogEntry::changeset()
        .name(Some(name.into()))
        .create(conn)
        .await
        .expect("Failed to create catalog entry")
}

pub async fn create_catalog_entry(conn: &mut DbConnection) -> CatalogEntry {
    create_catalog_entry_with_name(conn, "test").await
}

async fn include_train_schedule_set_in_timetable(
    conn: &mut DbConnection,
    train_schedule_set_id: i64,
    timetable_id: i64,
) -> TimetableInheritance {
    TimetableInheritance::changeset()
        .outer_timetable_id(timetable_id)
        .inner_timetable_id(train_schedule_set_id)
        .create(conn)
        .await
        .expect("Failed to include train schedule set in timetable")
}

pub fn simple_paced_train_base() -> TrainSchedule {
    TrainSchedule {
        train_occurrence: schemas::TrainOccurrence::fake(),
        paced: Some(Paced {
            time_window: JiffDuration::from_hours(2).try_into().unwrap(),
            interval: JiffDuration::from_mins(15).try_into().unwrap(),
            exceptions: vec![],
        }),
    }
}

pub fn simple_paced_train_changeset(timetable_id: i64) -> Changeset<models::TrainSchedule> {
    Changeset::<models::TrainSchedule>::from(simple_paced_train_base()).timetable_id(timetable_id)
}

pub async fn create_simple_paced_train(
    conn: &mut DbConnection,
    timetable_id: i64,
) -> models::TrainSchedule {
    simple_paced_train_changeset(timetable_id)
        .create(conn)
        .await
        .expect("Failed to create paced train")
}

pub async fn create_train_schedule_exception(
    conn: &mut DbConnection,
    timetable_id: i64,
    train_schedule_id: i64,
    occurrence_index: Option<i64>,
    key: Option<String>,
    change_groups: Option<TrainScheduleExceptionChangeGroups>,
) -> TrainScheduleException {
    TrainScheduleException::changeset()
        .timetable_id(timetable_id)
        .train_schedule_id(train_schedule_id)
        .occurrence_index(occurrence_index)
        .key(key)
        .disabled(false)
        .change_groups(
            change_groups.unwrap_or_else(|| TrainScheduleExceptionChangeGroups {
                train_name: Some(TrainNameChangeGroup {
                    value: "Name".into(),
                }),
                ..Default::default()
            }),
        )
        .create(conn)
        .await
        .expect("Failed to create exception")
}

pub fn scenario_changeset(name: &str, study_id: i64, infra_id: i64) -> Changeset<Scenario> {
    Scenario::changeset()
        .name(name.to_string())
        .description("test_scenario description".to_string())
        .created_at(Timestamp::now())
        .last_modification(Timestamp::now())
        .tags(Tags::default())
        .study_id(Some(study_id))
        .infra_id(infra_id)
}

pub async fn create_scenario(
    conn: &mut DbConnection,
    name: &str,
    study_id: i64,
    timetable_id: i64,
    infra_id: i64,
) -> Scenario {
    let scenario = scenario_changeset(name, study_id, infra_id)
        .create(conn)
        .await
        .expect("Failed to create scenario");
    ScenarioTimetable::changeset()
        .scenario_id(scenario.id)
        .timetable_id(timetable_id)
        .create(conn)
        .await
        .expect("Failed to link scenario to timetable");
    scenario
}

pub struct ScenarioFixtureSet {
    pub scenario: Scenario,
    pub project_id: i64,
    pub timetable: Timetable,
    pub infra: Infra,
    pub train_schedule_set: Timetable,
}

pub async fn create_scenario_fixtures_set(
    conn: &mut DbConnection,
    name: &str,
) -> ScenarioFixtureSet {
    let infra = create_empty_infra(conn).await;
    let (timetable, train_schedule_set) = create_timetable_with_train_schedule_set(conn).await;
    let project = create_project(conn, &format!("project_test_name_with_{name}")).await;
    let study = create_study(conn, &format!("study_test_name_with_{name}"), project.id).await;
    let scenario = create_scenario(conn, name, study.id, timetable.id, infra.id).await;
    ScenarioFixtureSet {
        scenario,
        project_id: project.id,
        timetable,
        infra,
        train_schedule_set,
    }
}

pub async fn create_fast_rolling_stock(conn: &mut DbConnection, name: &str) -> RollingStock {
    Changeset::<RollingStock>::from(schemas::fixtures::fast_rolling_stock())
        .name(name.to_string())
        .locked(false)
        .version(0)
        .create(conn)
        .await
        .expect("Failed to create rolling stock")
}

pub async fn create_towed_rolling_stock(conn: &mut DbConnection, name: &str) -> TowedRollingStock {
    Changeset::<TowedRollingStock>::from(schemas::fixtures::towed_rolling_stock())
        .name(name.to_string())
        .locked(false)
        .version(0)
        .create(conn)
        .await
        .expect("Failed to create rolling stock")
}

pub async fn create_rolling_stock_with_energy_sources(
    conn: &mut DbConnection,
    name: &str,
) -> RollingStock {
    Changeset::<RollingStock>::from(schemas::fixtures::rolling_stock_with_energy_sources())
        .name(name.to_string())
        .locked(false)
        .version(0)
        .create(conn)
        .await
        .expect("Failed to create rolling stock with energy sources")
}

pub async fn create_electrical_profile_set(conn: &mut DbConnection) -> ElectricalProfileSet {
    let json = include_str!("tests/electrical_profile_set.json");
    serde_json::from_str::<Changeset<ElectricalProfileSet>>(json)
        .expect("Unable to parse")
        .create(conn)
        .await
        .expect("Failed to create electrical profile set")
}

pub async fn create_empty_infra(conn: &mut DbConnection) -> Infra {
    Infra::changeset()
        .name("empty_infra".to_owned())
        .last_railjson_version()
        .create(conn)
        .await
        .expect("Failed to create empty infra")
}

pub async fn create_infra_object<T>(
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

pub async fn create_small_infra(conn: &mut DbConnection) -> Infra {
    let railjson = schemas::fixtures::small_infra();
    Infra::changeset()
        .name("small_infra".to_owned())
        .last_railjson_version()
        .persist(railjson, conn)
        .await
        .unwrap()
}

pub async fn create_work_schedule_group(conn: &mut DbConnection) -> WorkScheduleGroup {
    WorkScheduleGroup::changeset()
        .name("Empty work schedule group".to_string())
        .creation_date(Timestamp::now())
        .create(conn)
        .await
        .expect("Failed to create empty work schedule group")
}

pub async fn create_work_schedules_fixture_set(
    conn: &mut DbConnection,
    work_schedules: Vec<Changeset<WorkSchedule>>,
) -> (WorkScheduleGroup, Vec<WorkSchedule>) {
    let work_schedule_group = create_work_schedule_group(conn).await;
    let work_schedules_changesets = work_schedules
        .into_iter()
        .map(|ws| ws.work_schedule_group_id(work_schedule_group.id))
        .collect::<Vec<_>>();
    let work_schedules = WorkSchedule::create_batch(conn, work_schedules_changesets)
        .await
        .expect("Failed to create work test schedules");

    (work_schedule_group, work_schedules)
}

pub fn simple_sub_category(
    code: &str,
    main_category: models::rolling_stock::TrainMainCategory,
) -> Changeset<SubCategory> {
    SubCategory::changeset()
        .code(code.to_string())
        .name(code.to_uppercase())
        .main_category(main_category)
        .color("#ff0000".parse::<SubCategoryColor>().unwrap())
        .background_color("#ff2200".parse::<SubCategoryColor>().unwrap())
        .hovered_color("#ff4400".parse::<SubCategoryColor>().unwrap())
}
