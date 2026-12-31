// @generated automatically by Diesel CLI.

pub mod sql_types {
    #[derive(diesel::sql_types::SqlType)]
    #[diesel(postgres_type(name = "geometry"))]
    pub struct Geometry;

    #[derive(diesel::sql_types::SqlType)]
    #[diesel(postgres_type(name = "scenario_color"))]
    #[diesel(enum_type)]
    pub struct ScenarioColor;

    #[derive(diesel::sql_types::SqlType)]
    #[diesel(postgres_type(name = "timetable_type"))]
    #[diesel(enum_type)]
    pub struct TimetableType;

    #[derive(diesel::sql_types::SqlType)]
    #[diesel(postgres_type(name = "train_main_category"))]
    #[diesel(enum_type)]
    pub struct TrainMainCategory;
}

pub mod rust_types {
    #[derive(Clone, Copy, Debug, Eq, PartialEq, diesel::types::Enum)]
    #[diesel(sql_type = super::sql_types::ScenarioColor)]
    pub enum ScenarioColor {
        #[diesel(rename = "GREY")]
        Grey,
        #[diesel(rename = "YELLOW")]
        Yellow,
        #[diesel(rename = "ORANGE")]
        Orange,
        #[diesel(rename = "RED")]
        Red,
        #[diesel(rename = "BLUE")]
        Blue,
        #[diesel(rename = "PURPLE")]
        Purple,
        #[diesel(rename = "GREEN")]
        Green,
        #[diesel(rename = "BROWN")]
        Brown,
    }

    #[derive(Clone, Copy, Debug, Eq, PartialEq, diesel::types::Enum)]
    #[diesel(sql_type = super::sql_types::TimetableType)]
    pub enum TimetableType {
        #[diesel(rename = "CALENDAR")]
        Calendar,
        #[diesel(rename = "HOURLY")]
        Hourly,
    }

    #[derive(Clone, Copy, Debug, Eq, PartialEq, diesel::types::Enum)]
    #[diesel(sql_type = super::sql_types::TrainMainCategory)]
    pub enum TrainMainCategory {
        #[diesel(rename = "HIGH_SPEED_TRAIN")]
        HighSpeedTrain,
        #[diesel(rename = "INTERCITY_TRAIN")]
        IntercityTrain,
        #[diesel(rename = "REGIONAL_TRAIN")]
        RegionalTrain,
        #[diesel(rename = "NIGHT_TRAIN")]
        NightTrain,
        #[diesel(rename = "COMMUTER_TRAIN")]
        CommuterTrain,
        #[diesel(rename = "FREIGHT_TRAIN")]
        FreightTrain,
        #[diesel(rename = "FAST_FREIGHT_TRAIN")]
        FastFreightTrain,
        #[diesel(rename = "TRAM_TRAIN")]
        TramTrain,
        #[diesel(rename = "TOURISTIC_TRAIN")]
        TouristicTrain,
        #[diesel(rename = "WORK_TRAIN")]
        WorkTrain,
    }
}

diesel::table! {
    use diesel::sql_types::*;
    use postgis_diesel::sql_types::*;

    authn_group (id) {
        id -> Int8,
        name -> Text,
    }
}

diesel::table! {
    use diesel::sql_types::*;
    use postgis_diesel::sql_types::*;

    authn_user (id) {
        id -> Int8,
        name -> Text,
    }
}

diesel::table! {
    use diesel::sql_types::*;
    use postgis_diesel::sql_types::*;

    authn_user_identity (id) {
        id -> Int8,
        user_id -> Int8,
        identity -> Text,
    }
}

diesel::table! {
    use diesel::sql_types::*;
    use postgis_diesel::sql_types::*;

    catalog_entry (id) {
        id -> Int8,
        #[max_length = 255]
        name -> Nullable<Varchar>,
    }
}

diesel::table! {
    use diesel::sql_types::*;
    use postgis_diesel::sql_types::*;

    document (id) {
        id -> Int8,
        #[max_length = 255]
        content_type -> Varchar,
        data -> Bytea,
    }
}

diesel::table! {
    use diesel::sql_types::*;
    use postgis_diesel::sql_types::*;

    electrical_profile_set (id) {
        id -> Int8,
        #[max_length = 128]
        name -> Varchar,
        data -> Jsonb,
    }
}

diesel::table! {
    use diesel::sql_types::*;
    use postgis_diesel::sql_types::*;

    infra (id) {
        id -> Int8,
        #[max_length = 128]
        name -> Varchar,
        #[max_length = 16]
        railjson_version -> Varchar,
        owner -> Uuid,
        version -> Int8,
        generated_version -> Nullable<Int8>,
        locked -> Bool,
        created -> Timestamptz,
        modified -> Timestamptz,
    }
}

