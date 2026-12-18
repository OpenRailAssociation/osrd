use serde::Deserialize;
use serde::Serialize;

use crate::primitives::Identifier;

/// A track location is a track section and an offset
#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct TrackLocation {
    /// The track section UUID
    #[cfg_attr(feature = "utoipa", schema(inline))]
    pub track_section: Identifier,
    /// The offset on the track section in meters
    pub offset: f64,
}
