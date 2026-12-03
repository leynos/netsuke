//! Query-style Ninja-generation steps and the build manifest loader.
//!
//! Generation decomposes into three query-style steps — load the manifest,
//! build the graph, generate the Ninja text — none of which require a status
//! reporter. Progress reporting stays in the thin orchestration wrappers in
//! [`super`] (`generate_ninja`,
//! `load_manifest_with_stage_reporting`), so generation can be reused as a
//! pure operation (for example for dry runs or background generation).
//!
//! [`load_manifest`] is the read-only query step: it rejects template helpers
//! that can access the environment, filesystem, network, clock, or shell.
//! [`load_manifest_for_build_with_limits`] is deliberately separate because
//! command execution needs the full, effectful manifest stdlib.

use anyhow::{Context, Result};
use camino::Utf8Path;

use crate::ast::NetsukeManifest;
use crate::cli::Cli;
use crate::ir::{BuildGraph, IrGenError};
use crate::localization::{self, keys};
use crate::recipe_shell::InterpreterExecutable;
use crate::{manifest, ninja_gen};
use crate::{
    manifest::{EnvAccessPolicy, ManifestEnvironment},
    stdlib::NetworkPolicy,
};

/// Optional observer for manifest-loading stages.
///
/// Callers that want progress reporting pass a callback translating
/// [`manifest::ManifestLoadStage`] values into their own reporting; passing
/// `None` keeps the pipeline free of side effects.
pub(super) type StageObserver<'a> = Option<&'a mut dyn FnMut(manifest::ManifestLoadStage)>;

/// Trusted configuration bounding one build manifest load.
///
/// Bundles the network grant, environment grant, and resource ceilings that
/// trusted configuration resolved before loading. Grouping them keeps the
/// loader seams explicit while holding the parameter list to the workspace
/// ceiling, as `manifest::ManifestParse` does for the parse path.
pub(crate) struct ManifestLoadInputs {
    /// Network grant ceiling applied to fetch helpers.
    pub(super) network_policy: NetworkPolicy,
    /// Environment grant ceiling evaluated before each `env()` read.
    pub(super) env_access_policy: EnvAccessPolicy,
    /// Resource ceilings applied to manifest evaluation.
    pub(super) budget_limits: manifest::ManifestBudgetLimits,
    /// Interpreter whose quoting rules the manifest's `shell_quote` and
    /// `shell_join` filters follow.
    pub(super) recipe_shell: crate::recipe_shell::RecipeShell,
}

impl ManifestLoadInputs {
    /// Resolve the trusted configuration bounding one build manifest load.
    ///
    /// `recipe_shell` is passed in rather than derived here because the runner
    /// resolves it once, before dispatch, and the same value then governs
    /// lowering, rendering, and template expansion. Deriving it a second time
    /// would let a `NETSUKE_WINDOWS_SHELL` change between the two readings
    /// produce text quoted for one shell and executed by another.
    ///
    /// # Errors
    ///
    /// Returns an error when the merged network policy or the merged resource
    /// ceilings are invalid.
    pub(super) fn from_cli(
        cli: &Cli,
        recipe_shell: crate::recipe_shell::RecipeShell,
    ) -> Result<Self> {
        Ok(Self {
            network_policy: cli
                .network_policy()
                .context(localization::message(keys::RUNNER_CONTEXT_NETWORK_POLICY))?,
            env_access_policy: cli.env_access_policy(),
            budget_limits: cli.manifest_budget_limits()?,
            recipe_shell,
        })
    }
}

/// Load and render the Netsuke manifest at `path` without effectful helpers.
///
/// # Examples
///
/// ```rust,ignore
/// let manifest = load_manifest(Utf8Path::new("Netsukefile"), None)?;
/// // `manifest` is rendered and ready for `build_graph`.
/// ```
///
/// # Errors
///
/// Returns an error when the manifest cannot be read, parsed, or rendered.
#[cfg(test)]
pub(super) fn load_manifest(
    path: &Utf8Path,
    on_stage: StageObserver<'_>,
) -> Result<NetsukeManifest> {
    load_manifest_with_limits(path, manifest::ManifestBudgetLimits::default(), on_stage)
}

/// Load a manifest query with explicit resource ceilings.
// @codescene(disable:"Code Duplication") Twin of `load_manifest_with_source`:
// same context wrapper, different return contract and feature gate, and
// merging them needs a mode enum or generic loader (reviewed 2026-10-16).
pub(super) fn load_manifest_with_limits(
    path: &Utf8Path,
    budget_limits: manifest::ManifestBudgetLimits,
    on_stage: StageObserver<'_>,
) -> Result<NetsukeManifest> {
    with_manifest_load_context(
        path,
        manifest::from_path_for_manifest_query_with_limits(
            path.as_std_path(),
            budget_limits,
            on_stage,
        ),
    )
}

/// Load a manifest for a query, keeping the source text it was parsed from.
///
/// `netsuke check` needs those exact bytes so the linter's span index cannot
/// disagree with the parser about what the manifest says. It takes the same
/// resource ceilings as every other load, so a manifest too large to build is
/// also too large to lint.
///
/// # Errors
///
/// Returns an error when the manifest cannot be read, parsed, or rendered, or
/// when it exceeds `budget_limits`.
// @codescene(disable:"Code Duplication") Twin of `load_manifest_with_limits`;
// see the rationale there (reviewed 2026-10-16).
#[cfg(feature = "lint")]
pub(super) fn load_manifest_with_source(
    path: &Utf8Path,
    budget_limits: manifest::ManifestBudgetLimits,
    on_stage: StageObserver<'_>,
) -> Result<manifest::LoadedManifest> {
    with_manifest_load_context(
        path,
        manifest::from_path_for_manifest_query_with_source(
            path.as_std_path(),
            budget_limits,
            on_stage,
        ),
    )
}

