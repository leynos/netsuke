//! Differential tests for the restricted automatic discovery walk.
//!
//! `OrthoConfig`'s `compose_layers()` remains the reference implementation for
//! ordinary configuration: the restricted walk exists only so each candidate
//! root can be classified before its chain is loaded. For a configuration with
//! no authority claim in it, both traversals must therefore observe the same
//! layers in the same order, or fail identically. These tests keep that
//! equivalence honest for missing, malformed, inherited, and successful files.

use super::super::super::paths::{FailingPathNormalizer, FsPathNormalizer, PathNormalizer};
use super::super::{ProjectIdentity, ProjectKey, config_discovery, first_automatic_chain};
use super::{TestEnv, replay_events, utf8_directory};
use crate::cli::Cli;
use crate::cli::discovery::discover_file_layers;
use crate::cli::discovery::event_assertions::{EventAssertion, find_event};
use anyhow::{Context, Result, ensure};
use camino::{Utf8Path, Utf8PathBuf};
use ortho_config::{
    ConfigDiscovery, DiscoveryLayersOutcome, MapEnv, MergeLayer, SharedEnvSource,
    load_config_file_as_chain,
};
use serde_json::Value;
use std::path::Path;
use std::sync::Arc;
use tempfile::tempdir;

/// Comparable shape of a discovered layer chain.
///
/// Both traversals collapse to the same path and value pairs, so the alias keeps
/// the comparison helpers readable and their return types within the lint limit.
type FlatLayers = Vec<(Option<Utf8PathBuf>, Value)>;

/// Environment that isolates discovery from the host's configuration.
///
/// Selector, home, and XDG variables all point at paths inside `root` that the
/// test never creates, so only the candidates the test writes can be found.
fn isolated_env(root: &Path) -> SharedEnvSource {
    isolated_env_with_xdg(root, &root.join("absent").join("home"))
}

/// Isolate discovery while placing the user configuration under `xdg_home`.
fn isolated_env_with_xdg(root: &Path, xdg_home: &Path) -> SharedEnvSource {
    let mut env = MapEnv::new();
    let absent = root.join("absent");
    env.insert("HOME", absent.clone().into_os_string());
    env.insert("XDG_CONFIG_HOME", xdg_home.as_os_str());
    env.insert("XDG_CONFIG_DIRS", absent.join("dirs").into_os_string());
    Arc::new(env)
}

/// Return the rendered field names in a captured event.
///
/// Tokens without `=` belong to a field value (the fixed message contains
/// spaces), so only tokens whose prefix names a field contribute. A duplicate
/// or extra field appears here, which is what lets the event test reject a
/// widened event.
fn event_field_names(event: &str) -> Vec<&str> {
    event
        .split_whitespace()
        .filter_map(|token| token.split_once('=').map(|(name, _)| name))
        .collect()
}

/// Collapse layers into the path and value pair a comparison can observe.
fn flatten(layers: Vec<MergeLayer<'static>>) -> FlatLayers {
    layers
        .into_iter()
        .map(|layer| (layer.path().map(Utf8Path::to_owned), layer.into_value()))
        .collect()
}

/// Reproduce the pre-M1 outcome using `OrthoConfig`'s own composition.
fn legacy_outcome(discovery: &ConfigDiscovery) -> Result<FlatLayers, String> {
    let DiscoveryLayersOutcome {
        value,
        mut required_errors,
        mut optional_errors,
    } = discovery.compose_layers();
    if value.is_empty() {
        required_errors.append(&mut optional_errors);
    }
    required_errors
        .into_iter()
        .next()
        .map_or_else(|| Ok(flatten(value)), |error| Err(error.to_string()))
}

/// Produce the restricted walk's outcome in the same comparable shape.
fn restricted_outcome(
    discovery: &ConfigDiscovery,
    normalizer: &impl PathNormalizer,
    project_key: Option<&ProjectKey>,
) -> Result<FlatLayers, String> {
    // These cases reach the project file only through a project root, so no
    // user-scope candidate needs skipping: the walk still mirrors ortho's.
    let identity = ProjectIdentity::new(normalizer, project_key);
    first_automatic_chain(discovery, &[], identity)
        .map(|chain| flatten(chain.layers))
        .map_err(|error| error.to_string())
}

/// Build a discovery scanner anchored at `project_dir` for both walks.
fn scanner(project_dir: &Path, root: &Path) -> ConfigDiscovery {
    config_discovery(Some(&project_dir.to_path_buf()), isolated_env(root))
}

