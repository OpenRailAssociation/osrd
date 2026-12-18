use std::collections::HashMap;

use crate::primitives::Identifier;
use educe::Educe;
use serde::Deserialize;
use serde::Serialize;

use super::Direction;
use super::DirectionalTrackRange;
use super::Waypoint;
use crate::primitives::OSRDIdentified;
use crate::primitives::OSRDTyped;
use crate::primitives::ObjectType;

#[derive(Debug, Educe, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
#[serde(deny_unknown_fields)]
#[educe(Default)]
pub struct Route {
    #[cfg_attr(feature = "utoipa", schema(inline))]
    pub id: Identifier,
    pub entry_point: Waypoint,
    #[educe(Default = Direction::StartToStop)]
    pub entry_point_direction: Direction,
    pub exit_point: Waypoint,
    #[cfg_attr(feature = "utoipa", schema(inline))]
    pub release_detectors: Vec<Identifier>,
    #[cfg_attr(feature = "utoipa", schema(inline))]
    pub switches_directions: HashMap<Identifier, Identifier>,
}

impl OSRDTyped for Route {
    fn get_type() -> ObjectType {
        ObjectType::Route
    }
}

impl OSRDIdentified for Route {
    fn get_id(&self) -> &String {
        &self.id
    }
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct RoutePath {
    pub track_ranges: Vec<DirectionalTrackRange>,
    #[cfg_attr(feature = "utoipa", schema(inline))]
    pub switches_directions: Vec<SwitchDirection>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct SwitchDirection {
    #[cfg_attr(feature = "utoipa", schema(inline))]
    pub switch_id: Identifier,
    #[cfg_attr(feature = "utoipa", schema(inline))]
    pub group_id: Identifier,
}
