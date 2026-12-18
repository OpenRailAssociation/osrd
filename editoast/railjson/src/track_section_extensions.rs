use serde::Deserialize;
use serde::Serialize;

use crate::TrackSectionSncfExtension;
use crate::TrackSectionSourceExtension;

#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
#[serde(deny_unknown_fields)]
pub struct TrackSectionExtensions {
    pub sncf: Option<TrackSectionSncfExtension>,
    #[cfg_attr(feature = "utoipa", schema(inline))]
    pub source: Option<TrackSectionSourceExtension>,
}
