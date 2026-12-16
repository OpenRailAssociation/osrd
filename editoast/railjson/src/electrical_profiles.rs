use serde::Deserialize;
use serde::Serialize;
use std::collections::HashMap;

use super::TrackRange;

#[derive(Debug, Serialize, Deserialize, PartialEq, Clone)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct ElectricalProfile {
    #[cfg_attr(feature = "utoipa", schema(example = "A"))]
    pub value: String,
    #[cfg_attr(feature = "utoipa", schema(example = "1"))]
    pub power_class: String,
    pub track_ranges: Vec<TrackRange>,
}

#[derive(Debug, Serialize, Deserialize, PartialEq, Clone)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct LevelValues(Vec<String>);

#[derive(Debug, Serialize, Deserialize, PartialEq, Clone)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct ElectricalProfileSetData {
    pub levels: Vec<ElectricalProfile>,
    pub level_order: HashMap<String, LevelValues>,
}
