//! Discover configuration layers while preserving each root's authority.
//!
//! Runs the `OrthoConfig` scan and applies the project-scope second pass, so a
//! project `.netsuke.toml` outranks user-scope files. Automatic discovery reads
//! the user scope first, because the dependency's own candidate order consults
//! system locations before the home fallbacks. Project-chain occurrences retain
//! project authority through quarantine; the same file reached from an operator
//! root keeps operator authority. The project file's comparison key and its
//! fallback policy live in [`project_key`] because that policy is a discovery
//! decision.

#[cfg(test)]
use ortho_config::MapEnv;
use ortho_config::{
    ConfigDiscovery, FileLayerChain, MergeLayer, OrthoError, OrthoResult, SharedEnvSource,
    load_config_file_as_chain,
};
use std::borrow::Cow;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use super::diagnostics::{BoundedConfigPath, ProjectLayerDeduplication};
use super::paths::{PathNormalizer, project_scope_file};
use super::project_policy::scope_project_chain;
pub(super) use super::project_policy::{
    ScopedFileLayer, retain_layers_and_resolve_json, scope_selected_primary_layer,
};

mod project_key;
use project_key::{ProjectIdentity, ProjectKey};

mod trace;
pub(in crate::cli::discovery) use trace::{AutomaticTrace, ProjectScopeTrace};

pub(super) mod user_candidate;
use user_candidate::{AutomaticLayers, automatic_base_layers};

/// Authority evidence for one discovered root.
///
/// Groups the two facts every occurrence is classified against, so the merge
/// helpers stay readable and their parameter lists stay within the lint limit.
#[derive(Clone, Copy)]
struct RootTrust<'a> {
    /// Whether the root that produced the chain is an operator root.
    is_trusted_root: bool,
    /// Classified identity of the project configuration file, when one exists.
    project_key: Option<&'a ProjectKey>,
}

/// Project-scope inputs for the second discovery pass.
struct ProjectScope<'a> {
    /// Project configuration path used for the second pass.
    file: Option<&'a Path>,
    /// Bounded path metadata replayed for the project-scope trace.
    trace_path: BoundedConfigPath,
    /// Authority evidence for the discovered root.
    trust: RootTrust<'a>,
}

/// Build the restricted automatic discovery scanner.
///
/// Anchors the project root to `directory` when supplied; otherwise the default
/// project roots apply. The builder is deliberately restricted to location
/// candidates: it registers no selector environment variable and injects no
/// explicit path, so every candidate is an operator-location or project-root
/// candidate and the walk cannot be steered from the environment or CLI.
pub(super) fn config_discovery(
    directory: Option<&PathBuf>,
    env_source: SharedEnvSource,
) -> ConfigDiscovery {
    let mut builder = ConfigDiscovery::builder("netsuke").env_source(env_source);
    if let Some(dir) = directory {
        builder = builder.clear_project_roots().add_project_root(dir);
    }
    builder.build()
}

/// Return the first automatically discovered chain and whether its root is trusted.
///
/// Mirrors `OrthoConfig`'s first-success traversal: candidates are tried in
/// order, a missing candidate continues to the next one, and the first chain
/// found wins. Load errors are retained only for the no-chain case, matching
/// the optional-error handling the previous single call produced.
///
/// One candidate is skipped: a user-scope location that the user pass already
/// refused because it is the project configuration file. The dependency lists
/// the `XDG_CONFIG_HOME` base candidates before every system candidate, so when
/// that base is the project directory the project file would otherwise win this
/// walk and the system layers would never load. Skipping it is safe because the
/// project pass appends the same chain with project quarantine, which is the
/// composition the refusal rule already promises.
///
/// `identity` pairs the project key with the resolution seam that classified it,
/// so a candidate and the key it is compared with are resolved through the same
/// view.
///
/// Nothing is logged here: discovery runs before the tracing filter is raised,
/// so the discarded errors travel back as bounded categories and are replayed
/// by [`AutomaticTrace::emit`].
pub(super) fn first_automatic_chain(
    discovery: &ConfigDiscovery,
    user_candidates: &[PathBuf],
    identity: ProjectIdentity<'_>,
) -> OrthoResult<AutomaticChain> {
    let mut optional_errors: Vec<Arc<OrthoError>> = Vec::new();
    for candidate in discovery.candidates() {
        if is_refused_user_candidate(identity, user_candidates, &candidate) {
            continue;
        }
        match load_config_file_as_chain(&candidate) {
            Ok(Some(chain)) => {
                let is_trusted_root = identity.candidate_is_trusted(&candidate);
                let discarded_categories = optional_errors
                    .iter()
                    .map(|error| super::telemetry::error_category(error.as_ref()))
                    .collect();
                return Ok(AutomaticChain {
                    layers: chain_layers(chain),
                    is_trusted_root,
                    discarded_categories,
                });
            }
            Ok(None) => {}
            Err(error) => optional_errors.push(error),
        }
    }
    optional_errors.into_iter().next().map_or_else(
        || {
            Ok(AutomaticChain {
                layers: Vec::new(),
                is_trusted_root: true,
                discarded_categories: Vec::new(),
            })
        },
        Err,
    )
}

