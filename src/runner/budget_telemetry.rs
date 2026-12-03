//! Resolve whether a command's manifest load contributes build-budget telemetry.
//!
//! Discovery queries use the manifest-query registration, which ADR-0050
//! Addendum E excludes from the budget usage counters. Promotion consults this
//! decision so query failures keep their redacted diagnostic without recording
//! the build counter or warning.

use crate::cli::{Cli, Commands, HelpArgs, HelpTopic};

/// Report whether the selected command contributes build-budget telemetry.
///
/// An absent command defaults to `build`, which is a full load.
pub(super) fn records_build_budget_telemetry(cli: &Cli) -> bool {
    cli.command
        .as_ref()
        .is_none_or(command_records_build_budget_telemetry)
}

/// Report whether one command's manifest load contributes build-budget telemetry.
///
/// `check` and `help targets` select the `ManifestQuery` registration; every
/// other command uses a full or test load with its own telemetry policy.
pub(super) const fn command_records_build_budget_telemetry(command: &Commands) -> bool {
    match command {
        #[cfg(feature = "lint")]
        Commands::Check(_) => false,
        Commands::Help(HelpArgs {
            topic: Some(HelpTopic::Targets(_)),
        }) => false,
        _ => true,
    }
}
