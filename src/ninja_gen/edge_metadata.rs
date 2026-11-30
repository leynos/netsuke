//! Compose the shared rule name, restat flag and progress description for an edge.
//!
//! This module is the single owner of edge metadata used by ordinary generation
//! and dyndep rendering. Keep its callers limited to those two writers and the
//! prepared-directory generator so all three emit the same action lookup,
//! classification, progress-label and Ninja-escaping decisions.

use super::escape::{NinjaValue, escape_metadata_value};
use super::force_run::{self, edge_needs_force};
use super::hidden_output::{self, HiddenOutputCommand};
use super::recipe_shell::InterpreterBinding;
use super::{NinjaGenError, RecipeShell, progress_label};
use crate::ir::{BuildEdge, BuildGraph};
use crate::localization::{self, keys};
use camino::Utf8PathBuf;
use ortho_config::Localizer;

/// How one edge's rule is rendered.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum EdgeClass {
    /// A dependency-only action, rendered with Ninja's built-in `phony` rule.
    DependencyOnly,
    /// An executable action writing its declared outputs directly.
    Executable,
    /// An executable action whose public names are a native `phony` alias
    /// over a hidden executable output.
    ExecutablePhony,
}

/// Carry resolved metadata from either edge writer to `DisplayEdge`.
pub(super) struct EdgeMetadata<'a> {
    /// Ninja rule name, or `phony` for a dependency-only action.
    pub(super) action_name: &'a str,
    /// Whether Ninja should remove the output before running the recipe.
    pub(super) restat: bool,
    /// Pool selected by the shared action, if any.
    pub(super) pool: Option<&'a str>,
    /// Optional, validated edge-level description with Ninja dollars escaped.
    pub(super) description: Option<NinjaValue>,
    /// Hidden executable output replacing the public names on a phony edge.
    pub(super) hidden_output: Option<Utf8PathBuf>,
    /// Statement-level `deps` binding that translates a recipe-written depfile.
    ///
    /// A recipe can only write a depfile naming the declared output, and the
    /// hidden statement names a path the recipe cannot know, so Makefile-style
    /// loading would refuse the depfile. Setting `deps = gcc` records the
    /// depfile's inputs in Ninja's dependency log against the hidden output
    /// instead, preserving dependency scheduling.
    pub(super) translated_deps: Option<&'static str>,
    /// Edge-level recipe override naming that output, when the action opts in.
    pub(super) hidden_command: Option<HiddenOutputCommand>,
    /// Whether the rendered statement depends on the shared force node.
    pub(super) needs_force: bool,
}

