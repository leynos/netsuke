//! Candidate selection for the restricted automatic discovery walk.
//!
//! The walk chooses among the dependency's location candidates and reads the
//! first chain that loads. Scope composition happens in the parent module,
//! which consumes this module's result; keeping selection here keeps the two
//! concerns from growing into one function.
//!
//! Nothing here logs. Discovery runs before the tracing filter is raised, so a
//! superseded candidate's closed error category travels back with the result
//! and is replayed by [`super::trace::AutomaticTrace::emit`].

use super::project_key::ProjectIdentity;
use ortho_config::{
    ConfigDiscovery, FileLayerChain, MergeLayer, OrthoError, OrthoResult, SharedEnvSource,
    load_config_file_as_chain,
};
use std::borrow::Cow;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Build the restricted automatic discovery scanner.
///
/// Anchors the project root to `directory` when supplied; otherwise the default
/// project roots apply. The builder is deliberately restricted to location
/// candidates: it registers no selector environment variable and injects no
/// explicit path, so every candidate is an operator-location or project-root
/// candidate and the walk cannot be steered from the environment or CLI.
pub(in crate::cli::discovery) fn config_discovery(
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
/// found wins. When a later candidate loads, the retained errors become
/// [`AutomaticChain::discarded_categories`] for the deferred trace. When no
/// candidate loads, the first retained error is returned instead, matching the
/// optional-error handling the previous single call produced.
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
/// by [`super::trace::AutomaticTrace::emit`].
pub(in crate::cli::discovery) fn first_automatic_chain(
    discovery: &ConfigDiscovery,
    user_candidates: &[PathBuf],
    identity: ProjectIdentity<'_>,
) -> OrthoResult<AutomaticChain> {
    let mut optional_errors: Vec<Arc<OrthoError>> = Vec::new();
    for candidate in discovery.candidates() {
        if is_refused_user_candidate(identity, user_candidates, &candidate) {
            continue;
        }
        // Decide authority before reading the candidate. The project path is a
        // mutable alias, so the post-load confirmation below may only
        // withhold trust, never grant it.
        let selected = identity.classify_root(&candidate);
        match load_config_file_as_chain(&candidate) {
            Ok(Some(chain)) => {
                let confirmed = identity.classify_root(&candidate);
                let discarded_categories = optional_errors
                    .iter()
                    .map(|error| super::super::telemetry::error_category(error.as_ref()))
                    .collect();
                return Ok(AutomaticChain {
                    layers: chain_layers(chain),
                    is_trusted_root: selected.is_trusted() && confirmed.is_trusted(),
                    is_project_root: selected.is_project() || confirmed.is_project(),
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
                is_project_root: false,
                discarded_categories: Vec::new(),
            })
        },
        Err,
    )
}

/// Outcome of the restricted automatic walk.
pub(in crate::cli::discovery) struct AutomaticChain {
    /// Layers from the first chain that loaded.
    pub(super) layers: Vec<MergeLayer<'static>>,
    /// Whether the root that supplied the chain may donate operator authority.
    pub(super) is_trusted_root: bool,
    /// Whether the chain descends from the project configuration file.
    pub(super) is_project_root: bool,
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
pub(in crate::cli::discovery) fn chain_layers(chain: FileLayerChain) -> Vec<MergeLayer<'static>> {
    chain
        .values
        .into_iter()
        .map(|(value, path)| MergeLayer::file(Cow::Owned(value), Some(path)))
        .collect()
}