diesel::table! {
    use diesel::sql_types::*;
    use postgis_diesel::sql_types::*;
    use super::sql_types::Geometry;

    infra_layer_buffer_stop (id) {
        id -> Int8,
        #[max_length = 255]
        obj_id -> Varchar,
        geographic -> Geometry,
        infra_id -> Int8,
    }
}

diesel::table! {
    use diesel::sql_types::*;
    use postgis_diesel::sql_types::*;
    use super::sql_types::Geometry;

    infra_layer_detector (id) {
        id -> Int8,
        #[max_length = 255]
        obj_id -> Varchar,
        geographic -> Geometry,
        infra_id -> Int8,
    }
}

diesel::table! {
    use diesel::sql_types::*;
    use postgis_diesel::sql_types::*;
    use super::sql_types::Geometry;

    infra_layer_electrification (id) {
        id -> Int8,
        #[max_length = 255]
        obj_id -> Varchar,
        geographic -> Geometry,
        infra_id -> Int8,
    }
}

diesel::table! {
    use diesel::sql_types::*;
    use postgis_diesel::sql_types::*;
    use super::sql_types::Geometry;

    infra_layer_error (id) {
        id -> Int8,
        geographic -> Nullable<Geometry>,
        information -> Jsonb,
        infra_id -> Int8,
        #[max_length = 40]
        info_hash -> Varchar,
    }
}

diesel::table! {
    use diesel::sql_types::*;
    use postgis_diesel::sql_types::*;
    use super::sql_types::Geometry;

    infra_layer_level_crossing (id) {
        id -> Int8,
        #[max_length = 255]
        obj_id -> Varchar,
        geographic -> Geometry,
        infra_id -> Int8,
    }
}

diesel::table! {
    use diesel::sql_types::*;
    use postgis_diesel::sql_types::*;
    use super::sql_types::Geometry;

    infra_layer_neutral_section (id) {
        id -> Int8,
        #[max_length = 255]
        obj_id -> Varchar,
        geographic -> Geometry,
        infra_id -> Int8,
    }
}

diesel::table! {
    use diesel::sql_types::*;
    use postgis_diesel::sql_types::*;
    use super::sql_types::Geometry;

    infra_layer_neutral_sign (id) {
        id -> Int8,
        #[max_length = 255]
        obj_id -> Varchar,
        geographic -> Geometry,
        angle_geo -> Float8,
        data -> Jsonb,
        infra_id -> Int8,
    }
}

diesel::table! {
    use diesel::sql_types::*;
    use postgis_diesel::sql_types::*;
    use super::sql_types::Geometry;

    infra_layer_operational_point (id) {
        id -> Int8,
        #[max_length = 255]
        obj_id -> Varchar,
        geographic -> Geometry,
        infra_id -> Int8,
        kp -> Nullable<Text>,
        track_section -> Text,
        part_index -> Int8,
    }
}

diesel::table! {
    use diesel::sql_types::*;
    use postgis_diesel::sql_types::*;
    use super::sql_types::Geometry;

    infra_layer_psl_sign (id) {
        id -> Int8,
        #[max_length = 255]
        obj_id -> Varchar,
        geographic -> Geometry,
        data -> Jsonb,
        infra_id -> Int8,
        angle_geo -> Nullable<Float8>,
    }
}

diesel::table! {
    use diesel::sql_types::*;
    use postgis_diesel::sql_types::*;
    use super::sql_types::Geometry;

    infra_layer_signal (id) {
        id -> Int8,
        #[max_length = 255]
        obj_id -> Varchar,
        geographic -> Geometry,
        infra_id -> Int8,
        angle_geo -> Float8,
        #[max_length = 255]
        signaling_system -> Nullable<Varchar>,
        #[max_length = 255]
        sprite -> Nullable<Varchar>,
    }
}

diesel::table! {
    use diesel::sql_types::*;
    use postgis_diesel::sql_types::*;
    use super::sql_types::Geometry;

    infra_layer_speed_section (id) {
        id -> Int8,
        #[max_length = 255]
        obj_id -> Varchar,
        geographic -> Geometry,
        infra_id -> Int8,
    }
}

diesel::table! {
    use diesel::sql_types::*;
    use postgis_diesel::sql_types::*;
    use super::sql_types::Geometry;

    infra_layer_switch (id) {
        id -> Int8,
        #[max_length = 255]
        obj_id -> Varchar,
        geographic -> Geometry,
        infra_id -> Int8,
    }
}

