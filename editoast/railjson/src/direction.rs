use serde::Deserialize;
use serde::Serialize;

#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
#[serde(deny_unknown_fields, rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Direction {
    StartToStop,
    StopToStart,
}

impl Direction {
    #[must_use]
    pub fn toggle(self) -> Self {
        match self {
            Self::StartToStop => Self::StopToStart,
            Self::StopToStart => Self::StartToStop,
        }
    }
}