/// Compare the two traversals for the project file at `project_dir`.
fn compare_outcomes(project_dir: &Path, root: &Path) -> Result<(FlatLayers, FlatLayers)> {
    let discovery = scanner(project_dir, root);
    let project_key = ProjectKey::classify(&FsPathNormalizer, &project_dir.join(".netsuke.toml"));
    let legacy = legacy_outcome(&discovery);
    let restricted = restricted_outcome(&discovery, &FsPathNormalizer, Some(&project_key));
    match (&legacy, &restricted) {
        (Ok(legacy_layers), Ok(restricted_layers)) => {
            ensure!(
                legacy_layers == restricted_layers,
                "restricted walk observed {restricted_layers:?}, ortho observed {legacy_layers:?}"
            );
            Ok((legacy_layers.clone(), restricted_layers.clone()))
        }
        (Err(legacy_error), Err(restricted_error)) => {
            ensure!(
                legacy_error == restricted_error,
                "failure text diverged: ortho said {legacy_error:?}, restricted said {restricted_error:?}"
            );
            Ok((Vec::new(), Vec::new()))
        }
        _ => anyhow::bail!("outcome shape diverged: legacy={legacy:?}, restricted={restricted:?}"),
    }
}

#[test]
fn missing_configuration_matches_ortho_discovery() -> Result<()> {
    let temp = tempdir().context("create temp dir")?;
    let project_dir = temp.path().join("project");
    test_support::fs::create_dir(&project_dir).context("create project dir")?;

    let (legacy, _) = compare_outcomes(&project_dir, temp.path())?;

    let project_path = Utf8PathBuf::from_path_buf(project_dir.join(".netsuke.toml"))
        .map_err(|path| anyhow::anyhow!("project path is not UTF-8: {}", path.display()))?;
    ensure!(
        legacy
            .iter()
            .all(|(path, _)| path.as_ref() != Some(&project_path)),
        "a missing project file must not yield a project layer"
    );
    Ok(())
}

#[test]
fn malformed_configuration_matches_ortho_discovery() -> Result<()> {
    let temp = tempdir().context("create temp dir")?;
    let project_dir = temp.path().join("project");
    test_support::fs::create_dir(&project_dir).context("create project dir")?;
    test_support::fs::write(project_dir.join(".netsuke.toml"), "jobs = [\n")
        .context("write malformed project config")?;

    let discovery = scanner(&project_dir, temp.path());
    let project_key = ProjectKey::classify(&FsPathNormalizer, &project_dir.join(".netsuke.toml"));

    let legacy = legacy_outcome(&discovery);
    let restricted = restricted_outcome(&discovery, &FsPathNormalizer, Some(&project_key));

    ensure!(
        legacy.is_err() && restricted.is_err(),
        "a malformed configuration must fail in both traversals"
    );
    ensure!(
        legacy == restricted,
        "both traversals must report the same load failure"
    );
    Ok(())
}

/// A discarded automatic-chain error replays as one bounded telemetry event.
///
/// The first system base is malformed and the second loads, which is the
/// reachable production discard path: the user pass finds nothing, the
/// dependency scan supersedes the failed base, and the bounded category travels
/// with the discovered layers until `emit_diagnostics` replays it. The
/// assertions pin the replayed fields and prove the event carries neither the
/// candidate path nor the parse-error text. Sensitivity was checked by
/// temporarily adding the error's `Display` to the event, which makes this test
/// fail.
#[test]
fn discarded_automatic_chain_errors_replay_a_bounded_event() -> Result<()> {
    let temp = tempdir().context("create temp dir")?;
    let project_dir = temp.path().join("project");
    test_support::fs::create_dir(&project_dir).context("create project dir")?;
    let xdg_home = temp.path().join("xdg-home");
    test_support::fs::create_dir(&xdg_home).context("create xdg home")?;
    let first = temp.path().join("system-first");
    let malformed = first.join("netsuke/config.toml");
    test_support::fs::create_dir_all(malformed.parent().context("config parent")?)
        .context("create first system dir")?;
    test_support::fs::write(&malformed, "jobs = [\n").context("write malformed system config")?;
    let second = temp.path().join("system-second");
    test_support::fs::create_dir_all(second.join("netsuke")).context("create second system dir")?;
    test_support::fs::write(second.join("netsuke/config.toml"), "jobs = 3\n")
        .context("write valid system config")?;

    // Deriving both the formatted error and its source text from the same
    // loader the walk uses keeps the absence assertions specific: a leaked
    // path or parse message would contain one of them.
    let load_error = load_config_file_as_chain(&malformed)
        .err()
        .context("the malformed candidate should fail to load")?;
    let formatted_error = load_error.to_string();
    let source_text = std::error::Error::source(load_error.as_ref())
        .map(ToString::to_string)
        .context("the file error should carry its parse source")?;
    let source_fragment = source_text
        .lines()
        .next()
        .context("the parse source should have text")?;

    let xdg_dirs = std::env::join_paths([&first, &second]).context("join system bases")?;
    let env = TestEnv::default()
        .with_var("XDG_CONFIG_HOME", xdg_home.as_os_str())
        .with_var("XDG_CONFIG_DIRS", xdg_dirs.as_os_str());
    let cli = Cli {
        directory: Some(utf8_directory(&project_dir)?),
        ..Cli::default()
    };
    let discovered = discover_file_layers(&cli, &env);
    ensure!(
        discovered.first_error().is_none(),
        "the later system candidate should load despite the malformed first one"
    );
    ensure!(
        !discovered.layers().is_empty(),
        "the later system candidate should supply layers"
    );

    let events = replay_events(&discovered)?;
    let event = find_event(&events, "discarded a candidate load error")?;
    EventAssertion::new(event, &malformed).ensure_private_event_fields(&formatted_error)?;
    ensure!(
        !event.contains(source_fragment),
        "the event must not carry parse-error text: {event}"
    );
    let mut fields = event_field_names(event);
    fields.sort_unstable();
    ensure!(
        fields == ["authority", "error_category", "message"],
        "the event must carry only the fixed message, error_category and authority fields: {event}"
    );
    ensure!(
        event.contains("error_category=\"file\""),
        "the discarded error should report its bounded category: {event}"
    );
    ensure!(
        event.contains("authority=\"automatic_chain\""),
        "the event should name the automatic walk as its authority: {event}"
    );
    Ok(())
}

