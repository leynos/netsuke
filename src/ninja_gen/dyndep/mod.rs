//! Staged Ninja dyndep lowering for serial dependency ordering.
//!
//! Netsuke keeps one top-level Ninja invocation. To make a `serial` `deps`
//! list execute in declaration order, this module lowers each serial edge
//! into a chain of phony gates plus content-addressed dyndep sidecars. Each
//! gate names one sidecar through Ninja `dyndep` binding; the sidecar reveals
//! exactly one *relay* phony, and the relay carries the real dependency. The
//! next sidecar is not visible until the preceding gate completes, so Ninja
//! cannot schedule a later dependency before an earlier one succeeds.
//!
//! The relay exists to keep Ninja out of a crash in its own scheduler. Loading
//! a sidecar appends an edge to the revealed node's out-edge list, and Ninja
//! does that while iterating that same node's list when the revealed node is
//! already scheduled — reachable when a user edge is an order-only dependency
//! of a node a later sidecar reveals (`ninja-build/ninja#2662`). Revealing a
//! relay means the appended edge belongs to a node created for the purpose,
//! which no user edge names, so no iteration is ever in progress over it.
//!
//! The sidecars are immutable and content-addressed beneath `.netsuke/dyndep`,
//! and the gates live beneath `.netsuke/serial`. The runner materializes the
//! sidecars (and the main file) before invoking Ninja; string-only generation
//! rejects graphs that require a bundle.
//!
//! ```rust
//! use netsuke::ast::{CommandIsolation, Recipe};
//! use netsuke::ir::{BuildEdge, BuildGraph, DependencyOrder};
//! use netsuke::ninja_gen::generate_bundle;
//! use camino::Utf8PathBuf;
//!
//! let action = netsuke::ir::Action {
//!     recipe: Recipe::Command {
//!         command: "echo done".into(),
//!         isolation: CommandIsolation::Shared,
//!     },
//!     description: None,
//!     depfile: None,
//!     deps_format: None,
//!     pool: None,
//!     restat: false,
//!     names_hidden_output: false,
//! };
//! let mut graph = BuildGraph::default();
//! graph.actions.insert("a".into(), action);
//! graph.insert_edge(BuildEdge {
//!         action_id: "a".into(),
//!         inputs: Vec::new(),
//!         implicit_deps: vec![
//!             Utf8PathBuf::from("check-fmt"),
//!             Utf8PathBuf::from("test"),
//!         ],
//!         dependency_order: DependencyOrder::Serial,
//!         explicit_outputs: vec![Utf8PathBuf::from("all")],
//!         implicit_outputs: Vec::new(),
//!         order_only_deps: Vec::new(),
//!         progress_label: None,
//!         phony: false,
//!         always: false,
//!         output_visibility: netsuke::ir::EdgeOutputVisibility::default(),
//! }).expect("test graph output aliases must be unique");
//! let bundle = generate_bundle(&graph).expect("generate bundle");
//! assert!(bundle.build_file().contains("ninja_required_version = 1.10"));
//! assert_eq!(bundle.dyndep_files().len(), 2);
//! ```

mod bundle;

mod render;

mod staging;
pub use bundle::{GeneratedDyndep, GeneratedNinja};
use render::render_edges;
pub(crate) use staging::{content_digest, serial_gate_paths};

use crate::ir::BuildGraph;
use crate::localization::{self, keys};
use crate::ninja_gen::reserved_paths::is_reserved_path;
use crate::ninja_gen::{
    InterpreterBinding, NinjaGenError, RecipeInterpreter, RecipeShell, force_run,
    graph_requires_dyndep, join, ordered_default_targets, output_dirs,
    reject_unsupported_path_characters, resolve_default_interpreter, write_action_rules,
};
use crate::recipe_shell::InterpreterExecutable;
use std::fmt::Write as _;

/// Generate a complete Ninja bundle for `graph`, materializing staged dyndep
/// sidecars for every multi-dependency serial edge.
///
/// Ordinary parallel graphs produce a bundle with an empty sidecar list and a
/// main file identical to [`crate::ninja_gen::generate`].
///
/// # Errors
///
/// Returns [`NinjaGenError::InvalidActionId`] when an action key or edge
/// reference is not a usable Ninja rule name, including a reserved `phony`
/// action key,
/// [`NinjaGenError::ReservedOutputPath`] when a user output or dependency
/// collides with the reserved `.netsuke/serial`, `.netsuke/dyndep` or
/// `.netsuke/phony` namespace, and [`NinjaGenError::MissingAction`] when an
/// edge references an unknown action. Returns
/// [`NinjaGenError::ConsoleDependencyOnly`] when a console edge uses a
/// dependency-only action, and [`NinjaGenError::ConsolePoolConflict`] when its
/// action requests a conflicting custom pool.
pub fn generate_bundle(graph: &BuildGraph) -> Result<GeneratedNinja, NinjaGenError> {
    generate_bundle_for_shell(graph, RecipeShell::host_default())
}