diesel::table! {
    use diesel::sql_types::*;
    use postgis_diesel::sql_types::*;
    use super::sql_types::Geometry;

    infra_layer_track_section (id) {
        id -> Int8,
        #[max_length = 255]
        obj_id -> Varchar,
        geographic -> Geometry,
        infra_id -> Int8,
    }
}

diesel::table! {
    use diesel::sql_types::*;
    use postgis_diesel::sql_types::*;

    infra_object_buffer_stop (id) {
        id -> Int8,
        #[max_length = 255]
        obj_id -> Varchar,
        data -> Jsonb,
        infra_id -> Int8,
    }
}

diesel::table! {
    use diesel::sql_types::*;
    use postgis_diesel::sql_types::*;

    infra_object_detector (id) {
        id -> Int8,
        #[max_length = 255]
        obj_id -> Varchar,
        data -> Jsonb,
        infra_id -> Int8,
    }
}

diesel::table! {
    use diesel::sql_types::*;
    use postgis_diesel::sql_types::*;

    infra_object_electrification (id) {
        id -> Int8,
        #[max_length = 255]
        obj_id -> Varchar,
        data -> Jsonb,
        infra_id -> Int8,
    }
}

diesel::table! {
    use diesel::sql_types::*;
    use postgis_diesel::sql_types::*;

    infra_object_extended_switch_type (id) {
        id -> Int8,
        #[max_length = 255]
        obj_id -> Varchar,
        data -> Jsonb,
        infra_id -> Int8,
    }
}

diesel::table! {
    use diesel::sql_types::*;
    use postgis_diesel::sql_types::*;

    infra_object_level_crossing (id) {
        id -> Int8,
        #[max_length = 255]
        obj_id -> Varchar,
        data -> Jsonb,
        infra_id -> Int8,
    }
}

diesel::table! {
    use diesel::sql_types::*;
    use postgis_diesel::sql_types::*;

    infra_object_neutral_section (id) {
        id -> Int8,
        #[max_length = 255]
        obj_id -> Varchar,
        data -> Jsonb,
        infra_id -> Int8,
    }
}

diesel::table! {
    use diesel::sql_types::*;
    use postgis_diesel::sql_types::*;

    infra_object_operational_point (id) {
        id -> Int8,
        #[max_length = 255]
        obj_id -> Varchar,
        data -> Jsonb,
        infra_id -> Int8,
    }
}

diesel::table! {
    use diesel::sql_types::*;
    use postgis_diesel::sql_types::*;

    infra_object_route (id) {
        id -> Int8,
        #[max_length = 255]
        obj_id -> Varchar,
        data -> Jsonb,
        infra_id -> Int8,
    }
}

diesel::table! {
    use diesel::sql_types::*;
    use postgis_diesel::sql_types::*;

    infra_object_signal (id) {
        id -> Int8,
        #[max_length = 255]
        obj_id -> Varchar,
        data -> Jsonb,
        infra_id -> Int8,
    }
}

diesel::table! {
    use diesel::sql_types::*;
    use postgis_diesel::sql_types::*;

    infra_object_speed_section (id) {
        id -> Int8,
        #[max_length = 255]
        obj_id -> Varchar,
        data -> Jsonb,
        infra_id -> Int8,
    }
}

diesel::table! {
    use diesel::sql_types::*;
    use postgis_diesel::sql_types::*;

    infra_object_switch (id) {
        id -> Int8,
        #[max_length = 255]
        obj_id -> Varchar,
        data -> Jsonb,
        infra_id -> Int8,
    }
}

diesel::table! {
    use diesel::sql_types::*;
    use postgis_diesel::sql_types::*;

    infra_object_track_section (id) {
        id -> Int8,
        #[max_length = 255]
        obj_id -> Varchar,
        data -> Jsonb,
        infra_id -> Int8,
    }
}

diesel::table! {
    use diesel::sql_types::*;
    use postgis_diesel::sql_types::*;

    macro_node (id) {
        id -> Int8,
        scenario_id -> Int8,
        position_x -> Int8,
        position_y -> Int8,
        #[max_length = 255]
        full_name -> Nullable<Varchar>,
        labels -> Array<Nullable<Text>>,
        #[max_length = 255]
        short_name -> Nullable<Varchar>,
        is_collapsed -> Bool,
        node_location -> Jsonb,
    }
}

