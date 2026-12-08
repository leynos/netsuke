//! Ninja file generator.
//!
//! This module converts a [`crate::ir::BuildGraph`] into the textual
//! representation expected by the Ninja build system. The generator sorts
//! actions and edges to ensure deterministic output for snapshot tests. The
//! generated Ninja file is written by the runner and `generate` command for
//! downstream execution by the Ninja build system.

pub mod dyndep;
mod path_syntax;
mod rule_utils;

use dyndep::reject_reserved_paths;
pub use dyndep::{
    GeneratedDyndep, GeneratedNinja, generate_bundle, generate_bundle_with_interpreter,
};
pub(crate) use path_syntax::{reject_unsupported_path_characters, validated_ninja_path};
pub(crate) use rule_utils::{
    edge_requires_gates, graph_requires_dyndep, join, path_key, write_action_rules,
};

use crate::ir::BuildGraph;
use crate::localization::{self, keys};
use crate::power_shell_location::WindowsPowerShellLocationError;
use std::fmt::Write;

pub(crate) mod command_list;
mod error;
mod explicit_shell;

mod escape;
mod recipe_shell;
mod validation;
use validation::{
    validate_action_ids, validate_console_scheduling, validate_hidden_output_bindings,
};

pub use crate::recipe_shell::{InterpreterExecutable, InterpreterExecutableError, RecipeShell};
pub use error::NinjaGenError;
pub use explicit_shell::{generate_with_interpreter, generate_with_shell};
pub(crate) use recipe_shell::InterpreterBinding;
/// The interpreter one generation renders every recipe with.
///
/// The shell selection and the trusted executable binding are fixed for a whole
/// generation, so they travel together rather than as a pair of parameters on
/// every rendering call.
#[derive(Clone, Copy)]
pub(crate) struct RecipeInterpreter<'a> {
    /// Recipe shell selected for this generation.
    pub(crate) shell: RecipeShell,
    /// Trusted executable binding, or the unbound placeholder POSIX ignores.
    pub(crate) binding: InterpreterBinding<'a>,
}

impl<'a> RecipeInterpreter<'a> {
    /// Bundle one shell selection with its interpreter binding.
    pub(crate) const fn new(shell: RecipeShell, binding: InterpreterBinding<'a>) -> Self {
        Self { shell, binding }
    }
}
/// Write `key = value` to a Ninja file when `opt` holds a value.
///
/// The indented assignment is emitted only for present values, so optional
/// fields vanish from the generated file instead of being left blank.
macro_rules! write_kv {
    ($f:expr, $key:expr, $opt:expr) => {
        if let Some(val) = $opt {
            writeln!($f, "  {} = {}", $key, val)?;
        }
    };
}
/// Write `key = 1` to a Ninja file when `cond` is set.
///
/// Boolean flags are rendered as a `1` only when enabled, matching Ninja's
/// convention for switch-like variables.
macro_rules! write_flag {
    ($f:expr, $key:expr, $cond:expr) => {
        if $cond {
            writeln!($f, "  {} = 1", $key)?;
        }
    };
}

/// Name Ninja's built-in pool shared by edge rendering and validation.
const CONSOLE_POOL: &str = "console";

mod display_edge;
pub(crate) use display_edge::DisplayEdge;
mod edge_metadata;
mod force_run;
mod hidden_output;
pub use hidden_output::HIDDEN_OUTPUT_VARIABLE;
// Only in-crate tests compare the force node's component spelling against this
// constant; production code reaches it through `force_run` itself.
#[cfg(test)]
pub(crate) use force_run::FORCE_PATH;
mod named_action;
mod order;
mod output_dirs;
mod progress_label;
pub(crate) mod reserved_paths;
pub(crate) use named_action::NamedAction;
use order::{ordered_default_targets, ordered_edges};
/// Generate a Ninja build file as a string.
///
/// # Examples
/// ```
/// use netsuke::ast::{CommandIsolation, Recipe};
/// use netsuke::ir::{Action, BuildEdge, BuildGraph, EdgeOutputVisibility};
/// use camino::Utf8PathBuf;
/// let mut graph = BuildGraph::default();
/// graph.actions.insert("a".into(), Action {
///     recipe: Recipe::Command {
///         command: "true".into(),
///         isolation: CommandIsolation::Shared,
///     },
///     description: None, depfile: None, deps_format: None,
///     pool: None, restat: false, names_hidden_output: false
/// });
/// graph.insert_edge(BuildEdge {
///     action_id: "a".into(), inputs: Vec::new(),
///     implicit_deps: Vec::new(),
///     dependency_order: netsuke::ir::DependencyOrder::Parallel,
///     explicit_outputs: vec![Utf8PathBuf::from("out")],
///     implicit_outputs: Vec::new(), order_only_deps: Vec::new(),
///     progress_label: None, phony: false, always: false,
///     output_visibility: EdgeOutputVisibility::Buffered
/// }).expect("test graph output aliases must be unique");
/// # let result: Result<(), netsuke::ninja_gen::NinjaGenError> = (|| {
/// let text = netsuke::ninja_gen::generate(&graph)?;
/// assert!(text.contains("rule a"));
/// # Ok(())
/// # })();
/// # assert!(result.is_ok());
/// ```
///
/// # Errors
///
/// Returns [`NinjaGenError`] if an action identifier is not a usable Ninja
/// rule name, including the reserved `phony` key, a build edge references an
/// unknown action, a programmatic action has an empty command recipe, a
/// command-list entry starts
/// multiple background jobs, a command-list entry uses an unsupported `exec`
/// structure, a command-list `eval` payload cannot be analysed, a command-list
/// entry contains a Ninja control character, isolated mode is attached to a
/// non-list command, a PowerShell recipe exceeds its size limit, an isolated
/// PowerShell entry exceeds Windows' command-line limit, a graph path uses
/// Netsuke's reserved serial-ordering namespace, a console edge uses a
/// dependency-only action or conflicts with its custom pool, or writing to the
/// output fails.
pub fn generate(graph: &BuildGraph) -> Result<String, NinjaGenError> {
    let mut out = String::new();
    generate_into(graph, &mut out)?;
    Ok(out)
}