/// Generate a complete Ninja bundle for one explicit legacy recipe interpreter.
///
/// # Errors
///
/// Returns [`NinjaGenError`] when the graph cannot be represented safely or
/// the generated bundle cannot be written.
pub(crate) fn generate_bundle_for_shell(
    graph: &BuildGraph,
    shell: RecipeShell,
) -> Result<GeneratedNinja, NinjaGenError> {
    // Validate before interpreter resolution so an invalid graph reports
    // `InvalidActionId` even on a host where the shell cannot be bound.
    super::validation::validate_action_ids(graph)?;
    let interpreter = resolve_default_interpreter(graph, shell)?;
    let binding = interpreter
        .as_ref()
        .map_or(InterpreterBinding::Unbound, InterpreterBinding::Bound);
    generate_bundle_inner(graph, shell, binding)
}

/// Generate a complete Ninja bundle bound to one trusted interpreter.
///
/// The binding is used verbatim for `PowerShell` and `Bash` recipes. A
/// [`RecipeShell::Posix`] recipe ignores it because Ninja launches the host
/// shell itself.
///
/// # Examples
///
/// ```rust,no_run
/// use camino::Utf8PathBuf;
/// use netsuke::ast::{CommandIsolation, Recipe};
/// use netsuke::ir::{Action, BuildEdge, BuildGraph};
/// use netsuke::ninja_gen::{
///     InterpreterExecutable, RecipeShell, generate_bundle_with_interpreter,
/// };
///
/// let mut graph = BuildGraph::default();
/// graph.actions.insert("a".into(), Action {
///     recipe: Recipe::Command {
///         command: "true".into(),
///         isolation: CommandIsolation::Shared,
///     },
///     description: None,
///     depfile: None,
///     deps_format: None,
///     pool: None,
///     restat: false,
///     names_hidden_output: false,
/// });
/// graph.insert_edge(BuildEdge {
///     action_id: "a".into(),
///     inputs: Vec::new(),
///     implicit_deps: Vec::new(),
///     dependency_order: netsuke::ir::DependencyOrder::Parallel,
///     explicit_outputs: vec![Utf8PathBuf::from("out")],
///     implicit_outputs: Vec::new(),
///     order_only_deps: Vec::new(),
///     progress_label: None,
///     phony: false,
///     always: false,
///     output_visibility: netsuke::ir::EdgeOutputVisibility::default(),
/// }).expect("test graph output aliases must be unique");
/// let executable_path = if cfg!(windows) {
///     "C:/Windows/System32/WindowsPowerShell/v1.0/powershell.exe"
/// } else {
///     "/bin/sh"
/// };
/// let executable = InterpreterExecutable::from_absolute_path(executable_path.into())
///     .expect("fixture path should be absolute");
/// let bundle = generate_bundle_with_interpreter(&graph, RecipeShell::Posix, &executable)
///     .expect("POSIX rendering should ignore the binding");
/// assert!(bundle.build_file().contains("command = true"));
/// ```
///
/// # Errors
///
/// Returns [`NinjaGenError`] when the graph cannot be represented safely or
/// the generated bundle cannot be written.
pub fn generate_bundle_with_interpreter(
    graph: &BuildGraph,
    shell: RecipeShell,
    interpreter: &InterpreterExecutable,
) -> Result<GeneratedNinja, NinjaGenError> {
    generate_bundle_inner(graph, shell, InterpreterBinding::Bound(interpreter))
}

/// Generate one bundle with an already-resolved interpreter binding.
///
/// # Errors
///
/// Returns [`NinjaGenError`] when the graph cannot be represented safely, a
/// recipe needs an unresolved interpreter binding, or the generated bundle
/// cannot be written.
pub(crate) fn generate_bundle_for_shell_with_interpreter(
    graph: &BuildGraph,
    shell: RecipeShell,
    interpreter: Option<&InterpreterExecutable>,
) -> Result<GeneratedNinja, NinjaGenError> {
    let binding = interpreter.map_or(InterpreterBinding::Unbound, InterpreterBinding::Bound);
    generate_bundle_inner(graph, shell, binding)
}

