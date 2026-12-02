//! Tests for the command-level build-budget telemetry scope.
//!
//! Only full build paths contribute the exhaustion counter and warning;
//! manifest-query commands must keep the redacted diagnostic without the usage
//! telemetry. These cases cover the command mapping that drives promotion.

use crate::cli::{BuildArgs, Commands, GraphArgs, HelpArgs, HelpTargetsArgs, HelpTopic};
use crate::runner::budget_telemetry::command_records_build_budget_telemetry;

/// Discovery queries must not contribute build usage telemetry.
#[test]
fn query_commands_exclude_build_budget_telemetry() {
    let help_targets = Commands::Help(HelpArgs {
        topic: Some(HelpTopic::Targets(HelpTargetsArgs::default())),
    });
    assert!(
        !command_records_build_budget_telemetry(&help_targets),
        "help targets is a manifest-query load"
    );
    #[cfg(feature = "lint")]
    assert!(
        !command_records_build_budget_telemetry(
            &Commands::Check(crate::cli::CheckArgs::default(),)
        ),
        "check is a manifest-query load"
    );
}

/// Every full build command keeps the exhaustion counter and warning.
#[test]
fn build_commands_keep_build_budget_telemetry() {
    for command in [
        Commands::Build(BuildArgs::default()),
        Commands::Generate { output: None },
        Commands::Graph(GraphArgs::default()),
        Commands::Clean,
        Commands::Help(HelpArgs { topic: None }),
    ] {
        assert!(
            command_records_build_budget_telemetry(&command),
            "{command:?} must keep build-budget telemetry"
        );
    }
}