/// Outcome of the restricted automatic walk.
pub(super) struct AutomaticChain {
    /// Layers from the first chain that loaded.
    pub(super) layers: Vec<MergeLayer<'static>>,
    /// Whether the root that supplied the chain may donate operator authority.
    pub(super) is_trusted_root: bool,
    /// Closed categories of the load errors a later chain superseded.
    ///
    /// The walk records the bounded category rather than the error so the
    /// deferred trace can replay one event per discarded error without keeping
    /// paths or error text alive.
    pub(super) discarded_categories: Vec<&'static str>,
}

/// Report whether the scan must skip a candidate the user pass already refused.
///
/// Two conditions must both hold. The candidate must be a definite identity
/// match for the project configuration file, and it must be one of the
/// user-scope locations the user pass itself derived. A candidate reached only
/// through a project root still wins the walk: it cannot outrank a system
/// candidate, because the dependency lists project roots last, and returning it
/// preserves the project-only composition path.
///
/// Neither an ambiguous key nor an unresolvable candidate is a match. The key's
/// ambiguity withholds every candidate's authority without identifying any of
/// them, so treating it as a match would skip the system candidates too. A
/// candidate whose identity cannot be established is likewise only *possibly*
/// the project file: skipping it could drop an ordinary user chain, so it stays
/// in the walk and is loaded untrusted instead.
fn is_refused_user_candidate(
    identity: ProjectIdentity<'_>,
    user_candidates: &[PathBuf],
    candidate: &Path,
) -> bool {
    identity.candidate_is_project_file(candidate)
        && user_candidates
            .iter()
            .any(|user_candidate| user_candidate.as_path() == candidate)
}

/// Flatten a file layer chain into owned merge layers.
pub(super) fn chain_layers(chain: FileLayerChain) -> Vec<MergeLayer<'static>> {
    chain
        .values
        .into_iter()
        .map(|(value, path)| MergeLayer::file(Cow::Owned(value), Some(path)))
        .collect()
}

/// Build the discovery chain and its bounded project-scope trace metadata.
#[cfg(test)]
pub(super) fn collect_file_layers_with_normalizer(
    directory: Option<&Path>,
    normalizer: &impl PathNormalizer,
) -> OrthoResult<Vec<MergeLayer<'static>>> {
    let isolated_config_dirs = directory.map_or_else(
        || PathBuf::from(".netsuke-test-absent-xdg-config-dirs"),
        |path| path.join(".netsuke-test-absent-xdg-config-dirs"),
    );
    let mut test_env = MapEnv::new();
    // Leave selector and home variables unset so this test cannot inherit the
    // host configuration; XDG_CONFIG_DIRS points at an isolated absent path.
    test_env.insert("XDG_CONFIG_DIRS", isolated_config_dirs.into_os_string());
    collect_file_layers_with_normalizer_and_trace(directory, normalizer, Arc::new(test_env))
        .1
        .map(|layers| layers.into_iter().map(|scoped| scoped.layer).collect())
}

/// Build the discovery chain and automatic trace using `normalizer`.
pub(super) fn collect_file_layers_with_normalizer_and_trace(
    directory: Option<&Path>,
    normalizer: &impl PathNormalizer,
    env_source: SharedEnvSource,
) -> (AutomaticTrace, OrthoResult<Vec<ScopedFileLayer>>) {
    let project_file = project_scope_file(directory);
    let project_key = project_file
        .as_deref()
        .map(|path| ProjectKey::classify(normalizer, path));
    let identity = ProjectIdentity::new(normalizer, project_key.as_ref());
    let AutomaticLayers {
        layers: file_layers,
        is_trusted_root,
        user_scope,
        discarded_categories,
    } = match automatic_base_layers(directory, env_source, identity) {
        Ok(found) => found,
        // The pass failed before it reached a decision, so there is no
        // user-scope outcome to replay; discovery telemetry records the
        // failure itself.
        Err(error) => return (AutomaticTrace::default(), Err(error)),
    };

    let project_index = project_key.as_ref().and_then(|key| {
        file_layers
            .iter()
            .position(|layer| layer.path().is_some_and(|path| key.matches(path)))
    });
    let project_trace_path = BoundedConfigPath::from_path(project_file.as_deref());
    if let Some(index) = project_index.filter(|index| *index + 1 == file_layers.len()) {
        return (
            AutomaticTrace::new(
                Some(user_scope),
                Some(ProjectScopeTrace::Included(project_trace_path)),
                discarded_categories,
            ),
            Ok(scope_project_chain(file_layers, index)),
        );
    }

    let (project_scope, result) = merge_project_scope_layers(
        file_layers,
        ProjectScope {
            file: project_file.as_deref(),
            trace_path: project_trace_path,
            trust: RootTrust {
                is_trusted_root,
                project_key: project_key.as_ref(),
            },
        },
    );
    (
        AutomaticTrace::new(Some(user_scope), project_scope, discarded_categories),
        result,
    )
}

