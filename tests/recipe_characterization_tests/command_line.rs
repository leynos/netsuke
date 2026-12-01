//! Command-line characterization for the corpus's delegation cases.
//!
//! The library boundary shows that lowering succeeds and emission rejects a
//! delegating selection. This module shows what a *user* sees: which
//! subcommands accept the manifest and which fail, with what status, and in
//! which output stream. It is the boundary a compatibility exception to `CO-1`
//! is measured at, so it asserts observable behaviour rather than internal
//! shape.
//!
//! Every command runs through `assert_cmd` with a cleared environment, so the
//! mutation is confined to the child process (`C-8`).

use std::path::Path;

use anyhow::{Context, Result, ensure};
use assert_cmd::Command;
use netsuke::locale_resolution::{LocaleEnvProvider, SystemEnv};
use tempfile::TempDir;

/// The manifest that selects a delegating rule.
const DELEGATING: &str = "tests/data/recipe_characterization/del/one_hop.yml";

/// The control manifest that selects a rule with a command.
const DIRECT: &str = "tests/data/recipe_characterization/sel/direct_command.yml";

/// The manifest whose delegating selection sits behind a false `when`.
const CONDITIONAL: &str = "tests/data/recipe_characterization/del/conditional_entry.yml";

/// A workspace holding one corpus manifest as its `Netsukefile`.
fn workspace_with(manifest: &str) -> Result<TempDir> {
    let source = std::fs::read_to_string(manifest)
        .with_context(|| format!("read corpus manifest {manifest}"))?;
    let workspace = tempfile::tempdir().context("create a characterization workspace")?;
    std::fs::write(workspace.path().join("Netsukefile"), source)
        .context("write the workspace Netsukefile")?;
    Ok(workspace)
}

/// A `netsuke` command in `workspace` with a cleared environment.
///
/// `env_clear` is what confines the child's environment (`C-8`); `PATH` and,
/// on Windows, `SystemRoot` are restored because the child needs them.
fn netsuke(workspace: &Path) -> Command {
    let mut command = assert_cmd::cargo::cargo_bin_cmd!("netsuke");
    command.current_dir(workspace).env_clear();
    if let Some(path) = SystemEnv.var("PATH") {
        command.env("PATH", path);
    }
    if cfg!(windows)
        && let Some(system_root) = SystemEnv.var("SystemRoot")
    {
        command.env("SystemRoot", system_root);
    }
    command.arg("--locale").arg("en-US");
    command
}

/// Run one subcommand and return its exit code, standard output, and standard
/// error.
fn run(workspace: &Path, arguments: &[&str]) -> Result<(i32, String, String)> {
    let output = netsuke(workspace)
        .args(arguments)
        .output()
        .context("run the netsuke binary")?;
    Ok((
        output.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&output.stdout).into_owned(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    ))
}

/// The debug-build status of a panicking run, and the release-build status of
/// a typed error.
const PANIC_STATUS: i32 = 101;

/// The status a release build reports for the backend rejection.
const RELEASE_REJECTION_STATUS: i32 = 1;

/// Query and graph subcommands accept a delegating selection; emitting ones
/// do not.
///
/// # Errors
///
/// Returns an error when a subcommand's status or message differs from what
/// the release contract states.
#[test]
fn delegation_is_rejected_only_by_emitting_commands() -> Result<()> {
    let workspace = workspace_with(DELEGATING)?;
    for accepted in [["graph"].as_slice(), &["help", "targets"]] {
        let (status, _, stderr) = run(workspace.path(), accepted)?;
        ensure!(
            status == 0,
            "{accepted:?} should accept a delegating selection, got {status}: {stderr}"
        );
    }
    for rejected in [
        ["generate"].as_slice(),
        &["--json", "generate"],
        &["build"],
        &["clean"],
    ] {
        assert_emitting_command_rejects(workspace.path(), rejected)?;
    }
    Ok(())
}