diesel::table! {
    use diesel::sql_types::*;
    use postgis_diesel::sql_types::*;

    macro_note (id) {
        id -> Int8,
        scenario_id -> Int8,
        x -> Int8,
        y -> Int8,
        title -> Text,
        text -> Text,
        labels -> Array<Nullable<Text>>,
    }
}

diesel::table! {
    use diesel::sql_types::*;
    use postgis_diesel::sql_types::*;

    macro_note_history (id) {
        id -> Int8,
        macro_note_id -> Int8,
        scenario_id -> Int8,
        x -> Int8,
        y -> Int8,
        title -> Text,
        text -> Text,
        labels -> Array<Nullable<Text>>,
        validity -> Tstzrange,
    }
}

diesel::table! {
    use diesel::sql_types::*;
    use postgis_diesel::sql_types::*;

    project (id) {
        id -> Int8,
        #[max_length = 128]
        name -> Varchar,
        #[max_length = 4096]
        objectives -> Nullable<Varchar>,
        #[max_length = 1024]
        description -> Nullable<Varchar>,
        #[max_length = 255]
        funders -> Nullable<Varchar>,
        budget -> Nullable<Int4>,
        creation_date -> Timestamptz,
        last_modification -> Timestamptz,
        tags -> Array<Nullable<Text>>,
        image_id -> Nullable<Int8>,
    }
}

diesel::table! {
    use diesel::sql_types::*;
    use postgis_diesel::sql_types::*;
    use super::sql_types::TrainMainCategory;

    rolling_stock (id) {
        id -> Int8,
        #[max_length = 16]
        railjson_version -> Varchar,
        #[max_length = 255]
        name -> Varchar,
        effort_curves -> Jsonb,
        metadata -> Jsonb,
        length -> Float8,
        max_speed -> Float8,
        startup_time -> Float8,
        startup_acceleration -> Float8,
        comfort_acceleration -> Float8,
        const_gamma -> Float8,
        inertia_coefficient -> Float8,
        #[max_length = 255]
        base_power_class -> Nullable<Varchar>,
        mass -> Float8,
        rolling_resistance -> Jsonb,
        loading_gauge -> Int2,
        power_restrictions -> Jsonb,
        energy_sources -> Jsonb,
        locked -> Bool,
        electrical_power_startup_time -> Nullable<Float8>,
        raise_pantograph_time -> Nullable<Float8>,
        version -> Int8,
        primary_category -> TrainMainCategory,
        other_categories -> Array<Nullable<TrainMainCategory>>,
        supported_signaling_systems -> Jsonb,
    }
}

diesel::table! {
    use diesel::sql_types::*;
    use postgis_diesel::sql_types::*;

    rolling_stock_livery (id) {
        id -> Int8,
        #[max_length = 255]
        name -> Varchar,
        rolling_stock_id -> Int8,
        compound_image_id -> Nullable<Int8>,
    }
}

diesel::table! {
    use diesel::sql_types::*;
    use postgis_diesel::sql_types::*;

    rolling_stock_separate_image (id) {
        id -> Int8,
        order -> Int4,
        livery_id -> Int8,
        image_id -> Int8,
    }
}

diesel::table! {
    use diesel::sql_types::*;
    use postgis_diesel::sql_types::*;
    use super::sql_types::ScenarioColor;

    scenario (id) {
        id -> Int8,
        infra_id -> Int8,
        #[max_length = 128]
        name -> Varchar,
        #[max_length = 1024]
        description -> Varchar,
        created_at -> Timestamptz,
        last_modification -> Timestamptz,
        tags -> Array<Nullable<Text>>,
        study_id -> Nullable<Int8>,
        electrical_profile_set_id -> Nullable<Int8>,
        folder_id -> Nullable<Int8>,
        color -> ScenarioColor,
        created_by -> Nullable<Int8>,
    }
}

diesel::table! {
    use diesel::sql_types::*;
    use postgis_diesel::sql_types::*;

    scenario_folder (id) {
        id -> Int8,
        #[max_length = 255]
        name -> Varchar,
        created_at -> Timestamptz,
        created_by -> Nullable<Int8>,
        tags -> Array<Nullable<Text>>,
        parent_id -> Nullable<Int8>,
        image_id -> Nullable<Int8>,
    }
}

diesel::table! {
    use diesel::sql_types::*;
    use postgis_diesel::sql_types::*;

    scenario_timetable (id) {
        id -> Int8,
        scenario_id -> Int8,
        timetable_id -> Int8,
    }
}