#[test]
fn inherited_configuration_matches_ortho_discovery() -> Result<()> {
    let temp = tempdir().context("create temp dir")?;
    let project_dir = temp.path().join("project");
    test_support::fs::create_dir(&project_dir).context("create project dir")?;
    test_support::fs::write(project_dir.join("base.toml"), "jobs = 1\n")
        .context("write inherited config")?;
    test_support::fs::write(
        project_dir.join(".netsuke.toml"),
        "extends = \"base.toml\"\ndefault_targets = [\"alpha\"]\n",
    )
    .context("write project config")?;

    let (legacy, restricted) = compare_outcomes(&project_dir, temp.path())?;

    let names = |layers: &[(Option<Utf8PathBuf>, Value)]| -> Vec<String> {
        layers
            .iter()
            .filter_map(|(path, _)| path.as_deref())
            .filter_map(Utf8Path::file_name)
            .map(ToOwned::to_owned)
            .collect()
    };
    ensure!(
        names(&legacy) == ["base.toml", ".netsuke.toml"],
        "the inherited chain should keep both occurrences in dependency order"
    );
    ensure!(
        names(&restricted) == names(&legacy),
        "inherited occurrences must be ordered identically"
    );
    Ok(())
}

#[test]
fn successful_configuration_matches_ortho_discovery() -> Result<()> {
    let temp = tempdir().context("create temp dir")?;
    let project_dir = temp.path().join("project");
    let xdg_home = temp.path().join("xdg-home");
    test_support::fs::create_dir(&project_dir).context("create project dir")?;
    test_support::fs::create_dir_all(xdg_home.join("netsuke")).context("create xdg config dir")?;
    test_support::fs::write(xdg_home.join("netsuke/config.toml"), "jobs = 2\n")
        .context("write operator config")?;

    let discovery = config_discovery(
        Some(&project_dir),
        isolated_env_with_xdg(temp.path(), &xdg_home),
    );
    let project_key = ProjectKey::classify(&FsPathNormalizer, &project_dir.join(".netsuke.toml"));

    let legacy = legacy_outcome(&discovery);
    let restricted = restricted_outcome(&discovery, &FsPathNormalizer, Some(&project_key));

    ensure!(
        legacy == restricted,
        "an ordinary operator configuration must resolve identically"
    );
    let layers = legacy.map_err(anyhow::Error::msg)?;
    let loaded = layers
        .first()
        .and_then(|(path, _)| path.as_deref())
        .context("the operator configuration should record its path")?;
    ensure!(
        loaded.ends_with("netsuke/config.toml") && layers.len() == 1,
        "the xdg candidate should supply the only layer, got {layers:?}"
    );
    Ok(())
}

/// A chain loaded through an unresolvable candidate must not donate authority.
///
/// The walk still returns the chain, because the file itself loaded: only the
/// candidate's identity is in doubt. Withholding trust is the fail-closed
/// answer, matching the ambiguous-key rule, and it must not degrade into
/// dropping a layer the composition would otherwise keep.
#[test]
fn unresolved_candidate_chain_is_not_trusted() -> Result<()> {
    let temp = tempdir().context("create temp dir")?;
    let project_dir = temp.path().join("project");
    let xdg_home = temp.path().join("xdg-home");
    test_support::fs::create_dir(&project_dir).context("create project dir")?;
    test_support::fs::create_dir_all(xdg_home.join("netsuke")).context("create xdg config dir")?;
    test_support::fs::write(xdg_home.join("netsuke/config.toml"), "jobs = 2\n")
        .context("write operator config")?;

    let discovery = config_discovery(
        Some(&project_dir),
        isolated_env_with_xdg(temp.path(), &xdg_home),
    );
    let project_key = ProjectKey::classify(&FsPathNormalizer, &project_dir.join(".netsuke.toml"));

    let identity = ProjectIdentity::new(&FailingPathNormalizer, Some(&project_key));
    let chain = first_automatic_chain(&discovery, &[], identity)
        .map_err(|error| anyhow::anyhow!("{error}"))?;

    ensure!(
        !chain.layers.is_empty(),
        "the operator configuration should still supply a layer"
    );
    ensure!(
        !chain.is_trusted_root,
        "a candidate whose identity cannot be established must not donate operator authority"
    );
    Ok(())
}