/// Load and render a manifest with the full, effectful build stdlib.
///
/// This loader is only for command execution. Templates may use configured
/// network, cache, environment, filesystem, clock, and shell helpers.
///
/// # Examples
///
/// ```rust,ignore
/// let inputs = ManifestLoadInputs {
///     network_policy: NetworkPolicy::default(),
///     env_access_policy: EnvAccessPolicy::default(),
///     budget_limits: manifest::ManifestBudgetLimits::default(),
///     recipe_shell: crate::recipe_shell::RecipeShell::host_default(),
/// };
/// let manifest = load_manifest_for_build_with_limits(
///     Utf8Path::new("Netsukefile"),
///     &inputs,
///     None,
/// )?;
/// // `manifest` may use build-time template helpers before `build_graph`.
/// ```
///
/// The access policy is evaluated before the process environment is read, so a
/// blocked `env()` call cannot disclose a host value.
///
/// # Errors
///
/// Returns an error when the manifest cannot be read, parsed, or rendered.
pub(super) fn load_manifest_for_build_with_limits(
    path: &Utf8Path,
    inputs: &ManifestLoadInputs,
    on_stage: StageObserver<'_>,
) -> Result<NetsukeManifest> {
    let env_reader = manifest::process_env_reader();
    let environment = ManifestEnvironment::new(&env_reader, inputs.env_access_policy.clone());
    with_manifest_load_context(
        path,
        manifest::from_path_with_policy_and_environment_and_limits(
            path.as_std_path(),
            inputs.network_policy.clone(),
            &environment,
            inputs.budget_limits,
            inputs.recipe_shell,
            on_stage,
        ),
    )
}

/// Attach the localized "could not load the manifest" context to `result`.
///
/// Every manifest loader in this module reports a load failure the same way,
/// naming the manifest path, so the context lives here once. It wraps the
/// loader's own error rather than replacing it, keeping the full cause chain.
fn with_manifest_load_context<T>(path: &Utf8Path, result: Result<T>) -> Result<T> {
    result.with_context(|| {
        localization::message(keys::RUNNER_CONTEXT_LOAD_MANIFEST).with_arg("path", path.as_str())
    })
}

/// Translate a manifest into the build graph intermediate representation.
///
/// # Examples
///
/// ```rust,ignore
/// let graph = build_graph(&manifest)?;
/// // `graph` contains the validated targets and actions for `ninja_text`.
/// ```
///
/// # Errors
///
/// Returns an error when graph construction or validation fails (for example
/// on circular dependencies or duplicate outputs), or when delayed binding
/// expansion exceeds `budget_limits`.
pub(super) fn build_graph(
    manifest: &NetsukeManifest,
    budget_limits: &manifest::ManifestBudgetLimits,
) -> Result<BuildGraph> {
    BuildGraph::from_manifest_for_shell_with_limits(
        manifest,
        crate::recipe_shell::RecipeShell::host_default(),
        budget_limits,
    )
    .context(localization::message(keys::RUNNER_CONTEXT_BUILD_GRAPH))
}

/// Translate a manifest into a graph for one legacy recipe interpreter.
///
/// # Errors
///
/// Returns an error when graph construction or validation fails (for example
/// on circular dependencies or duplicate outputs), or when delayed binding
/// expansion exceeds `budget_limits`.
pub(super) fn build_graph_for_shell(
    manifest: &NetsukeManifest,
    shell: crate::recipe_shell::RecipeShell,
    budget_limits: &manifest::ManifestBudgetLimits,
) -> std::result::Result<BuildGraph, IrGenError> {
    BuildGraph::from_manifest_for_shell_with_limits(manifest, shell, budget_limits)
}

/// Generate the Ninja bundle for a build graph.
///
/// # Examples
///
/// ```rust,ignore
/// let generated = ninja_text_for_shell(&graph, RecipeShell::host_default())?;
/// let (text, sidecars) = generated.into_parts();
/// assert!(text.contains("build hello:"));
/// assert!(sidecars.is_empty());
/// ```
///
/// Generate Ninja text using the selected legacy-recipe interpreter.
///
/// # Errors
///
/// Returns an error when Ninja synthesis fails.
#[cfg(test)]
pub(super) fn ninja_text_for_shell(
    graph: &BuildGraph,
    shell: crate::recipe_shell::RecipeShell,
) -> Result<ninja_gen::GeneratedNinja, ninja_gen::NinjaGenError> {
    ninja_gen::dyndep::generate_bundle_for_shell(graph, shell)
}

/// Generate a Ninja bundle with one runner-resolved interpreter binding.
///
/// Executing operations always pass the binding they resolved. A missing
/// binding cannot render a PowerShell or Bash recipe; it is reserved for
/// inspection-only rendering, which never reaches this function.
///
/// # Errors
///
/// Returns an error when Ninja synthesis fails or a recipe needs a binding
/// that was not resolved.
pub(super) fn ninja_text_for_shell_with_interpreter(
    graph: &BuildGraph,
    shell: crate::recipe_shell::RecipeShell,
    interpreter_binding: Option<&InterpreterExecutable>,
) -> Result<ninja_gen::GeneratedNinja, ninja_gen::NinjaGenError> {
    ninja_gen::dyndep::generate_bundle_for_shell_with_interpreter(graph, shell, interpreter_binding)
}
