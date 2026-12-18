//! Configuration file discovery and loading helpers.
//!
//! This module locates `OrthoConfig` file layers by scanning for config files
//! through [`ConfigDiscovery`], handling explicit paths from CLI flags and
//! environment variables, and loading TOML chains into [`MergeLayer`] values.
use ortho_config::{MapEnv, MergeLayer, OrthoResult, SharedEnvSource, load_config_file_as_chain};
use std::borrow::Cow;
use std::io;
use std::path::Path;
use std::sync::Arc;

use super::command::Cli;
use crate::host_pattern::HostPattern;

mod budget;
pub(crate) use budget::ProjectManifestBudgetRequest;

mod environment;
pub use environment::{EnvProvider, StdEnvProvider};

mod diagnostics;

mod json;

mod layers;

mod paths;

mod project_policy;

mod selector;

mod shell_definitions;
pub(crate) use shell_definitions::is_shells_key;
mod trace;

mod telemetry;
use diagnostics::{BoundedConfigPath, ConfigLoadFailureKind, ConfigLoadWarning};
use layers::collect_file_layers_with_normalizer_and_trace;
use paths::{FsPathNormalizer, PathNormalizer, project_scope_file};
#[cfg(test)]
use selector::{
    ConfigPathResolution, env_config_path, explicit_config_path_with_env, resolve_config_selector,
};
#[cfg(test)]
use std::path::PathBuf;
/// Record the discovery series for an already-timed phase at the boundary.
pub use telemetry::record_discovery_outcome;
use trace::{DiscoveryDiagnostics, DiscoveryTrace, FileLayerTrace};

mod merge_layers;
pub(crate) use merge_layers::push_discovered_file_layers;
/// Name of the environment variable that selects the configuration file.
///
/// Read as the primary selector after the `--config` CLI flag when a path is
/// not given explicitly.
const CONFIG_ENV_VAR: &str = "NETSUKE_CONFIG";

/// Environment variables consulted while discovering configuration layers.
const DISCOVERY_ENV_KEYS: [&str; 7] = [
    CONFIG_ENV_VAR,
    "HOME",
    "USERPROFILE",
    "XDG_CONFIG_HOME",
    "XDG_CONFIG_DIRS",
    "APPDATA",
    "LOCALAPPDATA",
];

/// Fetch-policy requests captured from project-chain occurrences before merging.
///
/// Project configuration is untrusted relative to operator configuration. The
/// merge boundary combines dependency-first requests while preserving
/// restrictions and preventing project occurrences from widening operator
/// grants without an operator opt-in.
#[derive(Debug, Default)]
pub(crate) struct ProjectFetchPolicyRequest {
    /// Optional request to deny every host by default.
    pub(crate) default_deny: Option<bool>,
    /// Additional schemes requested by the project configuration.
    pub(crate) allow_scheme: Vec<String>,
    /// Additional hosts requested by the project configuration.
    pub(crate) allow_host: Vec<HostPattern>,
}

impl ProjectFetchPolicyRequest {
    /// Append a later project-chain request after this dependency's request.
    pub(crate) fn append_with(&mut self, later: Self) {
        self.allow_scheme.extend(later.allow_scheme);
        self.allow_host.extend(later.allow_host);
        if later.default_deny.is_some() {
            self.default_deny = later.default_deny;
        }
    }
}

/// File layers and loading errors produced by one discovery pass.
///
/// The diagnostic pre-pass borrows the layers to resolve JSON output, then the
/// full merge consumes the same result. Keeping errors beside the layers lets
/// those phases retain their distinct error policies without rediscovery.
pub struct DiscoveredLayers {
    /// File layers found in discovery order, before precedence resolution.
    layers: Vec<MergeLayer<'static>>,
    /// Whether any discovered layer requested JSON output.
    json_preference: bool,
    /// Combined request quarantined from project-chain occurrences.
    project_fetch_policy_request: Option<ProjectFetchPolicyRequest>,
    /// Manifest-budget restrictions quarantined before generic merging.
    project_manifest_budget_request: ProjectManifestBudgetRequest,
    /// Loading errors deferred beside the layers that may still be usable.
    errors: Vec<Arc<ortho_config::OrthoError>>,
    /// Bounded trace for composition boundaries to emit after the merge.
    diagnostics: DiscoveryDiagnostics,
}

impl DiscoveredLayers {
    /// Borrow the file layers in discovery order.
    #[cfg(test)]
    pub(crate) fn layers(&self) -> &[MergeLayer<'static>] {
        &self.layers
    }

