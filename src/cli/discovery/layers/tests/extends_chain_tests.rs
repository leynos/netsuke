//! Production-discovery coverage for the upstream `extends` chain bound.
//!
//! The loader-level tests pin the boundary itself. These run the production
//! automatic path, `discover_file_layers`, so the documented discovery rules
//! are exercised where they actually apply, and the discard telemetry is
//! asserted through the deferred replay rather than at emission time.
//!
//! The user-scope pass runs before the dependency's scan and rejects a present
//! but unloadable user candidate, so an overlong user chain fails rather than
//! falling back to a valid system file. The dependency's scan is only reached
//! when the user pass finds nothing, and it walks `XDG_CONFIG_DIRS` bases in
//! order, so a later system base can supersede an overlong earlier one.

use super::{TestEnv, replay_events, utf8_directory};
use crate::cli::Cli;
use crate::cli::discovery::discover_file_layers;
use crate::cli::discovery::event_assertions::find_event;
use crate::cli::discovery::paths::{FsPathNormalizer, normalized_path_key};
use crate::cli::discovery::unit_tests::write_extends_chain;
use anyhow::{Context, Result, ensure};
use cap_std::{ambient_authority, fs::Dir};
use ortho_config::OrthoError;
use std::path::Path;
use tempfile::tempdir;

/// Open `path` as a capability directory, creating it first.
fn config_dir(path: &Path) -> Result<Dir> {
    test_support::fs::create_dir_all(path)
        .with_context(|| format!("create config directory {}", path.display()))?;
    Dir::open_ambient_dir(path, ambient_authority())
        .with_context(|| format!("open config directory {}", path.display()))
}

/// Build discovery for an isolated project directory.
fn automatic_cli(project: &Path) -> Result<Cli> {
    test_support::fs::create_dir(project).context("create project directory")?;
    Ok(Cli {
        directory: Some(utf8_directory(project)?),
        ..Cli::default()
    })
}

/// Build the environment the production automatic path reads.
fn discovery_env(xdg_home: &Path, xdg_dirs: &std::ffi::OsStr, home: &Path) -> TestEnv {
    TestEnv::default()
        .with_var("HOME", home.as_os_str())
        .with_var("XDG_CONFIG_HOME", xdg_home.as_os_str())
        .with_var("XDG_CONFIG_DIRS", xdg_dirs)
}

/// An overlong user chain fails instead of falling back to a valid system file.
///
/// The user pass rejects a present but unloadable candidate. A valid system
/// candidate exists here, so a fallback would be observable as a successful
/// load; the assertion fails if that substitution ever starts happening.
#[test]
fn an_overlong_user_chain_fails_without_falling_back() -> Result<()> {
    let temp = tempdir().context("create temp dir")?;
    let xdg_home = temp.path().join("xdg-home");
    let user_dir = config_dir(&xdg_home.join("netsuke"))?;
    write_extends_chain(&user_dir, ortho_config::MAX_EXTENDS_DEPTH + 1)
        .context("write overlong user chain")?;
    let system = temp.path().join("system");
    let system_dir = config_dir(&system.join("netsuke"))?;
    system_dir
        .write("config.toml", b"jobs = 3\n")
        .context("write valid system config")?;
    let home = temp.path().join("home");
    test_support::fs::create_dir(&home).context("create home directory")?;
    let env = discovery_env(&xdg_home, system.as_os_str(), &home);
    let cli = automatic_cli(&temp.path().join("project"))?;

    let discovered = discover_file_layers(&cli, &env);
    let error = discovered
        .first_error()
        .context("an overlong user chain should fail despite a valid system file")?;

    ensure!(
        matches!(
            error.as_ref(),
            OrthoError::ExtendsDepthExceeded { limit, .. }
                if *limit == ortho_config::MAX_EXTENDS_DEPTH
        ),
        "the failure should name the upstream limit, got {error:?}"
    );
    Ok(())
}

