//! CLI execution and command dispatch.
//!
//! Provides execution orchestration; build work streams through Ninja (default
//! `ninja`, overridable with `NETSUKE_NINJA`).

mod budget_telemetry;
mod build_targets;
#[cfg(test)]
mod callsite_interest_reproduction;
#[cfg(feature = "lint")]
mod check;
mod console_telemetry;
mod dispatch;
mod dyndep;
mod error;
mod failure_diagnostic;
mod manifest_structure_telemetry;
mod reporter;
#[cfg(test)]
pub(crate) mod test_fixtures;
use crate::cli::{BuildArgs, Cli, Commands};
use crate::display_plan::DisplayPlan;
use crate::localization::keys;
use crate::manifest;
use crate::status::{LocalizationKey, PipelineStage, StatusReporter, report_pipeline_stage};
use anyhow::{Context, Result};
use budget_telemetry::records_build_budget_telemetry;
pub use camino::{Utf8Path, Utf8PathBuf};
use failure_diagnostic::ninja_failure;
// `check_diagnostics` predates the move under `check/`; keep the public path.
#[cfg(feature = "lint")]
pub use check::diagnostics as check_diagnostics;
#[cfg(feature = "lint")]
pub use check::diagnostics::FindingDiagnostic;
pub use console_telemetry::{
    NINJA_BUILD_CONSOLE_EDGES_TOTAL, NINJA_BUILD_EXECUTION_DURATION, NINJA_BUILD_EXECUTIONS_TOTAL,
};
pub use dyndep::generation_telemetry::{
    BUNDLE_CONSOLE_EDGES_TOTAL, BUNDLE_GENERATION_DURATION, BUNDLE_GENERATIONS_TOTAL,
};
pub use error::RunnerError;
use monotony::StdMonotonicClock;
use tracing::info;

/// Default Ninja executable to invoke.
pub const NINJA_PROGRAM: &str = "ninja";
mod generation;
/// Environment variable override for the Ninja executable.
///
/// # Examples
///
/// ```rust,no_run
/// use netsuke::runner::NINJA_ENV;
///
/// if let Ok(ninja) = std::env::var(NINJA_ENV) {
///     println!("using ninja override: {ninja}");
/// }
/// ```
pub const NINJA_ENV: &str = "NETSUKE_NINJA";

mod graph;
mod help;
mod ninja;
mod path_helpers;
mod phony_state;
mod process;
mod recipe_shell;
pub use build_targets::BuildTargets;
#[cfg(feature = "lint")]
pub use check::telemetry::{CHECK_DURATION, CHECK_TOTAL};
pub use ninja::{NinjaContent, run_ninja, run_ninja_tool};
pub use process::{
    CommandEnv, FORWARD_FAILURE_LABELS, FORWARD_FAILURES_TOTAL, MAX_RETAINED_DYNDEP_FILES,
    NINJA_STATUS_OVERSIZED_LINES_TOTAL, NinjaBuildRequest, NinjaExitError, NinjaJobCount,
    NinjaProcessOptions, NinjaToolRequest, StderrMode, run_ninja_tool_with, run_ninja_with,
};
pub use recipe_shell::telemetry::{
    BASH_PREFLIGHT_TOTAL, LEGACY_RECIPE_EXECUTION_DURATION, LEGACY_RECIPE_EXECUTIONS_TOTAL,
    RECIPE_SHELL_RESOLUTIONS_TOTAL,
};

use dyndep::{materialize_dyndep_bundle, prune_dyndep_bundle};
use graph::generation::{GraphGenerationContext, generate_ninja_with_shell};
use path_helpers::resolve_output_path;
use phony_state::{refuse_reserved_declarations, reset_force_node};
use recipe_shell::telemetry::{LegacyRecipeOperation, instrument_legacy_recipe_operation};

