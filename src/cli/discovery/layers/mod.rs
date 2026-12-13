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
use ortho_config::{MergeLayer, OrthoResult, SharedEnvSource, load_config_file_as_chain};
use std::borrow::Cow;
use std::path::Path;
#[cfg(test)]
use std::path::PathBuf;
#[cfg(test)]
use std::sync::Arc;

use super::diagnostics::{BoundedConfigPath, ProjectLayerDeduplication};
use super::paths::{PathNormalizer, project_scope_file};
pub(super) use super::project_policy::{ScopedFileLayer, retain_layers_and_resolve_json};
use super::project_policy::{scope_project_chain, scope_project_fetch_layers};

mod project_key;
pub(super) use project_key::{ProjectIdentity, ProjectKey, RootProvenance};

mod trace;
pub(in crate::cli::discovery) use trace::{AutomaticTrace, ProjectScopeTrace};

mod automatic;
pub(super) use automatic::{chain_layers, config_discovery, first_automatic_chain};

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
        is_project_root,
        user_scope,
        discarded_categories,
    } = match automatic_base_layers(directory, env_source, identity) {
        Ok(found) => found,
        // The pass failed before it reached a decision, so there is no
        // user-scope outcome to replay; discovery telemetry records the
        // failure itself.
        Err(error) => return (AutomaticTrace::default(), Err(error)),
    };

    let project_trace_path = BoundedConfigPath::from_path(project_file.as_deref());
    // A project path that changed while the chain loaded is an inconsistent
    // observation. Authority may be withheld on that evidence, never granted,
    // so the discovered chain keeps project scope and the project pass still
    // appends the current target.
    let identity_is_consistent = match (project_file.as_deref(), project_key.as_ref()) {
        (Some(path), Some(key)) => key.still_matches(normalizer, path),
        _ => true,
    };
    let trusted_root = is_trusted_root && identity_is_consistent;
    if is_project_root {
        let primary_index = file_layers.len().saturating_sub(1);
        return (
            AutomaticTrace::new(
                Some(user_scope),
                Some(ProjectScopeTrace::Included(project_trace_path)),
                discarded_categories,
            ),
            Ok(scope_project_chain(file_layers, primary_index)),
        );
    }

    let project_index = project_key.as_ref().and_then(|key| {
        file_layers
            .iter()
            .position(|layer| layer.path().is_some_and(|path| key.matches(path)))
    });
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
                is_trusted_root: trusted_root,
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
/// A synthetic layer with no recorded path has unknown provenance, and an
/// occurrence that matches the project key may be project-controlled. Both are
/// quarantined: project scope removes grant-bearing fields while untrusted
/// authority withholds executable policy. Only an occurrence from a trusted
/// root that provably names something else is operator configuration. An
/// unmatched occurrence from an untrusted root is never promoted to operator
/// scope.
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
        ScopedFileLayer::quarantined(layer)
    }
}

/// Scope an explicit chain against the project identity captured before load.
///
/// `selection` is the selected root's [`RootProvenance`], decided before the
/// chain loaded. The selected primary is the chain's last layer. When its
/// spelling is the project configuration path, or the selection itself was the
/// project file, every inherited layer is project-scoped: the project path is
/// a mutable alias, so a target that resolves elsewhere cannot demote the
/// selection. Otherwise a recorded occurrence that matches the pre-load key,
/// and every ancestor before it, is project-scoped.
///
/// An unrelated chain keeps operator scope so an explicit operator selection
/// retains its precedence — unless the selection was itself unresolved, or the
/// project identity changed while the chain loaded, or its key is ambiguous.
/// Then no occurrence can be proven distinct from the project file, so the
/// whole chain is quarantined rather than promoted.
pub(in crate::cli::discovery) fn scope_selected_primary_layer(
    layers: Vec<MergeLayer<'static>>,
    selection: RootProvenance,
    project_key: Option<&ProjectKey>,
    identity_is_consistent: bool,
) -> Vec<ScopedFileLayer> {
    if must_quarantine_selection(selection, project_key, identity_is_consistent) {
        return layers
            .into_iter()
            .map(ScopedFileLayer::quarantined)
            .collect();
    }
    if selection == RootProvenance::Project {
        let primary_index = layers.len().saturating_sub(1);
        return scope_project_fetch_layers(layers, primary_index);
    }
    let project_index = project_key.and_then(|key| {
        layers
            .iter()
            .position(|layer| layer.path().is_some_and(|path| key.matches(path)))
    });
    if let Some(index) = project_index {
        return scope_project_fetch_layers(layers, index);
    }
    layers.into_iter().map(ScopedFileLayer::untrusted).collect()
}

/// Report whether an explicit selection must quarantine its whole chain.
///
/// An unresolved selection, an inconsistent identity, or an ambiguous key
/// leaves no way to prove any occurrence is not the project file, so the chain
/// is quarantined rather than letting an early match return the later layers to
/// operator scope. An authoritative selection keeps the existing scoping.
fn must_quarantine_selection(
    selection: RootProvenance,
    project_key: Option<&ProjectKey>,
    identity_is_consistent: bool,
) -> bool {
    let is_ambiguous = project_key.is_some_and(ProjectKey::is_ambiguous);
    !identity_is_consistent || selection == RootProvenance::Untrusted || is_ambiguous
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
