use serde::Deserialize;
use serde::Serialize;
use strum::FromRepr;

#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq, Hash, FromRepr)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub enum LoadingGaugeType {
    G1,
    G2,
    GA,
    GB,
    GB1,
    GC,
    #[serde(rename = "FR3.3")]
    Fr3_3,
    #[serde(rename = "FR3.3/GB/G2")]
    Fr3_3GbG2,
    #[serde(rename = "GLOTT")]
    Glott,
}
