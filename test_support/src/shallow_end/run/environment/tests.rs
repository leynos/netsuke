//! Cases for the run environment.
//!
//! The environment is the contract that makes a run's isolation checkable: every
//! value points at a controlled directory, the proxy variables point at the
//! tripwire, and no configuration discovery selector is carried.

use super::{LOCALE_VARIABLE, NINJA_OVERRIDE_VARIABLE, RunEnvironment, WITNESS_VARIABLE};
use crate::shallow_end::run::layout::{FixtureName, Layout};
use crate::shallow_end::tripwire::ProxyTripwire;
use anyhow::{Context, Result, ensure};
use rstest::rstest;
use std::collections::BTreeMap;

/// Stage a layout and environment for a run whose Ninja is `ninja`.
fn environment(ninja: &str) -> Result<(Layout, RunEnvironment, ProxyTripwire, tempfile::TempDir)> {
    let root = tempfile::tempdir().context("create run root")?;
    let layout = Layout::stage(&root, &FixtureName::new("quickstart-hello"), &[])?;
    let tripwire = ProxyTripwire::start()?;
    let environment = RunEnvironment::build(&layout, &tripwire, ninja);
    Ok((layout, environment, tripwire, root))
}

#[rstest]
fn every_controlled_directory_is_set() -> Result<()> {
    let (layout, environment, tripwire, _root) = environment("/usr/bin/ninja")?;
    let pairs: BTreeMap<String, String> = environment.as_pairs().into_iter().collect();

    for (name, expected) in [
        ("HOME", layout.home.as_str()),
        ("XDG_CONFIG_HOME", layout.xdg.config.as_str()),
        ("XDG_CACHE_HOME", layout.xdg.cache.as_str()),
        ("XDG_DATA_HOME", layout.xdg.data.as_str()),
        ("XDG_STATE_HOME", layout.xdg.state.as_str()),
        ("TMPDIR", layout.tmp.as_str()),
        ("PATH", layout.bin.as_str()),
    ] {
        let actual = pairs.get(name).map(String::as_str);
        ensure!(
            actual == Some(expected),
            "the environment should set {name} to its controlled directory {expected:?}, got {actual:?}"
        );
    }
    tripwire.shutdown()
}

#[rstest]
fn the_ninja_override_locale_and_witness_are_set() -> Result<()> {
    let (_layout, environment, tripwire, _root) = environment("/opt/ninja")?;
    let pairs: BTreeMap<String, String> = environment.as_pairs().into_iter().collect();

    let ninja = pairs.get(NINJA_OVERRIDE_VARIABLE).map(String::as_str);
    ensure!(
        ninja == Some("/opt/ninja"),
        "the environment should point Netsuke at the supplied Ninja, got {ninja:?}"
    );
    let locale = pairs.get(LOCALE_VARIABLE).map(String::as_str);
    ensure!(
        locale == Some("en-GB"),
        "the environment should select the en-GB locale, got {locale:?}"
    );
    let witness = pairs.get(WITNESS_VARIABLE).map(String::as_str);
    ensure!(
        witness == Some("shallow-end"),
        "the environment should carry the witness value, got {witness:?}"
    );
    tripwire.shutdown()
}

#[rstest]
fn the_proxy_variables_point_at_the_tripwire() -> Result<()> {
    let (_layout, environment, tripwire, _root) = environment("/opt/ninja")?;
    let pairs: BTreeMap<String, String> = environment.as_pairs().into_iter().collect();

    for name in [
        "HTTP_PROXY",
        "HTTPS_PROXY",
        "ALL_PROXY",
        "http_proxy",
        "https_proxy",
        "all_proxy",
    ] {
        let actual = pairs.get(name).map(String::as_str);
        ensure!(
            actual == Some(tripwire.url()),
            "the environment should point {name} at the tripwire {}, got {actual:?}",
            tripwire.url()
        );
    }
    let no_proxy = pairs.get("NO_PROXY").map(String::as_str);
    ensure!(
        no_proxy == Some(""),
        "the environment should clear NO_PROXY so nothing is exempted, got {no_proxy:?}"
    );
    tripwire.shutdown()
}

#[rstest]
fn a_configuration_selector_is_never_set() -> Result<()> {
    let (_layout, environment, tripwire, _root) = environment("/opt/ninja")?;
    let names: Vec<String> = environment
        .as_pairs()
        .into_iter()
        .map(|(name, _)| name)
        .collect();

    for selector in super::cleared_configuration_variables() {
        ensure!(
            !names.iter().any(|name| name == selector),
            "the environment must not carry the configuration selector {selector}"
        );
    }
    tripwire.shutdown()
}