    /// Borrow the first discovery error, if loading failed.
    pub(crate) fn first_error(&self) -> Option<&Arc<ortho_config::OrthoError>> {
        self.errors.first()
    }

    /// Return the last valid JSON preference from the discovered file layers.
    pub(crate) const fn json_preference(&self) -> bool {
        self.json_preference
    }

    /// Consume into the raw layers and deferred discovery errors.
    pub(crate) fn into_parts(
        self,
    ) -> (
        Vec<MergeLayer<'static>>,
        Vec<Arc<ortho_config::OrthoError>>,
        Option<ProjectFetchPolicyRequest>,
        ProjectManifestBudgetRequest,
    ) {
        (
            self.layers,
            self.errors,
            self.project_fetch_policy_request,
            self.project_manifest_budget_request,
        )
    }
}

/// Layers and diagnostics returned by a side-effect-free discovery pass.
///
/// The diagnostic pre-pass reads the layers while retaining the bounded events
/// for a composition boundary to emit after it installs the tracing filter.
pub struct DiscoveryOutcome {
    /// File layers and deferred loading errors from the discovery pass.
    layers: DiscoveredLayers,
}

impl DiscoveryOutcome {
    /// Borrow file layers in discovery order.
    #[cfg(test)]
    pub(crate) fn layers(&self) -> &[MergeLayer<'static>] {
        self.layers.layers()
    }

    /// Borrow the first discovery error, if loading failed.
    pub(crate) fn first_error(&self) -> Option<&Arc<ortho_config::OrthoError>> {
        self.layers.first_error()
    }

    /// Return the last valid JSON preference from the discovered file layers.
    pub(crate) const fn json_preference(&self) -> bool {
        self.layers.json_preference()
    }

    /// Consume the outcome into the reusable file layers.
    #[must_use]
    pub fn into_layers(self) -> DiscoveredLayers {
        self.layers
    }

    /// Emit deferred diagnostics without repeating discovery.
    pub fn emit_diagnostics(&self) {
        self.layers.diagnostics.emit();
    }
}

/// Discover configuration layers once through the injected environment.
pub(crate) fn discover_file_layers(cli: &Cli, env: &impl EnvProvider) -> DiscoveryOutcome {
    discover_file_layers_with_normalizer(cli, env, &FsPathNormalizer)
}

/// Discover configuration layers through one path-normalization policy.
fn discover_file_layers_with_normalizer(
    cli: &Cli,
    env: &impl EnvProvider,
    normalizer: &impl PathNormalizer,
) -> DiscoveryOutcome {
    let (trace, load_warning, outcome) = collect_file_layers_with_env(cli, env, normalizer);
    let diagnostics = DiscoveryDiagnostics::new(trace, load_warning);
    let layers = match outcome {
        Ok(discovered_layers) => {
            let resolved = layers::retain_layers_and_resolve_json(discovered_layers);
            let resolved_diagnostics =
                diagnostics.with_env_grant_quarantine(resolved.env_grant_quarantine);
            DiscoveredLayers {
                layers: resolved.layers,
                json_preference: resolved.json_preference,
                project_fetch_policy_request: resolved.project_request,
                project_manifest_budget_request: resolved.project_budget_request,
                errors: resolved.errors,
                diagnostics: resolved_diagnostics,
            }
        }
        Err(error) => DiscoveredLayers {
            layers: Vec::new(),
            json_preference: Cli::default().json,
            project_fetch_policy_request: None,
            project_manifest_budget_request: ProjectManifestBudgetRequest::default(),
            errors: vec![error],
            diagnostics,
        },
    };
    DiscoveryOutcome { layers }
}

