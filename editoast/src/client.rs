pub mod electrical_profiles_commands;
pub mod garbage_collector;
pub mod group;
pub mod healthcheck;
pub mod import_rolling_stock;
pub mod infra_commands;
mod openfga_config;
mod postgres_config;
pub mod roles;
pub mod runserver;
pub mod search_commands;
pub mod search_journey_env_commands;
pub mod stdcm_search_env_commands;
mod telemetry_config;
mod trains_traffic;
pub mod user;
mod valkey_config;

#[cfg(debug_assertions)]
pub mod clean_test_env;

use clap::Parser;
use clap::Subcommand;
use clap::ValueEnum;
use group::GroupCommand;
use import_rolling_stock::ImportRollingStockArgs;
use infra_commands::InfraCommands;
use openfga_config::OpenfgaConfig;
pub use postgres_config::PostgresConfig;
use roles::RolesCommand;
use runserver::CoreArgs;
use runserver::RunserverArgs;
use search_commands::SearchCommands;
use search_journey_env_commands::SearchJourneyEnvCommands;
use stdcm_search_env_commands::StdcmSearchEnvCommands;
pub use telemetry_config::TelemetryConfig;
pub use telemetry_config::TelemetryKind;
use user::UserCommand;
pub use valkey_config::ValkeyConfig;

use crate::views::OpenApiRoot;
use crate::views::legacy_error_schemas::add_legacy_error_schemas;
use crate::views::service_router;

#[derive(Parser, Debug)]
#[command(author, version)]
pub struct Client {
    #[command(flatten)]
    pub postgres_config: PostgresConfig,
    #[command(flatten)]
    pub valkey_config: ValkeyConfig,
    #[command(flatten)]
    pub telemetry_config: TelemetryConfig,
    #[command(flatten)]
    pub openfga_config: OpenfgaConfig,
    #[arg(long, env, value_enum, default_value_t = Color::Auto)]
    pub color: Color,
    /// OSRD version (used for cache keys, always provide in production)
    #[clap(long, env = "OSRD_GIT_DESCRIBE")]
    pub app_version: Option<String>,
    #[command(subcommand)]
    pub command: Commands,
}

#[derive(ValueEnum, Debug, Default, Clone)]
pub enum Color {
    Never,
    Always,
    #[default]
    Auto,
}

#[derive(Subcommand, Debug)]
pub enum Commands {
    Runserver(Box<RunserverArgs>), // suppresses clippy lint about variant size
    /// Delete test databases, cached database templates, and test OpenFGA stores.
    ///
    /// Do not run while tests are running: connections to test databases are terminated.
    #[cfg(debug_assertions)]
    CleanTestEnv,
    #[command(
        subcommand,
        about,
        long_about = "Commands related to electrical profile sets"
    )]
    ElectricalProfiles(electrical_profiles_commands::ElectricalProfilesCommands),
    ImportRollingStock(ImportRollingStockArgs),
    ImportTowedRollingStock(ImportRollingStockArgs),
    #[command(about, long_about = "Prints the OpenApi of the service")]
    Openapi,
    #[command(subcommand, about, long_about = "Search engine related commands")]
    Search(SearchCommands),
    #[command(subcommand, about, long_about = "Infrastructure related commands")]
    Infra(InfraCommands),
    #[command(
        subcommand,
        about,
        long_about = "STDCM search environment management commands"
    )]
    STDCMSearchEnv(StdcmSearchEnvCommands),
    #[command(subcommand, about, long_about = "Roles related commands")]
    Roles(RolesCommand),
    #[command(subcommand, about, long_about = "Group related commands")]
    Group(GroupCommand),
    #[command(subcommand, about, long_about = "User related commands")]
    User(UserCommand),
    #[command(about, long_about = "Healthcheck")]
    Healthcheck(CoreArgs),
    #[command(
        about,
        long_about = "Garbage collector.\nWarning: tuple deletions in OpenFGA are not idempotent,
        so do not run this command multiple times concurrently or setup some external locking."
    )]
    Gc,
    #[command(
        subcommand,
        about,
        long_about = "Search journey environment management commands"
    )]
    SearchJourneyEnv(SearchJourneyEnvCommands),
}

/// Prints the OpenApi to stdout
pub fn print_openapi() {
    let openapi = OpenApiRoot(service_router()).build(add_legacy_error_schemas);
    print!("{}", serde_norway::to_string(&openapi).unwrap());
}

#[cfg(test)]
pub fn generate_temp_file<T: serde::Serialize>(object: &T) -> tempfile::NamedTempFile {
    use std::io::Write as _;
    let mut tmp_file = tempfile::NamedTempFile::new().unwrap();
    write!(tmp_file, "{}", serde_json::to_string(object).unwrap()).unwrap();
    tmp_file
}