/// Assert one emitting subcommand rejects the delegating manifest.
fn assert_emitting_command_rejects(workspace: &Path, arguments: &[&str]) -> Result<()> {
    let (status, _, stderr) = run(workspace, arguments)?;
    if cfg!(debug_assertions) {
        ensure!(
            status == PANIC_STATUS,
            "{arguments:?} should panic in a debug build, got {status}: {stderr}"
        );
        ensure!(
            stderr.contains("rules do not reference other rules"),
            "{arguments:?} should name the delegation rejection: {stderr}"
        );
        if arguments.contains(&"--json") {
            ensure!(
                !stderr.contains("\"diagnostics\""),
                "{arguments:?} should write no JSON document: {stderr}"
            );
        }
    } else {
        ensure!(
            status == RELEASE_REJECTION_STATUS,
            "{arguments:?} should fail with status 1 in a release build, got {status}: {stderr}"
        );
    }
    Ok(())
}

/// The control manifest is accepted by every emitting subcommand.
///
/// This is what makes the rejection above attributable to delegation rather
/// than to the corpus manifest's shape.
///
/// # Errors
///
/// Returns an error when a subcommand rejects the control manifest.
#[test]
fn the_direct_control_is_accepted_by_every_command() -> Result<()> {
    let workspace = workspace_with(DIRECT)?;
    for accepted in [["graph"].as_slice(), &["help", "targets"], &["generate"]] {
        let (status, _, stderr) = run(workspace.path(), accepted)?;
        ensure!(
            status == 0,
            "control: {accepted:?} should accept a direct selection, got {status}: {stderr}"
        );
    }
    Ok(())
}

/// A delegating selection behind a false `when` is dropped by build loading,
/// so `generate` never sees it, and `check` accepts it because delegation
/// lowers today.
///
/// The control is a *missing* rule in the same position: `generate` still
/// succeeds, but `check` fails. The difference between the two is what makes
/// the eventual `POL-DELEGATION` change a `check`-visible exception to `CO-1`,
/// and naming it here keeps that consequence measured rather than assumed.
///
/// # Errors
///
/// Returns an error when either status differs from the recorded behaviour.
#[test]
fn conditional_delegation_passes_every_command() -> Result<()> {
    let workspace = workspace_with(CONDITIONAL)?;
    let (generate_status, _, generate_stderr) = run(workspace.path(), &["generate"])?;
    ensure!(
        generate_status == 0,
        "generate should drop the false `when` entry, got {generate_status}: {generate_stderr}"
    );
    #[cfg(feature = "lint")]
    {
        let (check_status, _, check_stderr) = run(workspace.path(), &["check"])?;
        ensure!(
            check_status == 0,
            "check should accept a delegating selection, got {check_status}: {check_stderr}"
        );
        let control = workspace_with_missing_rule()?;
        let (control_generate, _, _) = run(control.path(), &["generate"])?;
        ensure!(
            control_generate == 0,
            "generate should drop the missing-rule entry, got {control_generate}"
        );
        let (control_check, _, control_stderr) = run(control.path(), &["check"])?;
        ensure!(
            control_check != 0,
            "check should fail on the missing rule it still lowers: {control_stderr}"
        );
    }
    Ok(())
}

/// The conditional entry's control: a *missing* rule behind the same `when`.
#[cfg(feature = "lint")]
fn workspace_with_missing_rule() -> Result<TempDir> {
    let workspace = tempfile::tempdir().context("create a control workspace")?;
    std::fs::write(
        workspace.path().join("Netsukefile"),
        concat!(
            "netsuke_version: \"1.0.0\"\n",
            "targets:\n",
            "  - name: ok\n",
            "    command: echo ok\n",
            "  - name: out\n",
            "    rule: nope\n",
            "    when: \"env('NETSUKE_CHARACTERIZE', default='') == 'on'\"\n",
        ),
    )
    .context("write the control Netsukefile")?;
    Ok(workspace)
}
