use std::collections::HashMap;

use educe::Educe;
use geos::geojson::JsonValue;
use serde::Deserialize;
use serde::Serialize;
use utoipa::ToSchema;

use super::Direction;
use super::Side;
use crate::primitives::Identifier;
use crate::primitives::NonBlankString;
use crate::primitives::OSRDIdentified;
use crate::primitives::OSRDTyped;
use crate::primitives::ObjectType;

#[derive(Debug, Educe, Clone, Deserialize, Serialize, PartialEq, ToSchema)]
#[educe(Default)]
pub struct Signal {
    #[schema(inline)]
    pub id: Identifier,
    #[educe(Default = "InvalidRef".into())]
    #[schema(inline)]
    pub track: Identifier,
    pub position: f64,
    #[educe(Default = Direction::StartToStop)]
    pub direction: Direction,
    #[educe(Default = 400.)]
    pub sight_distance: f64,
    #[serde(default)]
    #[schema(inline)]
    pub logical_signals: Vec<LogicalSignal>,
    #[serde(default)]
    pub extensions: SignalExtensions,
    #[serde(flatten)]
    #[schema(value_type = HashMap<String, serde_json::Value>)]
    pub extras: HashMap<String, JsonValue>,
}

#[derive(Debug, Default, Clone, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
pub struct LogicalSignal {
    pub signaling_system: String,
    pub next_signaling_systems: Vec<String>,
    #[schema(inline)]
    pub settings: HashMap<NonBlankString, NonBlankString>,
    #[schema(inline)]
    pub default_parameters: HashMap<NonBlankString, NonBlankString>,
    #[schema(inline)]
    pub conditional_parameters: Vec<ConditionalParameters>,
}

#[derive(Debug, Default, Clone, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
pub struct ConditionalParameters {
    #[schema(inline)]
    pub on_route: NonBlankString,
    #[schema(inline)]
    pub parameters: HashMap<NonBlankString, NonBlankString>,
}

#[derive(Debug, Default, Clone, Deserialize, Serialize, PartialEq, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct SignalExtensions {
    pub sncf: Option<SignalSncfExtension>,
}

#[derive(Debug, Default, Clone, Deserialize, Serialize, PartialEq, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct SignalSncfExtension {
    pub label: String,
    #[serde(default)]
    pub side: Side,
    pub kp: String,
}

impl OSRDTyped for Signal {
    fn get_type() -> ObjectType {
        ObjectType::Signal
    }
}

impl OSRDIdentified for Signal {
    fn get_id(&self) -> &String {
        &self.id
    }
}

#[cfg(test)]
mod tests {
    use serde_json::from_str;

    use super::SignalExtensions;

    #[test]
    fn signal_extensions_deserialization() {
        from_str::<SignalExtensions>(r#"{}"#).unwrap();
    }
}
