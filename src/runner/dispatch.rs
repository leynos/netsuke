//! Dispatch parsed commands and emit their successful JSON result documents.

#[cfg(feature = "lint")]
use super::check;
use super::dyndep::{materialize_dyndep_bundle, prune_dyndep_bundle};
use super::phony_state::refuse_reserved_declarations;
use super::recipe_shell::telemetry::{LegacyRecipeOperation, instrument_legacy_recipe_operation};
use super::{
    ExecutionContext, NinjaContent, NinjaToolSpec, Workspace, generate_ninja_with_shell, graph,
    handle_build, handle_ninja_tool, help, process, resolve_output_path,
};
#[cfg(feature = "lint")]
use crate::cli::CheckArgs;
use crate::cli::{BuildArgs, Cli, Commands, HelpArgs, HelpTopic};
use crate::display_plan::DisplayPlan;
use crate::localization::keys;
use crate::result_json;
use anyhow::{Context, Result};

/// Dispatch a parsed `command` to its subcommand handler.
///
/// # Errors
///
/// Returns an error when the selected subcommand handler fails.
pub(super) fn execute(cli: &Cli, command: Commands, context: &ExecutionContext<'_>) -> Result<()> {
    match command {
        Commands::Build(args) => execute_build(cli, &args, context),
        #[cfg(feature = "lint")]
        Commands::Check(args) => {
            execute_check(cli, &args, context.reporter, context.graph_generation.clock)
        }
        Commands::Generate { output } => handle_generate(cli, output.as_ref(), context),
        Commands::Clean => execute_clean(cli, context),
        Commands::Graph(args) => graph::handle_graph(cli, &args, context),
        Commands::Help(args) => execute_help(cli, &args, context.display_plan, context.reporter),
    }
}

/// Render help for the requested topic, or the root help when no topic is given.
///
/// Clap's own `--help` path renders through clap's colour choice; these
/// renderer paths build the same `Command` themselves, so they take the plan's
/// resolved stdout colour rather than deciding again.
///
/// # Errors
///
/// Returns an error when the requested help text cannot be rendered or written.
pub(super) fn execute_help(
    cli: &Cli,
    args: &HelpArgs,
    plan: DisplayPlan,
    reporter: &dyn crate::status::StatusReporter,
) -> Result<()> {
    let colour = plan.stdout_colour();
    match args.topic.as_ref() {
        None => help::render_root_help(colour),
        Some(HelpTopic::Targets(target_args)) => {
            help::handle_help_targets(cli, target_args.edges, plan, reporter)
        }
        Some(HelpTopic::Build) => help::render_subcommand_help("build", colour),
        #[cfg(feature = "lint")]
        Some(HelpTopic::Check) => help::render_subcommand_help("check", colour),
        Some(HelpTopic::Clean) => help::render_subcommand_help("clean", colour),
        Some(HelpTopic::Graph) => help::render_subcommand_help("graph", colour),
        Some(HelpTopic::Generate) => help::render_subcommand_help("generate", colour),
    }
}

/// Lint the selected manifest without generating or running a build.
///
/// The handler owns its own output, including the JSON result document, so
/// this dispatcher does not add the usual command result: a check that passes
/// has already written its findings, and a check that fails returns the
/// threshold diagnostic instead.
///
/// # Errors
///
/// Returns an error when the manifest cannot be linted or when findings reach
/// the failure threshold.
#[cfg(feature = "lint")]
pub(super) fn execute_check(
    cli: &Cli,
    args: &CheckArgs,
    reporter: &dyn crate::status::StatusReporter,
    clock: &dyn monotony::MonotonicClock,
) -> Result<()> {
    check::handle_check(cli, args, reporter, clock)
}

/// Run the build through Ninja and emit its successful JSON result when
/// `cli.json` is enabled.
///
/// # Errors
///
/// Returns an error when the build fails or the JSON result cannot be written.
fn execute_build(cli: &Cli, args: &BuildArgs, context: &ExecutionContext<'_>) -> Result<()> {
    handle_build(cli, args, context)?;
    write_json_result(cli, "build", None)
}

/// Generate the Ninja bundle under bounded operation telemetry.
///
/// # Errors
///
/// Returns an error when the interpreter binding cannot be resolved or the
/// bundle cannot be generated, published, or written.
fn handle_generate(
    cli: &Cli,
    output: Option<&std::path::PathBuf>,
    context: &ExecutionContext<'_>,
) -> Result<()> {
    instrument_legacy_recipe_operation(
        LegacyRecipeOperation::Generate,
        context.graph_generation.recipe_shell,
        || execute_generate(cli, output, context),
    )
}

/// Generate the Ninja bundle and write it to a file, stdout, or JSON.
///
/// The selected output follows the CLI preference: an `--output` path to a
/// file, the rendered Ninja text to stdout, or the JSON envelope.
///
/// # Errors
///
/// Returns an error when generation, sidecar publication, pruning, or output
/// writing fails.
fn execute_generate(
    cli: &Cli,
    output: Option<&std::path::PathBuf>,
    context: &ExecutionContext<'_>,
) -> Result<()> {
    let graph_generation = context.graph_generation.with_interpreter_binding(
        super::recipe_shell::resolve_interpreter_binding(context.graph_generation.recipe_shell)?,
    );
    let parts = generate_ninja_with_shell(cli, context.reporter, None, &graph_generation)?
        .into_build_parts();
    let workspace = Workspace::resolve(cli)?;
    let reservation = refuse_reserved_declarations(&workspace, &cli.file, &parts.declared_paths)?;
    let publication = materialize_dyndep_bundle(&workspace, &reservation, &parts.bundle)?;
    prune_dyndep_bundle(
        &workspace,
        &reservation,
        parts.bundle.dyndep_files(),
        &publication,
    )?;
    let ninja = NinjaContent::new(parts.bundle.into_parts().0);
    if let Some(file) = output {
        let output_path = resolve_output_path(cli, file.as_path());
        process::write_ninja_file(output_path.as_ref(), &ninja)?;
    } else if cli.json {
        write_json_result(cli, "generate", Some(ninja.as_str()))?;
    } else {
        process::write_ninja_stdout(&ninja)?;
    }
    context
        .reporter
        .report_complete(keys::STATUS_TOOL_GENERATE.into());
    let json_result = if output.is_some() {
        write_json_result(cli, "generate", None)?;
        Ok(())
    } else {
        Ok(())
    };
    drop(publication);
    json_result
}

/// Run Ninja's `clean` tool and emit its successful JSON result.
///
/// # Errors
///
/// Returns an error when the clean tool fails or, when `cli.json` is enabled,
/// the JSON result cannot be written.
fn execute_clean(cli: &Cli, context: &ExecutionContext<'_>) -> Result<()> {
    handle_ninja_tool(
        cli,
        NinjaToolSpec {
            name: "clean",
            key: keys::STATUS_TOOL_CLEAN.into(),
            prune_after_success: true,
        },
        context,
    )?;
    write_json_result(cli, "clean", None)
}

/// Render and write the successful JSON result document when `cli.json` is set.
///
/// # Errors
///
/// Returns an error when JSON serialization or the stdout write fails.
fn write_json_result(cli: &Cli, command: &str, content: Option<&str>) -> Result<()> {
    if !cli.json {
        return Ok(());
    }
    let rendered = result_json::render_result_json(command, content)
        .context("serialize successful command result")?;
    process::write_text_stdout(&rendered)
}
