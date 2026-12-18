use educe::Educe;
use serde::Deserialize;
use serde::Serialize;

use crate::primitives::NonBlankString;

#[derive(Debug, Educe, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
#[serde(deny_unknown_fields)]
#[educe(Default)]
pub struct TrackSectionSncfExtension {
    pub line_code: i32,
    #[educe(Default = "line_test".into())]
    #[cfg_attr(feature = "utoipa", schema(inline))]
    pub line_name: NonBlankString,
    pub track_number: i32,
    #[educe(Default = "track_test".into())]
    #[cfg_attr(feature = "utoipa", schema(inline))]
    pub track_name: NonBlankString,
}