/// An overlong system candidate is discarded for a later system candidate.
///
/// The user pass finds nothing, so the dependency's scan runs over two
/// `XDG_CONFIG_DIRS` bases. The first chain exceeds the bound and the second is
/// valid, which is the reachable production fallback the documented rule
/// describes. The discarded category travels with the discovered layers and is
/// replayed by the deferred trace.
#[test]
fn an_overlong_system_candidate_is_discarded_for_a_later_one() -> Result<()> {
    let temp = tempdir().context("create temp dir")?;
    let xdg_home = temp.path().join("xdg-home");
    test_support::fs::create_dir(&xdg_home).context("create xdg home")?;
    let overlong = temp.path().join("system-first");
    let overlong_dir = config_dir(&overlong.join("netsuke"))?;
    write_extends_chain(&overlong_dir, ortho_config::MAX_EXTENDS_DEPTH + 1)
        .context("write overlong system chain")?;
    let valid = temp.path().join("system-second");
    let valid_config = valid.join("netsuke/config.toml");
    let valid_dir = config_dir(&valid.join("netsuke"))?;
    valid_dir
        .write("config.toml", b"jobs = 3\n")
        .context("write valid system config")?;
    let xdg_dirs = std::env::join_paths([&overlong, &valid]).context("join system bases")?;
    let home = temp.path().join("home");
    test_support::fs::create_dir(&home).context("create home directory")?;
    let env = discovery_env(&xdg_home, &xdg_dirs, &home);
    let cli = automatic_cli(&temp.path().join("project"))?;

    let discovered = discover_file_layers(&cli, &env);
    ensure!(
        discovered.first_error().is_none(),
        "the later valid system candidate should load"
    );
    let expected = normalized_path_key(&FsPathNormalizer, &valid_config.to_string_lossy())
        .context("canonicalise the expected system path")?;
    let loaded: Vec<std::path::PathBuf> = discovered
        .layers()
        .iter()
        .filter_map(|layer| layer.path())
        .map(|path| normalized_path_key(&FsPathNormalizer, path.as_str()))
        .collect::<std::io::Result<Vec<_>>>()
        .context("canonicalise discovered layer paths")?;
    ensure!(
        loaded.len() == 1 && loaded.first() == Some(&expected),
        "the later valid system base should be the only layer, got {loaded:?}"
    );

    let events = replay_events(&discovered)?;
    let event = find_event(&events, "discarded a candidate load error")?;
    ensure!(
        event.contains("error_category=\"extends_depth\""),
        "the discarded overlong chain should report the depth category: {event}"
    );
    ensure!(
        event.contains("authority=\"automatic_chain\""),
        "the event should name the automatic walk as its authority: {event}"
    );
    Ok(())
}

/// An overlong project chain is the retained failure when nothing else loads.
///
/// Every user and system base is absent, so the project file is the only
/// candidate. Its chain exceeds the bound and the walk returns the error
/// rather than an empty layer set.
#[test]
fn an_overlong_project_chain_is_reported_as_the_retained_failure() -> Result<()> {
    let temp = tempdir().context("create temp dir")?;
    let project = temp.path().join("project");
    let project_dir = config_dir(&project)?;
    write_extends_chain(&project_dir, ortho_config::MAX_EXTENDS_DEPTH + 1)
        .context("write overlong project chain")?;
    project_dir
        .rename("config.toml", &project_dir, ".netsuke.toml")
        .context("name the chain entry as the project file")?;
    let absent = temp.path().join("absent");
    let home = temp.path().join("home");
    test_support::fs::create_dir(&home).context("create home directory")?;
    let env = discovery_env(&absent, absent.join("dirs").as_os_str(), &home);
    let cli = Cli {
        directory: Some(utf8_directory(&project)?),
        ..Cli::default()
    };

    let discovered = discover_file_layers(&cli, &env);
    let error = discovered
        .first_error()
        .context("an overlong project chain should fail the walk")?;

    ensure!(
        matches!(
            error.as_ref(),
            OrthoError::ExtendsDepthExceeded { limit, .. }
                if *limit == ortho_config::MAX_EXTENDS_DEPTH
        ),
        "the retained failure should name the upstream limit, got {error:?}"
    );
    Ok(())
}
