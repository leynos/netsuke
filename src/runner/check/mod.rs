//! Dispatch and rendering for the `netsuke check` subcommand.
//!
//! The manifest is loaded, expanded, rendered, and lowered through the same
//! stages as a build, with impure template helpers disabled, and the resulting
//! artefacts are handed to the linter. No recipe runs and no build output is
//! created.
//!
//! Findings are the command's result rather than its failure mode: the
//! `--fail-on` threshold decides whether they are reported as a successful
//! result document or as a failure diagnostic. See
//! `docs/adrs/adr-0056-manifest-linting-under-netsuke-check.md`.

use anyhow::{Context, Result};
use monotony::MonotonicClock;

use crate::cli::{CheckArgs, Cli};
use crate::ir::BuildGraph;
use crate::lint::{self, Bounds, FailOn, Policy, PolicyError};
use crate::localization::{self, keys};
use crate::status::{LocalizationKey, PipelineStage, StatusReporter, report_pipeline_stage};

use super::error::RunnerError;
use super::generation;
use super::path_helpers::{ensure_manifest_exists, resolve_manifest_path};
use super::process;
use diagnostics::{CheckReport, FindingDiagnostic};
use telemetry::CheckFailure;

pub mod diagnostics;
mod documentation;
mod explain;
mod json;
pub(super) mod telemetry;
mod text;

/// Lint the selected manifest, or print the rule reference.
///
/// # Errors
///
/// Returns an error when a policy selector is invalid, when the manifest
/// cannot be resolved, loaded, rendered, or lowered, or when findings reach
/// the failure threshold.
pub(super) fn handle_check(
    cli: &Cli,
    args: &CheckArgs,
    reporter: &dyn StatusReporter,
    clock: &dyn MonotonicClock,
) -> Result<()> {
    telemetry::instrument_check(clock, || handle_check_inner(cli, args, reporter))
}

/// Execute the check flow while classifying failures for boundary telemetry.
fn handle_check_inner(
    cli: &Cli,
    args: &CheckArgs,
    reporter: &dyn StatusReporter,
) -> Result<(), CheckFailure> {
    if let Some(rule) = args.explain.as_deref() {
        let rules = explain::select(rule).map_err(CheckFailure::Policy)?;
        return explain::render(cli, &rules).map_err(CheckFailure::Output);
    }
    let policy = resolve_policy(&args.rule).map_err(CheckFailure::Policy)?;
    let threshold = parse_threshold(&args.fail_on).map_err(CheckFailure::Policy)?;
    let bounds = Bounds {
        limit: args.limit,
        threshold,
    };
    let report = analyse(cli, reporter, &policy, bounds).map_err(CheckFailure::Analysis)?;
    let output = if cli.json {
        CheckOutput::Json
    } else {
        CheckOutput::Human
    };
    emit(cli, &report, output).map_err(CheckFailure::Output)?;
    finish(report.report(), || output.findings(&report)).map_err(CheckFailure::Threshold)?;
    reporter.report_complete(status_key());
    Ok(())
}

/// Load the manifest, lower it, and lint the result.
fn analyse(
    cli: &Cli,
    reporter: &dyn StatusReporter,
    policy: &Policy,
    bounds: Bounds,
) -> Result<CheckReport> {
    let path = resolve_manifest_path(cli)?;
    ensure_manifest_exists(cli, &path)?;
    let mut on_stage = super::stage_reporting_callback(reporter);
    let budget_limits = cli.manifest_budget_limits()?;
    let loaded = generation::load_manifest_with_source(&path, budget_limits, Some(&mut on_stage))?;
    let graph = BuildGraph::from_manifest_for_shell_with_limits(
        &loaded.manifest,
        crate::recipe_shell::RecipeShell::host_default(),
        &budget_limits,
    )
    .context(localization::message(keys::RUNNER_CONTEXT_BUILD_GRAPH))?;
    report_pipeline_stage(reporter, PipelineStage::IrGenerationValidation, None);
    let outcome = lint::analyse_checked(
        lint::Request {
            source: loaded.source.clone(),
            manifest: &loaded.manifest,
            graph: &graph,
        },
        policy,
    )
    .map_err(|error| match error {
        lint::collection::Failure::Parse(failure) => RunnerError::CheckSourceIndex {
            message: localization::message(keys::CHECK_SOURCE_INDEX)
                .with_arg("path", loaded.name.clone())
                .with_arg("line", failure.line.to_string())
                .with_arg("reason", failure.message),
        },
        lint::collection::Failure::Limit(reason) => {
            let (stage, limit) = reason.diagnostic();
            RunnerError::CheckCollectionLimit {
                message: localization::message(keys::MANIFEST_BUDGET_EXCEEDED)
                    .with_arg("stage", stage)
                    .with_arg("limit", limit),
            }
        }
    })?;
    Ok(CheckReport::new(
        &loaded.name,
        loaded.source,
        outcome,
        bounds,
    ))
}