diesel::table! {
    use diesel::sql_types::*;
    use postgis_diesel::sql_types::*;

    search_group (id) {
        id -> Int8,
        name -> Nullable<Text>,
    }
}

diesel::table! {
    use diesel::sql_types::*;
    use postgis_diesel::sql_types::*;

    search_journey_environment (id) {
        id -> Int8,
        infra_id -> Int8,
    }
}

diesel::table! {
    use diesel::sql_types::*;
    use postgis_diesel::sql_types::*;

    search_journey_environment_timetable (id) {
        id -> Int8,
        search_journey_environment_id -> Int8,
        timetable_id -> Int8,
    }
}

diesel::table! {
    use diesel::sql_types::*;
    use postgis_diesel::sql_types::*;

    search_macro_node (id) {
        id -> Int8,
        short_name -> Nullable<Text>,
        full_name -> Nullable<Text>,
        scenario_id -> Nullable<Int8>,
    }
}

diesel::table! {
    use diesel::sql_types::*;
    use postgis_diesel::sql_types::*;

    search_operational_point (id) {
        id -> Int8,
        #[max_length = 255]
        obj_id -> Nullable<Varchar>,
        infra_id -> Nullable<Int4>,
        uic -> Nullable<Int4>,
        #[max_length = 255]
        main_code -> Nullable<Varchar>,
        secondary_code -> Nullable<Text>,
        name -> Nullable<Text>,
        is_passenger_station -> Nullable<Bool>,
        secondary_name -> Nullable<Text>,
        country_code -> Nullable<Text>,
    }
}

diesel::table! {
    use diesel::sql_types::*;
    use postgis_diesel::sql_types::*;

    search_project (id) {
        id -> Int8,
        name -> Nullable<Text>,
        description -> Nullable<Text>,
        tags -> Nullable<Text>,
    }
}

diesel::table! {
    use diesel::sql_types::*;
    use postgis_diesel::sql_types::*;

    search_scenario (id) {
        id -> Int8,
        name -> Nullable<Text>,
        description -> Nullable<Text>,
        tags -> Nullable<Text>,
        study_id -> Nullable<Int4>,
    }
}

diesel::table! {
    use diesel::sql_types::*;
    use postgis_diesel::sql_types::*;

    search_signal (id) {
        id -> Int8,
        label -> Nullable<Text>,
        line_name -> Nullable<Text>,
        infra_id -> Nullable<Int4>,
        #[max_length = 255]
        obj_id -> Nullable<Varchar>,
        signaling_systems -> Nullable<Array<Nullable<Text>>>,
        settings -> Nullable<Array<Nullable<Text>>>,
        line_code -> Nullable<Int4>,
    }
}

diesel::table! {
    use diesel::sql_types::*;
    use postgis_diesel::sql_types::*;

    search_study (id) {
        id -> Int8,
        name -> Nullable<Text>,
        description -> Nullable<Text>,
        project_id -> Nullable<Int4>,
        tags -> Nullable<Text>,
    }
}

diesel::table! {
    use diesel::sql_types::*;
    use postgis_diesel::sql_types::*;

    search_track (id) {
        infra_id -> Int4,
        line_code -> Int4,
        line_name -> Text,
        unprocessed_line_name -> Text,
        id -> Int8,
    }
}

diesel::table! {
    use diesel::sql_types::*;
    use postgis_diesel::sql_types::*;

    search_user (id) {
        id -> Int8,
        name -> Nullable<Text>,
    }
}

diesel::table! {
    use diesel::sql_types::*;
    use postgis_diesel::sql_types::*;

    stdcm_request (id) {
        id -> Int8,
        rmi_id -> Text,
        created_by -> Int8,
        trace_id -> Nullable<Text>,
        start_time -> Timestamptz,
    }
}

diesel::table! {
    use diesel::sql_types::*;
    use postgis_diesel::sql_types::*;

    stdcm_search_environment (id) {
        id -> Int8,
        infra_id -> Int8,
        electrical_profile_set_id -> Nullable<Int8>,
        work_schedule_group_id -> Nullable<Int8>,
        timetable_id -> Int8,
        search_window_begin -> Timestamptz,
        search_window_end -> Timestamptz,
        temporary_speed_limit_group_id -> Nullable<Int8>,
        enabled_from -> Timestamptz,
        enabled_until -> Timestamptz,
        operational_points -> Array<Nullable<Int8>>,
        speed_limit_tags -> Jsonb,
        #[max_length = 25]
        default_speed_limit_tag -> Nullable<Varchar>,
        operational_points_id_filtered -> Array<Nullable<Text>>,
        allowed_tracks -> Jsonb,
        forced_op_stops -> Jsonb,
    }
}

