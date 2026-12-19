//! Cases for staging and observing a run.
//!
//! The staging cases need no `netsuke` binary; they check the workspace a run
//! receives. The observation cases are the harness's own end-to-end proof: they
//! run a real fixture with a real Ninja where one is available, and every
//! assertion after the skip guard would fail on a harness that recorded nothing.

use super::{ShallowEndWorkspace, ensure_ninja_available};
use anyhow::{Context, Result, ensure};
use camino::Utf8Path;
use rstest::rstest;

#[rstest]
fn staging_exposes_the_expected_directories() -> Result<()> {
    let workspace = ShallowEndWorkspace::from_fixture("quickstart-hello", &[])?;

    ensure!(
        crate::fs::is_dir(workspace.workspace().as_std_path()),
        "staging should create the workspace directory"
    );
    ensure!(
        crate::fs::is_dir(workspace.home().as_std_path()),
        "staging should create the private HOME"
    );
    ensure!(
        crate::fs::is_dir(workspace.log().as_std_path()),
        "staging should create the log directory"
    );
    ensure!(
        crate::fs::exists(workspace.workspace().join("Netsukefile")),
        "staging should copy the fixture manifest into the workspace"
    );
    Ok(())
}

#[cfg(unix)]
#[expect(
    clippy::print_stderr,
    reason = "test harness: an unavailable Ninja must report the skip in captured test output"
)]
#[rstest]
fn a_portable_run_records_ninja_and_writes_only_the_declared_output() -> Result<()> {
    if let Err(error) = ensure_ninja_available() {
        eprintln!("skipping the portable run: {error}");
        return Ok(());
    }
    let mut workspace = ShallowEndWorkspace::from_fixture("quickstart-hello", &[])?;
    let observation = workspace.run_portable(&[])?;
    observation.ensure_succeeded()?;

    ensure!(
        observation.ninja.len() == 1,
        "the shim should record exactly one Ninja invocation, got {:?}",
        observation.ninja
    );
    let invocation = observation
        .ninja
        .first()
        .context("the shim should record one Ninja invocation")?;
    ensure!(
        invocation.argv.iter().any(|arg| arg == "-f"),
        "the recorded argv should carry Netsuke's -f, got {:?}",
        invocation.argv
    );
    let expected_commands = vec!["echo 'Hello from Netsuke!' > hello.txt".to_owned()];
    ensure!(
        invocation.planned_commands == expected_commands,
        "the plan should be the one documented command, got {:?}",
        invocation.planned_commands
    );
    let expected_paths = vec![
        Utf8Path::new(".ninja_log").to_path_buf(),
        Utf8Path::new("hello.txt").to_path_buf(),
    ];
    let added = observation.delta.added_paths();
    ensure!(
        added == expected_paths,
        "the run should add only the declared output and Ninja's log to the workspace, got {added:?}"
    );
    let written = crate::fs::read_to_string(workspace.workspace().join("hello.txt"))?;
    ensure!(
        written == "Hello from Netsuke!\n",
        "the declared output should hold the documented greeting, got {written:?}"
    );
    ensure!(
        observation.proxy_requests == 0,
        "the run should make no proxy request, got {}",
        observation.proxy_requests
    );
    Ok(())
}
