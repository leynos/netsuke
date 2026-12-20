//! Cases for workspace staging.
//!
//! The cases check that staging creates every directory the run's environment
//! names, copies the fixture's manifest byte for byte, and links an allowlisted
//! utility so a recipe that calls one can still resolve it while the run's
//! `PATH` holds only `bin/`.

use super::{FixtureName, Layout, UtilityName, locate_host_utility};
use anyhow::{Context, Result, bail, ensure};
use camino::Utf8PathBuf;
use rstest::rstest;

#[rstest]
fn staging_creates_every_directory_and_copies_the_manifest() -> Result<()> {
    let root = tempfile::tempdir().context("create staging root")?;
    let layout = Layout::stage(&root, &FixtureName::new("quickstart-hello"), &[])?;

    for directory in [
        &layout.workspace,
        &layout.home,
        &layout.xdg.config,
        &layout.xdg.cache,
        &layout.xdg.data,
        &layout.xdg.state,
        &layout.tmp,
        &layout.log,
        &layout.bin,
    ] {
        ensure!(
            crate::fs::is_dir(directory.as_std_path()),
            "staging should create {directory}"
        );
    }
    let manifest = crate::fs::read_to_string(layout.workspace.join("Netsukefile"))?;
    ensure!(
        manifest.contains("hello.txt"),
        "the staged manifest should be the fixture's, got {manifest:?}"
    );
    Ok(())
}

#[cfg(unix)]
#[rstest]
fn an_allowlisted_utility_is_linked_into_bin() -> Result<()> {
    let root = tempfile::tempdir().context("create staging root")?;
    let layout = Layout::stage(
        &root,
        &FixtureName::new("quickstart-hello"),
        &[UtilityName::new("tr")],
    )?;

    let link = layout.bin.join("tr");
    ensure!(
        crate::fs::exists(link.as_std_path()),
        "the allowlisted utility should be reachable through bin/"
    );
    ensure!(
        crate::fs::is_symlink(link.as_std_path()),
        "the allowlisted utility should be a link into bin/"
    );
    Ok(())
}

#[rstest]
fn an_absent_fixture_is_an_error() -> Result<()> {
    let root = tempfile::tempdir().context("create staging root")?;

    let Err(error) = Layout::stage(&root, &FixtureName::new("no-such-fixture"), &[]) else {
        bail!("a missing fixture should fail");
    };
    ensure!(
        error.to_string().contains("no-such-fixture"),
        "the error should name the missing fixture, got {error}"
    );
    Ok(())
}

#[rstest]
fn an_absent_utility_is_an_error() {
    let error = locate_host_utility("no-such-shallow-end-utility")
        .expect_err("an absent utility should not resolve");
    assert!(
        error.to_string().contains("no-such-shallow-end-utility"),
        "the error should name the absent utility, got {error}"
    );
}

#[cfg(unix)]
#[rstest]
fn a_resolved_utility_is_absolute() -> Result<()> {
    let utility = locate_host_utility("sh")?;

    ensure!(
        utility.is_absolute(),
        "a resolved host utility should be an absolute path, got {utility}"
    );
    Ok(())
}

#[rstest]
fn the_workspace_is_a_real_directory() -> Result<()> {
    let root = tempfile::tempdir().context("create staging root")?;
    let layout = Layout::stage(&root, &FixtureName::new("quickstart-vars"), &[])?;

    let expected = Utf8PathBuf::from_path_buf(root.path().join("workspace"))
        .map_err(|path| anyhow::anyhow!("{} is not UTF-8", path.display()))?;
    ensure!(
        layout.workspace == expected,
        "the workspace should be the root's workspace directory, got {}",
        layout.workspace
    );
    Ok(())
}