diesel::table! {
    use diesel::sql_types::*;
    use postgis_diesel::sql_types::*;

    study (id) {
        id -> Int8,
        #[max_length = 128]
        name -> Varchar,
        #[max_length = 1024]
        description -> Nullable<Varchar>,
        #[max_length = 128]
        business_code -> Nullable<Varchar>,
        #[max_length = 128]
        service_code -> Nullable<Varchar>,
        creation_date -> Timestamptz,
        last_modification -> Timestamptz,
        start_date -> Nullable<Date>,
        expected_end_date -> Nullable<Date>,
        actual_end_date -> Nullable<Date>,
        budget -> Nullable<Int4>,
        tags -> Array<Nullable<Text>>,
        #[max_length = 16]
        state -> Varchar,
        #[max_length = 100]
        study_type -> Nullable<Varchar>,
        project_id -> Int8,
    }
}

diesel::table! {
    use diesel::sql_types::*;
    use postgis_diesel::sql_types::*;
    use super::sql_types::TrainMainCategory;

    sub_categories (id) {
        id -> Int8,
        #[max_length = 255]
        name -> Varchar,
        #[max_length = 255]
        code -> Varchar,
        main_category -> TrainMainCategory,
        #[max_length = 7]
        color -> Varchar,
        #[max_length = 7]
        background_color -> Varchar,
        #[max_length = 7]
        hovered_color -> Varchar,
    }
}

diesel::table! {
    use diesel::sql_types::*;
    use postgis_diesel::sql_types::*;

    temporary_speed_limit (id) {
        id -> Int8,
        start_date_time -> Timestamptz,
        end_date_time -> Timestamptz,
        speed_limit -> Float8,
        track_ranges -> Jsonb,
        #[max_length = 255]
        obj_id -> Varchar,
        temporary_speed_limit_group_id -> Int8,
    }
}

diesel::table! {
    use diesel::sql_types::*;
    use postgis_diesel::sql_types::*;

    temporary_speed_limit_group (id) {
        id -> Int8,
        creation_date -> Timestamptz,
        #[max_length = 255]
        name -> Varchar,
    }
}

diesel::table! {
    use diesel::sql_types::*;
    use postgis_diesel::sql_types::*;
    use super::sql_types::TimetableType;

    timetable (id) {
        id -> Int8,
        timetable_type -> TimetableType,
        train_schedule_set_id -> Nullable<Int8>,
        is_train_schedule_set -> Bool,
        catalog_entry_id -> Nullable<Int8>,
        #[max_length = 255]
        name -> Nullable<Varchar>,
        description -> Text,
        published -> Bool,
    }
}

diesel::table! {
    use diesel::sql_types::*;
    use postgis_diesel::sql_types::*;

    timetable_inheritance (id) {
        id -> Int8,
        outer_timetable_id -> Int8,
        inner_timetable_id -> Int8,
        ranges -> Nullable<Jsonb>,
    }
}

diesel::table! {
    use diesel::sql_types::*;
    use postgis_diesel::sql_types::*;

    towed_rolling_stock (id) {
        id -> Int8,
        #[max_length = 255]
        name -> Varchar,
        #[max_length = 16]
        railjson_version -> Varchar,
        locked -> Bool,
        mass -> Float8,
        length -> Float8,
        comfort_acceleration -> Float8,
        startup_acceleration -> Float8,
        inertia_coefficient -> Float8,
        rolling_resistance -> Jsonb,
        const_gamma -> Float8,
        version -> Int8,
        #[max_length = 255]
        label -> Varchar,
        max_speed -> Nullable<Float8>,
    }
}

diesel::table! {
    use diesel::sql_types::*;
    use postgis_diesel::sql_types::*;
    use super::sql_types::TrainMainCategory;

    train_schedule (id) {
        id -> Int8,
        #[max_length = 128]
        train_name -> Varchar,
        labels -> Array<Nullable<Text>>,
        #[max_length = 128]
        rolling_stock_name -> Varchar,
        start_time -> Int8,
        schedule -> Jsonb,
        margins -> Jsonb,
        initial_speed -> Float8,
        comfort -> Int2,
        path -> Jsonb,
        constraint_distribution -> Int2,
        #[max_length = 128]
        speed_limit_tag -> Nullable<Varchar>,
        power_restrictions -> Jsonb,
        options -> Jsonb,
        time_window -> Nullable<Interval>,
        interval -> Nullable<Interval>,
        main_category -> Nullable<TrainMainCategory>,
        #[max_length = 255]
        sub_category -> Nullable<Varchar>,
        timetable_id -> Int8,
    }
}

