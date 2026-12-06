//! Discovery-level coverage for the upstream `extends` chain bound.
//!
//! The loader-level tests pin the boundary; these run the restricted automatic
//! walk so the documented discovery rule is exercised end to end. An overlong
//! chain that a later candidate supersedes is reported only through the bounded
//! discard event, and an overlong chain that no later candidate supersedes is
//! returned as the retained failure.

use super::super::{ProjectIdentity, config_discovery, first_automatic_chain};
use crate::cli::discovery::event_assertions::{capture_events, find_event};
use crate::cli::discovery::unit_tests::write_extends_chain;
use anyhow::{Context, Result, ensure};
use cap_std::{ambient_authority, fs::Dir};
use ortho_config::{MapEnv, OrthoError};
use std::sync::Arc;
use tempfile::tempdir;

use super::super::super::paths::FsPathNormalizer;

/// An overlong automatic candidate is discarded when a later candidate loads.
///
/// The users' guide promises that a chain reached only through automatic
/// discovery is reported when no later candidate loads. Here the overlong
/// user-scope candidate fails first and the system candidate loads, so the walk
/// succeeds and the discarded error is visible only through the bounded event,
/// whose category must be `extends_depth`.
#[test]
fn an_overlong_automatic_candidate_is_discarded_when_a_later_candidate_loads() -> Result<()> {
    let temp = tempdir().context("create temp dir")?;
    let project_dir = temp.path().join("project");
    let xdg_home = temp.path().join("xdg-home");
    let system = temp.path().join("system");
    test_support::fs::create_dir(&project_dir).context("create project dir")?;
    let user_dir = xdg_home.join("netsuke");
    test_support::fs::create_dir_all(&user_dir).context("create user config dir")?;
    let user_root =
        Dir::open_ambient_dir(&user_dir, ambient_authority()).context("open user config dir")?;
    write_extends_chain(&user_root, ortho_config::MAX_EXTENDS_DEPTH + 1)
        .context("write overlong user chain")?;
    test_support::fs::create_dir_all(system.join("netsuke")).context("create system config dir")?;
    test_support::fs::write(system.join("netsuke/config.toml"), "jobs = 3\n")
        .context("write system config")?;

    let mut env = MapEnv::new();
    env.insert("HOME", temp.path().join("absent").into_os_string());
    env.insert("XDG_CONFIG_HOME", xdg_home.as_os_str());
    env.insert("XDG_CONFIG_DIRS", system.as_os_str());
    let discovery = config_discovery(Some(&project_dir), Arc::new(env));
    let normalizer = FsPathNormalizer;
    let identity = ProjectIdentity::new(&normalizer, None);

    let ((layers, _), events) = capture_events(|| first_automatic_chain(&discovery, &[], identity))
        .map_err(|error| anyhow::anyhow!("restricted walk failed: {error:?}"))?;

    ensure!(
        !layers.is_empty(),
        "the later system candidate should load despite the overlong user chain"
    );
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

/// An overlong project-root chain is returned as the retained failure.
///
/// No user or system candidate exists, so the project file is the only
/// candidate. Its chain exceeds the bound, and the walk must return
/// `ExtendsDepthExceeded` naming the upstream limit, matching the users'
/// guide's statement that the failure is reported when no later candidate
/// loads.
#[test]
fn an_overlong_project_chain_is_reported_as_the_retained_failure() -> Result<()> {
    let temp = tempdir().context("create temp dir")?;
    let project_dir = temp.path().join("project");
    test_support::fs::create_dir(&project_dir).context("create project dir")?;
    let project_root =
        Dir::open_ambient_dir(&project_dir, ambient_authority()).context("open project dir")?;
    write_extends_chain(&project_root, ortho_config::MAX_EXTENDS_DEPTH + 1)
        .context("write overlong project chain")?;
    project_root
        .rename("config.toml", &project_root, ".netsuke.toml")
        .context("name the chain entry as the project file")?;

    let absent = temp.path().join("absent");
    let mut env = MapEnv::new();
    env.insert("HOME", absent.clone().into_os_string());
    env.insert("XDG_CONFIG_HOME", absent.join("home").into_os_string());
    env.insert("XDG_CONFIG_DIRS", absent.join("dirs").into_os_string());
    let discovery = config_discovery(Some(&project_dir), Arc::new(env));
    let normalizer = FsPathNormalizer;
    let identity = ProjectIdentity::new(&normalizer, None);

    let error = first_automatic_chain(&discovery, &[], identity)
        .err()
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