/// Load layers through the shared explicit-config precedence boundary.
/// Normal merging and early JSON resolution use it to retain their error policy.
fn collect_file_layers_with_env(
    cli: &Cli,
    env: &impl EnvProvider,
    normalizer: &impl PathNormalizer,
) -> (
    DiscoveryTrace,
    Option<ConfigLoadWarning>,
    OrthoResult<Vec<layers::ScopedFileLayer>>,
) {
    let resolution = selector::resolve_config_selector(cli.config.clone(), env);
    let (file_layers, load_warning, outcome) = resolution.path.as_deref().map_or_else(
        || {
            let (automatic_trace, outcome) = collect_file_layers_with_normalizer_and_trace(
                cli.directory.as_deref().map(camino::Utf8Path::as_std_path),
                normalizer,
                discovery_env_source(env),
            );
            (FileLayerTrace::Automatic(automatic_trace), None, outcome)
        },
        |path| {
            // Explicit selectors are independent of `-C/--directory`.
            // Relative paths retain their selector spelling and resolve
            // against the process working directory at load time; absolute
            // paths remain unchanged.
            let project_file =
                project_scope_file(cli.directory.as_deref().map(camino::Utf8Path::as_std_path));
            // Capture the project identity before the selected chain loads.
            // The project path is a mutable alias, so a target observed after
            // the load must not decide which file the selector named.
            let project_key = project_file
                .as_deref()
                .map(|file| layers::ProjectKey::classify(normalizer, file));
            // Decide the selector root's authority before it loads, exactly as
            // automatic discovery does. The project path is a mutable alias,
            // so classifying the selector only after the load could see a
            // changed target and mistake the selected root for another file.
            let selection =
                layers::ProjectIdentity::new(normalizer, project_key.as_ref()).classify_root(path);
            let (load_warning, outcome) = load_layers_from_path_with_warning(path);
            let identity_is_consistent = project_file
                .as_deref()
                .zip(project_key.as_ref())
                .is_none_or(|(file, key)| key.still_matches(normalizer, file));
            (
                FileLayerTrace::Explicit {
                    path: BoundedConfigPath::from_path(Some(path)),
                },
                load_warning,
                outcome.map(|chain| {
                    layers::scope_selected_primary_layer(
                        chain,
                        selection,
                        project_key.as_ref(),
                        identity_is_consistent,
                    )
                }),
            )
        },
    );
    (
        DiscoveryTrace::new(&resolution, file_layers),
        load_warning,
        outcome,
    )
}

/// Project the fixed discovery inputs from Netsuke's environment port.
///
/// This adapter is private to CLI configuration composition. It intentionally
/// exposes only discovery's documented lookup keys: `EnvironmentLayer` remains
/// the sole owner of complete `NETSUKE_*` enumeration for value merging.
pub(crate) fn discovery_env_source(env: &impl EnvProvider) -> SharedEnvSource {
    let mut source = MapEnv::new();
    for key in DISCOVERY_ENV_KEYS {
        if let Some(value) = env.get(key) {
            source.insert(key, value);
        }
    }
    Arc::new(source)
}

/// Load the configuration chain rooted at an explicit file path.
///
/// Unlike discovery, a missing explicit file is an error because the caller
/// selected it deliberately.
#[cfg(test)]
pub(crate) fn load_layers_from_path(path: &Path) -> OrthoResult<Vec<MergeLayer<'static>>> {
    let (load_warning, result) = load_layers_from_path_with_warning(path);
    if let Some(warning) = load_warning {
        warning.emit();
    }
    result
}

/// Load explicit layers while retaining a warning for the composition boundary.
fn load_layers_from_path_with_warning(
    path: &Path,
) -> (
    Option<ConfigLoadWarning>,
    OrthoResult<Vec<MergeLayer<'static>>>,
) {
    match load_config_file_as_chain(path) {
        Ok(Some(chain)) => (
            None,
            Ok(chain
                .values
                .into_iter()
                .map(|(value, layer_path)| MergeLayer::file(Cow::Owned(value), Some(layer_path)))
                .collect()),
        ),
        Ok(None) => {
            let error = Arc::new(ortho_config::OrthoError::File {
                path: path.to_path_buf(),
                source: Box::new(io::Error::new(
                    io::ErrorKind::NotFound,
                    "explicit configuration file not found",
                )),
            });
            (
                Some(ConfigLoadWarning::new(path, ConfigLoadFailureKind::Missing)),
                Err(error),
            )
        }
        Err(error) => (
            Some(ConfigLoadWarning::new(
                path,
                ConfigLoadFailureKind::LoadError,
            )),
            Err(error),
        ),
    }
}

/// Load file layers for early JSON resolution using injected environment access.
///
/// This delegates to the same precedence boundary as the normal merge path.
pub(crate) fn collect_diag_file_layers_with_env(
    cli: &Cli,
    env: &impl EnvProvider,
) -> DiscoveryOutcome {
    discover_file_layers(cli, env)
}

#[cfg(test)]
mod event_assertions;

#[cfg(test)]
mod tracing_tests;

#[cfg(test)]
mod helper_proptests;

/// Tests for explicit config-path precedence. Enumerated cases cover every
/// combination of `--config` and `NETSUKE_CONFIG` presence; a proptest property
/// test asserts the invariant for generated path values.
#[cfg(test)]
mod path_precedence_tests;

#[cfg(test)]
mod extends_proptests;

#[cfg(test)]
mod unit_tests;