/// Runtime dependencies shared by command dispatch handlers.
struct ExecutionContext<'a> {
    /// Resolved presentation choices shared by output adapters.
    display_plan: DisplayPlan,
    /// Status reporter shared by every stage of command dispatch.
    reporter: &'a dyn StatusReporter,
    /// Whether the command may stream task-progress updates.
    progress_enabled: bool,
    /// Resolved executable path used to invoke Ninja.
    ninja_program: &'a Utf8Path,
    /// Context that selects and measures graph generation.
    graph_generation: GraphGenerationContext<'a>,
}

/// Execute parsed [`Cli`] commands with their resolved display plan.
///
/// # Examples
///
/// ```no_run
/// use netsuke::cli::Cli;
/// use netsuke::display_plan::{TerminalFacts, resolve_display_plan};
/// use netsuke::runner;
///
/// let cli = Cli::default();
/// let plan = resolve_display_plan(cli.display_policies(), TerminalFacts::default());
/// runner::run(&cli, plan)?;
/// # Ok::<(), anyhow::Error>(())
/// ```
///
/// # Errors
///
/// Returns an error if manifest generation or the Ninja process fails.
pub fn run(cli: &Cli, plan: DisplayPlan) -> Result<()> {
    let records_telemetry = records_build_budget_telemetry(cli);
    run_with_ninja_program_resolver(cli, plan, None, process::resolve_ninja_program)
        .map_err(|error| error::promote_manifest_budget(error, records_telemetry))
}

/// Execute parsed commands with a Ninja executable selected by the caller.
///
/// # Examples
///
/// ```no_run
/// use camino::Utf8Path;
/// use netsuke::cli::Cli;
/// use netsuke::display_plan::{TerminalFacts, resolve_display_plan};
/// use netsuke::runner;
///
/// let cli = Cli::default();
/// let plan = resolve_display_plan(cli.display_policies(), TerminalFacts::default());
/// runner::run_with_ninja_program(&cli, plan, Utf8Path::new("ninja"))?;
/// # Ok::<(), anyhow::Error>(())
/// ```
///
/// # Errors
///
/// Returns an error if manifest generation or the selected Ninja process fails.
pub fn run_with_ninja_program(cli: &Cli, plan: DisplayPlan, program: &Utf8Path) -> Result<()> {
    let records_telemetry = records_build_budget_telemetry(cli);
    run_with_ninja_program_resolver(cli, plan, Some(program), || program.to_owned())
        .map_err(|error| error::promote_manifest_budget(error, records_telemetry))
}

/// Dispatch a command after resolving Ninja only for commands that require it.
fn run_with_ninja_program_resolver(
    cli: &Cli,
    plan: DisplayPlan,
    configured_program: Option<&Utf8Path>,
    resolve_program: impl FnOnce() -> Utf8PathBuf,
) -> Result<()> {
    let reporter = reporter::make_reporter(plan, cli.verbose && !cli.json);

    let command = cli.command.clone().unwrap_or(Commands::Build(BuildArgs {
        targets: Vec::new(),
    }));
    if let Commands::Help(args) = &command {
        return dispatch::execute_help(cli, args, plan, reporter.as_ref());
    }
    let clock = StdMonotonicClock;
    // `check` analyses the manifest without building it, so it is routed
    // before the Ninja program and recipe shell are resolved.
    #[cfg(feature = "lint")]
    if let Commands::Check(args) = &command {
        return dispatch::execute_check(cli, args, reporter.as_ref(), &clock);
    }
    let ninja_program = configured_program.map_or_else(resolve_program, Utf8Path::to_owned);
    let recipe_shell = recipe_shell::resolve_recipe_shell()?;
    let context = ExecutionContext {
        display_plan: plan,
        reporter: reporter.as_ref(),
        progress_enabled: plan.progress_enabled(),
        ninja_program: &ninja_program,
        graph_generation: GraphGenerationContext {
            recipe_shell,
            interpreter_binding: None,
            clock: &clock,
        },
    };
    dispatch::execute(cli, command, &context)
}