/// Write a Ninja build file to the provided writer.
///
/// # Examples
/// ```
/// use netsuke::ast::{CommandIsolation, Recipe};
/// use netsuke::ir::{Action, BuildEdge, BuildGraph, EdgeOutputVisibility};
/// use camino::Utf8PathBuf;
/// let mut graph = BuildGraph::default();
/// graph.actions.insert("a".into(), Action {
///     recipe: Recipe::Command {
///         command: "true".into(),
///         isolation: CommandIsolation::Shared,
///     },
///     description: None, depfile: None, deps_format: None,
///     pool: None, restat: false, names_hidden_output: false
/// });
/// graph.insert_edge(BuildEdge {
///     action_id: "a".into(), inputs: Vec::new(),
///     implicit_deps: Vec::new(),
///     dependency_order: netsuke::ir::DependencyOrder::Parallel,
///     explicit_outputs: vec![Utf8PathBuf::from("out")],
///     implicit_outputs: Vec::new(), order_only_deps: Vec::new(),
///     progress_label: None, phony: false, always: false,
///     output_visibility: EdgeOutputVisibility::Buffered
/// }).expect("test graph output aliases must be unique");
/// let mut out = String::new();
/// # let result: Result<(), netsuke::ninja_gen::NinjaGenError> = (|| {
/// netsuke::ninja_gen::generate_into(&graph, &mut out)?;
/// assert!(out.contains("build out: a"));
/// # Ok(())
/// # })();
/// # assert!(result.is_ok());
/// ```
///
/// # Errors
///
/// Returns [`NinjaGenError`] if an action identifier is not a usable Ninja
/// rule name, including the reserved `phony` key, a build edge references an
/// unknown action, a programmatic action has an empty command recipe, a
/// command-list entry starts
/// multiple background jobs, a command-list entry uses an unsupported `exec`
/// structure, a command-list `eval` payload cannot be analysed, a command-list
/// entry contains a Ninja control character, isolated mode is attached to a
/// non-list command, a PowerShell recipe exceeds its size limit, an isolated
/// PowerShell entry exceeds Windows' command-line limit, a graph path uses
/// Netsuke's reserved serial-ordering namespace, a console edge uses a
/// dependency-only action or conflicts with its custom pool, or writing to the
/// output fails.
pub fn generate_into<W: Write>(graph: &BuildGraph, out: &mut W) -> Result<(), NinjaGenError> {
    generate_into_with_shell(graph, out, RecipeShell::host_default())
}

/// Resolve the interpreter binding a public generation entry point can
/// establish on its own.
///
/// Windows PowerShell is resolved through the trusted system-directory locator
/// so a generated plan never carries an unqualified executable name. Other
/// shells keep their existing runner-owned resolution policy and bind nothing
/// here. Resolution happens only when the graph has a recipe to render, so a
/// dependency-only graph still renders where no interpreter can be bound.
///
/// # Errors
///
/// Returns [`NinjaGenError::InterpreterResolutionFailed`] when a graph with a
/// recipe to render needs Windows PowerShell and the trusted locator cannot
/// supply one.
pub(crate) fn resolve_default_interpreter(
    graph: &BuildGraph,
    shell: RecipeShell,
) -> Result<Option<InterpreterExecutable>, NinjaGenError> {
    resolve_default_interpreter_with(graph, shell, cfg!(windows), || {
        crate::power_shell_location::locate_windows_power_shell(
            &crate::power_shell_location::KnownFolderSystemDirectory,
        )
    })
}