diesel::table! {
    use diesel::sql_types::*;
    use postgis_diesel::sql_types::*;

    train_schedule_exception (id) {
        id -> Int8,
        key -> Nullable<Text>,
        occurrence_index -> Nullable<Int8>,
        disabled -> Bool,
        change_groups -> Jsonb,
        timetable_id -> Int8,
        train_schedule_id -> Int8,
    }
}

diesel::table! {
    use diesel::sql_types::*;
    use postgis_diesel::sql_types::*;

    train_schedule_linking (id) {
        id -> Int8,
        timetable_id -> Int8,
        source_train_schedule_id -> Int8,
        source_occurrence_index -> Nullable<Int8>,
        source_added_exception_id -> Nullable<Int8>,
        source_train_schedule_instance_index -> Nullable<Int8>,
        target_train_schedule_id -> Int8,
        target_occurrence_index -> Nullable<Int8>,
        target_added_exception_id -> Nullable<Int8>,
        target_train_schedule_instance_index -> Nullable<Int8>,
    }
}

diesel::table! {
    use diesel::sql_types::*;
    use postgis_diesel::sql_types::*;

    train_schedule_round_trips (id) {
        id -> Int8,
        left_id -> Int8,
        right_id -> Nullable<Int8>,
    }
}

diesel::table! {
    use diesel::sql_types::*;
    use postgis_diesel::sql_types::*;

    train_schedule_set (id) {
        id -> Int8,
        timetable_id -> Int8,
    }
}

diesel::table! {
    use diesel::sql_types::*;
    use postgis_diesel::sql_types::*;

    work_schedule (id) {
        id -> Int8,
        start_date_time -> Timestamptz,
        end_date_time -> Timestamptz,
        track_ranges -> Jsonb,
        #[max_length = 255]
        obj_id -> Varchar,
        work_schedule_type -> Int2,
        work_schedule_group_id -> Int8,
    }
}

diesel::table! {
    use diesel::sql_types::*;
    use postgis_diesel::sql_types::*;

    work_schedule_group (id) {
        id -> Int8,
        creation_date -> Timestamptz,
        #[max_length = 255]
        name -> Varchar,
    }
}