/// Resolve the manifest, generate the Ninja file and invoke the build.
///
/// # Errors
///
/// Returns an error if manifest generation or Ninja execution fails.
fn handle_build(cli: &Cli, args: &BuildArgs, context: &ExecutionContext<'_>) -> Result<()> {
    instrument_legacy_recipe_operation(
        LegacyRecipeOperation::Build,
        context.graph_generation.recipe_shell,
        || {
            let graph_generation = context.graph_generation.with_interpreter_binding(
                recipe_shell::resolve_interpreter_binding(context.graph_generation.recipe_shell)?,
            );
            execute_build(cli, args, context, &graph_generation)
        },
    )
}

/// Execute the build operation after runner telemetry begins.
///
/// # Errors
///
/// Returns an error if manifest generation or Ninja execution fails.
fn execute_build(
    cli: &Cli,
    args: &BuildArgs,
    context: &ExecutionContext<'_>,
    graph_generation: &GraphGenerationContext<'_>,
) -> Result<()> {
    let generated = generate_ninja_with_shell(
        cli,
        context.reporter,
        Some(keys::STATUS_TOOL_BUILD.into()),
        graph_generation,
    )?;
    let parts = generated.into_build_parts();
    let console_edge_count = parts.bundle.console_edge_count();
    // Generation cannot judge a spelling that only the working directory can
    // resolve, so the build refuses a manifest path that lands in generated
    // state before it publishes a sidecar, prunes an obsolete one, or removes
    // the force node. The check runs whether or not that state exists, because
    // a first build must refuse as firmly as a later one. Its proof is what
    // lets the reset below run at all.
    let reservation = refuse_reserved_declarations(cli, &parts.declared_paths)?;
    let publication = materialize_dyndep_bundle(cli, &parts.bundle)?;
    prune_dyndep_bundle(cli, parts.bundle.dyndep_files(), &publication)?;
    let ninja = NinjaContent::new(parts.bundle.into_parts().0);
    let command_list_targets = parts.command_list_targets;
    let targets = if args.targets.is_empty() {
        BuildTargets::new(&cli.default_targets)
    } else {
        BuildTargets::new(&args.targets)
    };

    // Ninja reads the force node's absence as "permanently dirty", so a
    // leftover path there would quietly turn off every forced edge. The
    // reservation proof is the refusal's own token, so the removal cannot run
    // before that check or destroy a path the check protects.
    reset_force_node(cli, reservation)?;
    let build_file = process::create_temp_ninja_file(&ninja)?;
    let build_path = build_file.as_path();
    let ninja_program = context.ninja_program;
    let ctx = || format!("running {ninja_program} with build file {build_path}");
    let options = ninja::ninja_process_options(cli).with_context(ctx)?;
    let env = CommandEnv::inherit();
    let build_request = process::NinjaBuildRequest {
        program: context.ninja_program,
        options: &options,
        build_file: build_path,
        targets: &targets,
        env: &env,
        stderr_mode: StderrMode::from_json_enabled(cli.json),
    };
    let clock = graph_generation.clock;
    let ninja_result = console_telemetry::instrument_ninja_build(clock, console_edge_count, || {
        if context.progress_enabled {
            let mut on_task_progress = reporter::on_task_progress_callback(context.reporter);
            process::run_ninja_with_command_list_targets(
                build_request,
                Some(&mut on_task_progress),
                &command_list_targets,
            )
        } else {
            ninja::run_ninja_with_command_list_targets(build_request, &command_list_targets)
        }
    });
    ninja_result.map_err(|error| ninja_failure(error, ctx))?;
    context
        .reporter
        .report_complete(keys::STATUS_TOOL_BUILD.into());
    drop(publication);
    Ok(())
}

/// Specification for a Ninja tool invocation: name and localization key.
#[derive(Clone, Copy)]
struct NinjaToolSpec<'a> {
    /// Ninja tool name passed to `-t`, e.g. `clean`.
    name: &'a str,
    /// Localization key for the completion status message.
    key: LocalizationKey,
    /// Whether to prune the dyndep bundle after a successful invocation.
    prune_after_success: bool,
}