/// Resolve the default interpreter with the platform and locator injected.
///
/// Injecting both lets the boundary be exercised on a host that is not
/// Windows without changing process state.
///
/// # Errors
///
/// Returns [`NinjaGenError::InterpreterResolutionFailed`] when the graph has a
/// recipe to render, the shell needs a Windows PowerShell binding, and
/// `locate` fails.
fn resolve_default_interpreter_with(
    graph: &BuildGraph,
    shell: RecipeShell,
    is_windows: bool,
    locate: impl FnOnce() -> Result<InterpreterExecutable, WindowsPowerShellLocationError>,
) -> Result<Option<InterpreterExecutable>, NinjaGenError> {
    if !is_windows || shell != RecipeShell::PowerShell {
        return Ok(None);
    }
    if !graph_needs_interpreter(graph) {
        return Ok(None);
    }
    locate()
        .map(Some)
        .map_err(|source| NinjaGenError::InterpreterResolutionFailed {
            source: Box::new(source),
        })
}

/// Return whether rendering `graph` emits at least one interpreter command.
///
/// The predicate mirrors [`write_action_rules`], which skips dependency-only
/// actions, so resolution is requested exactly when a binding is consumed.
fn graph_needs_interpreter(graph: &BuildGraph) -> bool {
    graph
        .actions
        .values()
        .any(|action| !action.recipe.is_dependency_only())
}

/// Write a Ninja build file for one explicit legacy recipe interpreter.
///
/// # Errors
///
/// Returns [`NinjaGenError`] when the graph cannot be represented safely or
/// writing the generated output fails.
pub(crate) fn generate_into_with_shell<W: Write>(
    graph: &BuildGraph,
    out: &mut W,
    shell: RecipeShell,
) -> Result<(), NinjaGenError> {
    // Validate before interpreter resolution so an invalid graph reports
    // `InvalidActionId` even on a host where the shell cannot be bound.
    validate_action_ids(graph)?;
    let interpreter = resolve_default_interpreter(graph, shell)?;
    let binding = interpreter
        .as_ref()
        .map_or(InterpreterBinding::Unbound, InterpreterBinding::Bound);
    generate_into_with_binding(graph, out, shell, binding)
}

/// Write a Ninja build file with one trusted interpreter executable.
///
/// # Errors
///
/// Returns [`NinjaGenError`] when the graph cannot be represented safely or
/// writing the generated output fails.
pub(crate) fn generate_into_with_interpreter<W: Write>(
    graph: &BuildGraph,
    out: &mut W,
    shell: RecipeShell,
    interpreter: &InterpreterExecutable,
) -> Result<(), NinjaGenError> {
    generate_into_with_binding(graph, out, shell, InterpreterBinding::Bound(interpreter))
}

/// Write a Ninja build file with an explicit interpreter binding mode.
///
/// # Errors
///
/// Returns [`NinjaGenError`] when the graph cannot be represented safely,
/// a recipe needs an unresolved interpreter binding, or writing the generated
/// output fails.
pub(crate) fn generate_into_with_binding<W: Write>(
    graph: &BuildGraph,
    out: &mut W,
    shell: RecipeShell,
    binding: InterpreterBinding<'_>,
) -> Result<(), NinjaGenError> {
    let localizer = localization::localizer();
    let interpreter = RecipeInterpreter::new(shell, binding);
    // Both entry points reach the writer through this function, so validating
    // here keeps console scheduling checked on the trusted-interpreter path as
    // well as the legacy shell path.
    validate_action_ids(graph)?;
    validate_hidden_output_bindings(graph)?;
    validate_console_scheduling(graph)?;
    reject_unsupported_path_characters(graph)?;
    reject_reserved_paths(graph)?;
    if graph_requires_dyndep(graph) {
        return Err(NinjaGenError::DyndepFilesRequired {
            message: localization::message(keys::NINJA_GEN_DYNDEP_FILES_REQUIRED),
        });
    }
    write_action_rules(graph, out, interpreter)?;
    force_run::write_force_statement(graph, out)?;
    output_dirs::write_statements(graph, out, interpreter)?;
    for edge in ordered_edges(graph.edges()) {
        let metadata = edge_metadata::for_edge(graph, edge, localizer.as_ref(), interpreter)?;
        let directory_nodes = output_dirs::nodes(graph, edge);
        write!(
            out,
            "{}",
            DisplayEdge {
                edge,
                action_name: metadata.action_name,
                action_restat: metadata.restat,
                action_pool: metadata.pool,
                implicit_deps: &edge.implicit_deps,
                description: metadata.description.as_ref(),
                hidden_output: metadata.hidden_output.as_ref(),
                translated_deps: metadata.translated_deps,
                hidden_command: metadata.hidden_command.as_ref(),
                needs_force: metadata.needs_force,
                directory_nodes: &directory_nodes,
            }
        )?;
    }

    let defaults = ordered_default_targets(graph);
    if !defaults.is_empty() {
        writeln!(out, "default {}", join(&defaults))?;
    }

    Ok(())
}

#[cfg(test)]
mod default_interpreter;
#[cfg(test)]
mod determinism;
#[cfg(test)]
mod property_tests;
#[cfg(test)]
mod test_support;
#[cfg(test)]
mod tests;
// weave: run 'weave explain src/ninja_gen/mod.rs' for per-hunk detail, 'weave check' to verify your resolution