/// Select the check command's presentation independently of its threshold.
#[derive(Clone, Copy)]
enum CheckOutput {
    /// Escape decoded controls before miette adds terminal formatting.
    Human,
    /// Preserve the original finding message for JSON serialization.
    Json,
}

impl CheckOutput {
    /// Project threshold findings for the chosen output channel.
    fn findings(self, report: &CheckReport) -> Vec<FindingDiagnostic> {
        match self {
            Self::Human => report.human_diagnostics(),
            Self::Json => report.diagnostics(),
        }
    }
}

/// Write the report in whichever mode the caller selected.
///
/// A failing report writes nothing here: the threshold diagnostic carries
/// every finding, so rendering them twice would duplicate the output in human
/// mode and would put a result document on stdout in JSON mode.
fn emit(cli: &Cli, report: &CheckReport, output: CheckOutput) -> Result<()> {
    if report.report().is_failure() {
        return Ok(());
    }
    let rendered = match output {
        CheckOutput::Json => json::render_result(report)?,
        CheckOutput::Human => text::render(report, cli),
    };
    process::write_text_stdout(&rendered)
}

/// Request findings only when the domain verdict requires a threshold error.
fn finish(
    domain_report: &lint::Report,
    findings: impl FnOnce() -> Vec<FindingDiagnostic>,
) -> Result<()> {
    if !domain_report.is_failure() {
        return Ok(());
    }
    // `failing_count` spans the whole run, so `reported` must too: counting
    // only the findings left after `--limit` could read "3 of 1 reported".
    let reported = domain_report.findings().len() + domain_report.truncated();
    let message = localization::message(keys::CHECK_THRESHOLD_EXCEEDED)
        .with_arg("severity", domain_report.threshold().as_str())
        .with_arg("reported", reported.to_string())
        .with_arg("failing", domain_report.failing_count().to_string());
    Err(RunnerError::LintThresholdExceeded {
        message,
        help: localization::message(keys::CHECK_THRESHOLD_EXCEEDED_HELP),
        findings: findings(),
    }
    .into())
}

/// The localization key naming this command in status output.
fn status_key() -> LocalizationKey {
    keys::STATUS_TOOL_CHECK.into()
}

/// Resolve the policy selectors, localizing any rejection.
fn resolve_policy(selectors: &[String]) -> Result<Policy> {
    Policy::resolve(selectors).map_err(|error| {
        RunnerError::CheckPolicy {
            message: localize_policy_error(&error),
        }
        .into()
    })
}

/// Render a policy failure through the localization catalogue.
fn localize_policy_error(error: &PolicyError) -> localization::LocalizedMessage {
    match error {
        PolicyError::Malformed { selector } => {
            localization::message(keys::CHECK_RULE_MALFORMED).with_arg("selector", selector.clone())
        }
        PolicyError::UnknownName { name } => {
            localization::message(keys::CHECK_RULE_UNKNOWN).with_arg("name", name.clone())
        }
        PolicyError::UnknownSeverity { name, severity } => {
            localization::message(keys::CHECK_RULE_SEVERITY)
                .with_arg("name", name.clone())
                .with_arg("severity", severity.clone())
                .with_arg("values", lint::SEVERITY_VALUES)
        }
    }
}

/// Parse the failure threshold, localizing any rejection.
fn parse_threshold(value: &str) -> Result<FailOn> {
    value.parse::<FailOn>().map_err(|rejected| {
        RunnerError::CheckPolicy {
            message: localization::message(keys::CHECK_FAIL_ON_INVALID)
                .with_arg("value", rejected)
                .with_arg("values", lint::FAIL_ON_VALUES),
        }
        .into()
    })
}

#[cfg(test)]
mod tests;