/// Execute a Ninja tool using a temporary build file and CLI settings.
///
/// # Errors
///
/// Returns an error if manifest generation or Ninja execution fails.
fn handle_ninja_tool(
    cli: &Cli,
    tool: NinjaToolSpec<'_>,
    context: &ExecutionContext<'_>,
) -> Result<()> {
    instrument_legacy_recipe_operation(
        LegacyRecipeOperation::NinjaTool,
        context.graph_generation.recipe_shell,
        || {
            let graph_generation = context.graph_generation.with_interpreter_binding(
                recipe_shell::resolve_interpreter_binding(context.graph_generation.recipe_shell)?,
            );
            execute_ninja_tool(cli, tool, context, &graph_generation)
        },
    )
}

/// Execute a Ninja tool operation after runner telemetry begins.
///
/// # Errors
///
/// Returns an error if manifest generation or Ninja execution fails.
fn execute_ninja_tool(
    cli: &Cli,
    tool: NinjaToolSpec<'_>,
    context: &ExecutionContext<'_>,
    graph_generation: &GraphGenerationContext<'_>,
) -> Result<()> {
    info!(
        target: "netsuke::subcommand",
        subcommand = tool.name,
        "Preparing Ninja tool invocation"
    );
    let bundle =
        generate_ninja_with_shell(cli, context.reporter, Some(tool.key), graph_generation)?
            .into_bundle();
    let publication = materialize_dyndep_bundle(cli, &bundle)?;
    let (ninja_file, dyndep_files) = bundle.into_parts();
    let ninja = NinjaContent::new(ninja_file);

    let tmp = process::create_temp_ninja_file(&ninja)?;
    let build_path = tmp.as_path();

    let ctx = || {
        format!(
            "running {} -t {} with build file {}",
            context.ninja_program, tool.name, build_path
        )
    };
    let tool_result = if context.progress_enabled {
        let options = ninja::ninja_process_options(cli)?;
        let mut on_task_progress = reporter::on_task_progress_callback(context.reporter);
        process::run_ninja_tool_with_status(
            process::NinjaToolRequest {
                program: context.ninja_program,
                options: &options,
                build_file: build_path,
                tool: tool.name,
                env: &CommandEnv::inherit(),
                stderr_mode: StderrMode::from_json_enabled(cli.json),
            },
            &mut on_task_progress,
        )
    } else {
        ninja::run_ninja_tool_typed(context.ninja_program, cli, build_path, tool.name)
    };
    tool_result.map_err(|error| ninja_failure(error, ctx))?;
    if tool.prune_after_success {
        prune_dyndep_bundle(cli, &dyndep_files, &publication)?;
    }
    context.reporter.report_complete(tool.key);
    drop(publication);
    Ok(())
}

/// Map manifest-loading stages onto the status reporter's pipeline stages.
fn stage_reporting_callback(
    reporter: &dyn StatusReporter,
) -> impl FnMut(manifest::ManifestLoadStage) + '_ {
    move |stage: manifest::ManifestLoadStage| {
        let pipeline_stage = match stage {
            manifest::ManifestLoadStage::ManifestIngestion => PipelineStage::ManifestIngestion,
            manifest::ManifestLoadStage::InitialYamlParsing => PipelineStage::InitialYamlParsing,
            manifest::ManifestLoadStage::TemplateExpansion => PipelineStage::TemplateExpansion,
            manifest::ManifestLoadStage::FinalRendering => PipelineStage::FinalRendering,
        };
        report_pipeline_stage(reporter, pipeline_stage, None);
    }
}
/// Load the manifest, translating loading stages into reporter updates.
///
/// Thin reporting wrapper over [`generation::load_manifest`].
pub(super) fn load_manifest_with_stage_reporting(
    manifest_path: &Utf8PathBuf,
    inputs: &generation::ManifestLoadInputs,
    reporter: &dyn StatusReporter,
) -> Result<crate::ast::NetsukeManifest> {
    let mut on_stage = stage_reporting_callback(reporter);
    generation::load_manifest_for_build_with_limits(manifest_path, inputs, Some(&mut on_stage))
}

#[cfg(test)]
mod tests;