diesel::joinable!(authn_user_identity -> authn_user (user_id));
diesel::joinable!(infra_layer_buffer_stop -> infra (infra_id));
diesel::joinable!(infra_layer_detector -> infra (infra_id));
diesel::joinable!(infra_layer_electrification -> infra (infra_id));
diesel::joinable!(infra_layer_error -> infra (infra_id));
diesel::joinable!(infra_layer_level_crossing -> infra (infra_id));
diesel::joinable!(infra_layer_neutral_section -> infra (infra_id));
diesel::joinable!(infra_layer_neutral_sign -> infra (infra_id));
diesel::joinable!(infra_layer_operational_point -> infra (infra_id));
diesel::joinable!(infra_layer_psl_sign -> infra (infra_id));
diesel::joinable!(infra_layer_signal -> infra (infra_id));
diesel::joinable!(infra_layer_speed_section -> infra (infra_id));
diesel::joinable!(infra_layer_switch -> infra (infra_id));
diesel::joinable!(infra_layer_track_section -> infra (infra_id));
diesel::joinable!(infra_object_buffer_stop -> infra (infra_id));
diesel::joinable!(infra_object_detector -> infra (infra_id));
diesel::joinable!(infra_object_electrification -> infra (infra_id));
diesel::joinable!(infra_object_extended_switch_type -> infra (infra_id));
diesel::joinable!(infra_object_level_crossing -> infra (infra_id));
diesel::joinable!(infra_object_neutral_section -> infra (infra_id));
diesel::joinable!(infra_object_operational_point -> infra (infra_id));
diesel::joinable!(infra_object_route -> infra (infra_id));
diesel::joinable!(infra_object_signal -> infra (infra_id));
diesel::joinable!(infra_object_speed_section -> infra (infra_id));
diesel::joinable!(infra_object_switch -> infra (infra_id));
diesel::joinable!(infra_object_track_section -> infra (infra_id));
diesel::joinable!(macro_node -> scenario (scenario_id));
diesel::joinable!(macro_note -> scenario (scenario_id));
diesel::joinable!(project -> document (image_id));
diesel::joinable!(rolling_stock_livery -> document (compound_image_id));
diesel::joinable!(rolling_stock_livery -> rolling_stock (rolling_stock_id));
diesel::joinable!(rolling_stock_separate_image -> document (image_id));
diesel::joinable!(rolling_stock_separate_image -> rolling_stock_livery (livery_id));
diesel::joinable!(scenario -> authn_user (created_by));
diesel::joinable!(scenario -> electrical_profile_set (electrical_profile_set_id));
diesel::joinable!(scenario -> infra (infra_id));
diesel::joinable!(scenario -> scenario_folder (folder_id));
diesel::joinable!(scenario -> study (study_id));
diesel::joinable!(scenario_folder -> authn_user (created_by));
diesel::joinable!(scenario_folder -> document (image_id));
diesel::joinable!(scenario_timetable -> scenario (scenario_id));
diesel::joinable!(scenario_timetable -> timetable (timetable_id));
diesel::joinable!(search_group -> authn_group (id));
diesel::joinable!(search_journey_environment -> infra (infra_id));
diesel::joinable!(search_journey_environment_timetable -> search_journey_environment (search_journey_environment_id));
diesel::joinable!(search_journey_environment_timetable -> timetable (timetable_id));
diesel::joinable!(search_macro_node -> macro_node (id));
diesel::joinable!(search_operational_point -> infra_object_operational_point (id));
diesel::joinable!(search_project -> project (id));
diesel::joinable!(search_scenario -> scenario (id));
diesel::joinable!(search_signal -> infra_object_signal (id));
diesel::joinable!(search_study -> study (id));
diesel::joinable!(search_user -> authn_user (id));
diesel::joinable!(stdcm_request -> authn_user (created_by));
diesel::joinable!(stdcm_search_environment -> electrical_profile_set (electrical_profile_set_id));
diesel::joinable!(stdcm_search_environment -> infra (infra_id));
diesel::joinable!(stdcm_search_environment -> temporary_speed_limit_group (temporary_speed_limit_group_id));
diesel::joinable!(stdcm_search_environment -> timetable (timetable_id));
diesel::joinable!(stdcm_search_environment -> work_schedule_group (work_schedule_group_id));
diesel::joinable!(study -> project (project_id));
diesel::joinable!(temporary_speed_limit -> temporary_speed_limit_group (temporary_speed_limit_group_id));
diesel::joinable!(timetable -> catalog_entry (catalog_entry_id));
diesel::joinable!(train_schedule -> timetable (timetable_id));
diesel::joinable!(train_schedule_exception -> timetable (timetable_id));
diesel::joinable!(train_schedule_exception -> train_schedule (train_schedule_id));
diesel::joinable!(train_schedule_linking -> timetable (timetable_id));
diesel::joinable!(work_schedule -> work_schedule_group (work_schedule_group_id));

diesel::allow_tables_to_appear_in_same_query!(
    authn_group,
    authn_user,
    authn_user_identity,
    catalog_entry,
    document,
    electrical_profile_set,
    infra,
    infra_layer_buffer_stop,
    infra_layer_detector,
    infra_layer_electrification,
    infra_layer_error,
    infra_layer_level_crossing,
    infra_layer_neutral_section,
    infra_layer_neutral_sign,
    infra_layer_operational_point,
    infra_layer_psl_sign,
    infra_layer_signal,
    infra_layer_speed_section,
    infra_layer_switch,
    infra_layer_track_section,
    infra_object_buffer_stop,
    infra_object_detector,
    infra_object_electrification,
    infra_object_extended_switch_type,
    infra_object_level_crossing,
    infra_object_neutral_section,
    infra_object_operational_point,
    infra_object_route,
    infra_object_signal,
    infra_object_speed_section,
    infra_object_switch,
    infra_object_track_section,
    macro_node,
    macro_note,
    macro_note_history,
    project,
    rolling_stock,
    rolling_stock_livery,
    rolling_stock_separate_image,
    scenario,
    scenario_folder,
    scenario_timetable,
    search_group,
    search_journey_environment,
    search_journey_environment_timetable,
    search_macro_node,
    search_operational_point,
    search_project,
    search_scenario,
    search_signal,
    search_study,
    search_track,
    search_user,
    stdcm_request,
    stdcm_search_environment,
    study,
    sub_categories,
    temporary_speed_limit,
    temporary_speed_limit_group,
    timetable,
    timetable_inheritance,
    towed_rolling_stock,
    train_schedule,
    train_schedule_exception,
    train_schedule_linking,
    train_schedule_round_trips,
    train_schedule_set,
    work_schedule,
    work_schedule_group,
);
