use editoast_derive::ViewError;
use thiserror::Error;

pub mod macro_nodes;
pub mod macro_notes;

#[derive(Debug, Error, ViewError)]
#[error("Scenario '{scenario_id}', could not be found")]
#[view_error(status = NOT_FOUND, context)]
pub(in crate::views) struct ScenarioNotFound {
    scenario_id: i64,
}