/// Resolve and escape the metadata shared by ordinary and dyndep edge writers.
///
/// Resolve the action once, preserve the existing missing-action error, and
/// compose the progress label with the localizer chosen for this generation.
/// An executable `phony` edge whose action opts in also renders the edge-level
/// command override that names its hidden output, because the shell and
/// interpreter binding are fixed for the whole generation and the hidden path
/// is edge-local.
///
/// # Examples
///
/// For an inline edge named `check-fmt` with `restat` disabled, the result
/// carries `action_name = "check-fmt"`, `restat = false` and the description
/// `Some("Building \u{2068}check-fmt\u{2069}")` under the English localizer.
///
/// # Errors
///
/// Return [`NinjaGenError::MissingAction`] if the edge refers to an absent
/// action, the existing unsafe-metadata error if its description contains a
/// disallowed Ninja control character, or the renderer's error when an opted-in
/// recipe cannot be transported within its bounds.
pub(super) fn for_edge<'a>(
    graph: &'a BuildGraph,
    edge: &'a BuildEdge,
    localizer: &dyn Localizer,
    shell: RecipeShell,
    binding: InterpreterBinding<'_>,
) -> Result<EdgeMetadata<'a>, NinjaGenError> {
    let action =
        graph
            .actions
            .get(&edge.action_id)
            .ok_or_else(|| NinjaGenError::MissingAction {
                id: edge.action_id.clone(),
                message: localization::message(keys::NINJA_GEN_MISSING_ACTION)
                    .with_arg("id", &edge.action_id),
            })?;
    let is_dependency_only = action.recipe.is_dependency_only();
    let class = classify(edge, is_dependency_only);
    let action_name = match class {
        EdgeClass::DependencyOnly => "phony",
        EdgeClass::Executable | EdgeClass::ExecutablePhony => &edge.action_id,
    };
    let localized_description = progress_label::for_edge(edge, action, localizer);
    let description = escape_metadata_value(localized_description.as_deref())?;
    let hidden_output = match class {
        EdgeClass::ExecutablePhony => Some(force_run::hidden_output(edge)),
        EdgeClass::DependencyOnly | EdgeClass::Executable => None,
    };
    // Only the hidden statement loses the output the recipe can name, so only
    // it needs the depfile translated into Ninja's dependency log. A non-empty
    // `deps` binding already records the depfile and is left untouched; an
    // empty path or an empty format binding is no binding at all.
    let declared_depfile = action.depfile.as_deref().filter(|path| !path.is_empty());
    let explicit_deps = action
        .deps_format
        .as_deref()
        .is_some_and(|format| !format.is_empty());
    let translated_deps =
        (class == EdgeClass::ExecutablePhony && declared_depfile.is_some() && !explicit_deps)
            .then_some("gcc");
    if translated_deps.is_some() {
        refuse_declared_depfile(edge, declared_depfile)?;
    }
    let hidden_command = match (hidden_output.as_deref(), action.names_hidden_output) {
        (Some(hidden), true) => Some(hidden_output::override_command(
            &edge.action_id,
            action,
            hidden,
            shell,
            binding,
        )?),
        (Some(_), false) | (None, _) => None,
    };

    Ok(EdgeMetadata {
        action_name,
        restat: action.restat,
        pool: action.pool.as_deref(),
        description,
        hidden_output,
        translated_deps,
        hidden_command,
        needs_force: edge_needs_force(edge, is_dependency_only),
    })
}

/// Refuse a translated depfile the same edge declares as an output.
///
/// Ninja removes the depfile after `deps = gcc` records it, so an edge that
/// also declares that path as an output would hand its dependants a file the
/// build deletes. The manifest loader never sets a depfile, so this guards
/// programmatic IR construction.
///
/// # Errors
///
/// Returns [`NinjaGenError::DepfileDeclaredAsOutput`] when the action's depfile
/// is one of the edge's explicit or implicit outputs.
fn refuse_declared_depfile(edge: &BuildEdge, depfile: Option<&str>) -> Result<(), NinjaGenError> {
    let Some(path) = depfile else {
        return Ok(());
    };
    let is_declared = edge
        .explicit_outputs
        .iter()
        .chain(&edge.implicit_outputs)
        .any(|output| output.as_str() == path);
    if is_declared {
        return Err(NinjaGenError::DepfileDeclaredAsOutput {
            action_id: edge.action_id.clone(),
            depfile: path.to_owned(),
        });
    }
    Ok(())
}

/// Return whether one edge is lowered to a hidden executable statement.
///
/// Ninja creates an edge's output directories immediately before it runs that
/// edge's recipe, but an executable `phony` edge's statement names only its
/// hidden output, and its declared names are a native `phony` alias whose
/// outputs Ninja never prepares. The prepared-directory generator therefore
/// asks this predicate which edges write under declared names. The
/// classification stays here rather than in the caller, because this module
/// owns the decision about which edges are lowered. An edge whose action is
/// missing yields `false`: generation reports that fault before any lowering
/// exists to describe.
pub(super) fn is_executable_phony(graph: &BuildGraph, edge: &BuildEdge) -> bool {
    graph.actions.get(&edge.action_id).is_some_and(|action| {
        classify(edge, action.recipe.is_dependency_only()) == EdgeClass::ExecutablePhony
    })
}

/// Classify one edge from its recipe shape and its `phony` flag.
///
/// A dependency-only action already renders as Ninja's `phony` rule, so its
/// edge flag cannot add another lowering. The determinism strategy reads the
/// same classification so its coverage flags describe the statements that are
/// actually emitted rather than the raw flags.
pub(super) const fn classify(edge: &BuildEdge, is_dependency_only: bool) -> EdgeClass {
    if is_dependency_only {
        EdgeClass::DependencyOnly
    } else if edge.phony {
        EdgeClass::ExecutablePhony
    } else {
        EdgeClass::Executable
    }
}
