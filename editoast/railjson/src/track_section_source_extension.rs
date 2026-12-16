use serde::Deserialize;
use serde::Serialize;

use crate::primitives::NonBlankString;

#[derive(Debug, Default, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
#[serde(deny_unknown_fields)]
pub struct TrackSectionSourceExtension {
    #[cfg_attr(feature = "utoipa", schema(inline))]
    pub name: NonBlankString,
    #[cfg_attr(feature = "utoipa", schema(inline))]
    pub id: NonBlankString,
}