/// Load project layers and preserve authority when operator and project paths overlap.
fn merge_project_scope_layers(
    discovered_layers: Vec<MergeLayer<'static>>,
    scope: ProjectScope<'_>,
) -> (Option<ProjectScopeTrace>, OrthoResult<Vec<ScopedFileLayer>>) {
    let ProjectScope {
        file: project_file,
        trace_path: project_trace_path,
        trust,
    } = scope;
    let error_trace = ProjectScopeTrace::Appended {
        path: project_trace_path.clone(),
        deduplication: None,
    };
    let result = project_scope_layers(project_file).map(|project_layers| {
        let discovered_layer_count = discovered_layers.len();
        let project_layer_count = project_layers.len();
        let project_index = project_layers
            .last()
            .and_then(MergeLayer::path)
            .and_then(|project| {
                discovered_layers
                    .iter()
                    .position(|layer| layer.path() == Some(project))
            });
        // A shared file reached by both roots has two authorities. Retain both
        // occurrences so project-chain quarantine cannot consume an operator
        // grant, and an operator occurrence cannot suppress a project request.
        let project_is_root =
            project_index.is_some_and(|index| index + 1 == discovered_layer_count);
        let appended_layer_count = if project_is_root {
            0
        } else {
            project_layer_count
        };
        let deduplication = ProjectLayerDeduplication::new(
            discovered_layer_count,
            project_layer_count,
            appended_layer_count,
        );
        let trace = if project_layer_count == 0 {
            None
        } else if appended_layer_count == 0 {
            Some(ProjectScopeTrace::Deduplicated {
                path: project_trace_path,
                deduplication,
            })
        } else {
            Some(ProjectScopeTrace::Appended {
                path: project_trace_path,
                deduplication: Some(deduplication),
            })
        };
        let layers = scope_merged_layers(discovered_layers, project_layers, project_index, trust);
        (trace, layers)
    });
    match result {
        Ok((trace, layers)) => (trace, Ok(layers)),
        Err(err) => (Some(error_trace), Err(err)),
    }
}

/// Assign authority per root occurrence without discarding shared files.
///
/// The operator root keeps its occurrences operator-scoped, except an occurrence
/// that is the project configuration file: a project can influence that file
/// wherever it is read from, so its authority is withheld. The separately loaded
/// project chain scopes its inherited parents through the project file and never
/// grants definition authority. When the discovered root itself is the project
/// file, the whole chain descends from a project-controlled root and is
/// distrusted as a unit.
fn scope_merged_layers(
    discovered_layers: Vec<MergeLayer<'static>>,
    project_layers: Vec<MergeLayer<'static>>,
    project_index: Option<usize>,
    trust: RootTrust<'_>,
) -> Vec<ScopedFileLayer> {
    let project_is_root = project_index.is_some_and(|index| index + 1 == discovered_layers.len());
    if let Some(index) = project_index.filter(|_| project_is_root) {
        return scope_project_chain(discovered_layers, index);
    }
    let primary_index = project_layers.len().saturating_sub(1);
    discovered_layers
        .into_iter()
        .map(|layer| scope_discovered_occurrence(layer, trust.is_trusted_root, trust.project_key))
        .chain(scope_project_chain(project_layers, primary_index))
        .collect()
}

/// Tag one operator-root occurrence with the authority its provenance earns.
///
/// A synthetic layer with no recorded path has unknown provenance, so it is
/// treated as untrusted rather than assumed to be operator configuration.
fn scope_discovered_occurrence(
    layer: MergeLayer<'static>,
    is_trusted_root: bool,
    project_key: Option<&ProjectKey>,
) -> ScopedFileLayer {
    let is_project_occurrence = match (project_key, layer.path()) {
        (Some(key), Some(path)) => key.is_ambiguous() || key.matches(path),
        (None, _) => false,
        (Some(_), None) => true,
    };
    if is_trusted_root && !is_project_occurrence {
        ScopedFileLayer::operator(layer)
    } else {
        ScopedFileLayer::untrusted(layer)
    }
}

/// Load the project-scope layers rooted at `project_file`, if one was found.
///
/// # Errors
///
/// Returns an error when the project file cannot be loaded.
fn project_scope_layers(project_file: Option<&Path>) -> OrthoResult<Vec<MergeLayer<'static>>> {
    let Some(path) = project_file else {
        return Ok(Vec::new());
    };
    match load_config_file_as_chain(path) {
        Ok(Some(chain)) => Ok(chain
            .values
            .into_iter()
            .map(|(value, layer_path)| MergeLayer::file(Cow::Owned(value), Some(layer_path)))
            .collect()),
        Ok(None) => Ok(Vec::new()),
        Err(err) => Err(err),
    }
}

#[cfg(test)]
mod property_tests;

#[cfg(test)]
mod quarantine_trace_tests;

#[cfg(test)]
mod replay_tests;

#[cfg(test)]
mod selector_tests;

#[cfg(test)]
mod tests;
