pub mod graph;
pub mod new_train;
pub mod past_train;
pub mod trains_traffic;

use std::sync::Arc;

use derive_more::Deref;
use derive_more::Display;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Display, Deref)]
pub struct OperationalPoint(pub Arc<str>);