/// Construct the [`GeneratedNinja`] bundle for `graph`.
///
/// # Errors
///
/// Returns [`NinjaGenError::InvalidActionId`] when an action key or edge
/// reference is not a usable Ninja rule name, including a reserved `phony`
/// action key,
/// [`NinjaGenError::UnsupportedPathCharacter`] when a graph path contains a
/// character Ninja cannot represent, and
/// [`NinjaGenError::ReservedOutputPath`] when a graph path collides with a
/// reserved generated-state namespace. Returns
/// [`NinjaGenError::EmptyCommandRecipe`],
/// [`NinjaGenError::MultipleBackgroundJobs`],
/// [`NinjaGenError::UnsupportedCommandListExec`],
/// [`NinjaGenError::UnanalyzableCommandListEval`], or
/// [`NinjaGenError::NinjaControlCharacter`] when an action recipe cannot be
/// rendered safely. Returns [`NinjaGenError::ConsoleDependencyOnly`] when a
/// console edge uses a dependency-only action or
/// [`NinjaGenError::ConsolePoolConflict`] when its action requests a
/// conflicting custom pool. Returns [`NinjaGenError::MissingAction`] when an
/// edge references an action absent from the graph, or
/// [`NinjaGenError::Format`] when rendering the bundle fails.
fn generate_bundle_inner(
    graph: &BuildGraph,
    shell: RecipeShell,
    binding: InterpreterBinding<'_>,
) -> Result<GeneratedNinja, NinjaGenError> {
    super::validation::validate_action_ids(graph)?;
    reject_unsupported_path_characters(graph)?;
    reject_reserved_paths(graph)?;
    super::validation::validate_hidden_output_bindings(graph)?;
    super::validation::validate_console_scheduling(graph)?;

    let mut out = String::new();
    if graph_requires_dyndep(graph) {
        writeln!(out, "ninja_required_version = 1.10\n")?;
    }

    let interpreter = RecipeInterpreter::new(shell, binding);
    write_action_rules(graph, &mut out, interpreter)?;
    force_run::write_force_statement(graph, &mut out)?;
    output_dirs::write_statements(graph, &mut out, interpreter)?;

    let localizer = localization::localizer();
    let dyndep_files = render_edges(graph, &mut out, localizer.as_ref(), interpreter)?;

    let defaults = ordered_default_targets(graph);
    if !defaults.is_empty() {
        writeln!(out, "default {}", join(&defaults))?;
    }

    Ok(GeneratedNinja {
        build_file: out,
        dyndep_files,
        console_edge_count: graph
            .edges()
            .filter(|edge| edge.output_visibility == crate::ir::EdgeOutputVisibility::Immediate)
            .count(),
    })
}

/// Reject user outputs, dependencies, or defaults that collide with a reserved
/// generated-state namespace.
///
/// Default targets are checked as well as edge paths: a `default` statement
/// naming `.netsuke/phony/force` would make a generated-state node a build
/// root, and naming `.netsuke/phony/edge-...` would expose a hidden statement.
pub(crate) fn reject_reserved_paths(graph: &BuildGraph) -> Result<(), NinjaGenError> {
    let edge_paths = graph.edges().flat_map(|edge| {
        edge.explicit_outputs
            .iter()
            .chain(&edge.implicit_outputs)
            .chain(&edge.inputs)
            .chain(&edge.implicit_deps)
            .chain(&edge.order_only_deps)
    });
    for path in edge_paths.chain(&graph.default_targets) {
        if is_reserved_path(path) {
            return Err(NinjaGenError::ReservedOutputPath {
                path: path.clone(),
                message: localization::message(keys::NINJA_GEN_RESERVED_OUTPUT_PATH)
                    .with_arg("path", path.as_str()),
            });
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
// weave: run 'weave explain src/ninja_gen/dyndep/mod.rs' for per-hunk detail, 'weave check' to verify your resolution
// weave: run 'weave explain src/ninja_gen/dyndep/mod.rs' for per-hunk detail, 'weave check' to verify your resolution
// weave: run 'weave explain src/ninja_gen/dyndep/mod.rs' for per-hunk detail, 'weave check' to verify your resolution
