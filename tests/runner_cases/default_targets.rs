//! Unix-only runner tests covering CLI default-target execution.
//!
//! The whole crate is Unix-only: it drives a fake `ninja` shell script and
//! the Unix-only `FakeNinjaFixture`, neither of which exists on Windows.

#![cfg(unix)]

use anyhow::{Context, Result, ensure};
use camino::{Utf8Path, Utf8PathBuf};
use netsuke::cli::{BuildArgs, Cli, Commands};
use netsuke::display_plan::{TerminalFacts, resolve_display_plan};
use netsuke::runner::{
    BuildTargets, CommandEnv, NINJA_ENV, NinjaBuildRequest, NinjaProcessOptions, StderrMode,
    run_ninja_with, run_with_ninja_program,
};
use rstest::{fixture, rstest};
use std::path::{Path, PathBuf};
use test_support::ninja_gen;

use crate::fixtures::create_test_manifest;

/// Test fixture that installs a temporary fake `ninja` environment.
///
/// `_ninja_dir` owns the temporary directory containing the generated fake
/// `ninja` binary and log file, `_guard` restores the overridden ninja
/// environment on drop, and `args_log` points to the recorded invocation
/// arguments emitted by the fake binary, each ended by a NUL byte.
#[cfg(unix)]
struct FakeNinjaFixture {
    _ninja_dir: tempfile::TempDir,
    ninja_path: PathBuf,
    args_log: PathBuf,
}

/// Creates a [`FakeNinjaFixture`] used to simulate ninja behaviour for tests,
/// returning a temporary environment and the recorded invocation log path.
#[cfg(unix)]
#[fixture]
fn fake_ninja_fixture() -> Result<FakeNinjaFixture> {
    use std::fs;
    use std::os::unix::fs::PermissionsExt;

    let ninja_dir = tempfile::tempdir().context("create fake ninja directory")?;
    let args_log = ninja_dir.path().join("ninja-args.log");
    let ninja_path = ninja_dir.path().join("ninja");
    fs::write(
        &ninja_path,
        format!(
            "#!/bin/sh\nprintf '%s\\0' \"$@\" > \"{}\"\nexit 0\n",
            args_log.display()
        ),
    )
    .with_context(|| format!("write fake ninja script {}", ninja_path.display()))?;
    let mut permissions = fs::metadata(&ninja_path)
        .with_context(|| format!("read fake ninja metadata {}", ninja_path.display()))?
        .permissions();
    permissions.set_mode(0o755);
    fs::set_permissions(&ninja_path, permissions)
        .with_context(|| format!("chmod fake ninja {}", ninja_path.display()))?;

    Ok(FakeNinjaFixture {
        _ninja_dir: ninja_dir,
        ninja_path,
        args_log,
    })
}

/// Targets named by one build invocation, kept apart by where they come from.
#[derive(Clone, Copy, Debug, Default)]
struct RequestedTargets<'a> {
    /// Targets from the `default_targets` configuration field.
    configured: &'a [&'a str],
    /// Targets named on the command line, which replace the configured ones.
    explicit: &'a [&'a str],
}

/// Return the individual arguments the fake `ninja` received.
///
/// An argument cannot contain a NUL byte, so splitting on it keeps a target
/// holding a line break distinct from two separate targets.
fn recorded_arguments(fixture: &FakeNinjaFixture) -> Result<Vec<String>> {
    let log = test_support::fs::read_to_string(&fixture.args_log)
        .with_context(|| format!("read fake ninja args log {}", fixture.args_log.display()))?;
    Ok(log.split_terminator('\0').map(String::from).collect())
}

/// Build the minimal manifest with the requested targets, then return the
/// arguments the fake `ninja` recorded.
fn logged_build_args(
    fixture: &FakeNinjaFixture,
    requested: RequestedTargets<'_>,
) -> Result<Vec<String>> {
    let owned = |targets: &[&str]| targets.iter().copied().map(String::from).collect();
    let (temp, manifest_path) = create_test_manifest()?;
    let cli = Cli {
        file: Utf8PathBuf::from_path_buf(manifest_path).map_err(|non_utf8| {
            anyhow::anyhow!("manifest path is not valid UTF-8: {}", non_utf8.display())
        })?,
        directory: Some(
            Utf8PathBuf::from_path_buf(temp.path().to_path_buf()).map_err(|non_utf8| {
                anyhow::anyhow!(
                    "temporary directory is not valid UTF-8: {}",
                    non_utf8.display()
                )
            })?,
        ),
        default_targets: owned(requested.configured),
        command: Some(Commands::Build(BuildArgs {
            targets: owned(requested.explicit),
        })),
        ..Cli::default()
    };

    run_with_ninja_program(
        &cli,
        resolve_display_plan(cli.display_policies(), TerminalFacts::default()),
        Utf8Path::from_path(&fixture.ninja_path).context("fake ninja path is not valid UTF-8")?,
    )
    .context("run build with the requested targets")?;

    recorded_arguments(fixture)
}

#[rstest]
fn run_build_uses_cli_default_targets_when_no_targets_are_requested(
    fake_ninja_fixture: Result<FakeNinjaFixture>,
) -> Result<()> {
    let arguments = logged_build_args(
        &fake_ninja_fixture?,
        RequestedTargets {
            configured: &["hello"],
            ..RequestedTargets::default()
        },
    )?;
    ensure!(
        arguments.iter().any(|argument| argument == "hello"),
        "expected fake ninja invocation to include default target 'hello', got: {arguments:?}"
    );
    Ok(())
}

/// Option-like targets, whether configured or explicit, must reach Ninja as
/// operands so they cannot replace the build file or move its directory.
#[rstest]
#[case::configured_build_file(
    RequestedTargets { configured: &["-f", "evil.ninja"], ..RequestedTargets::default() },
    &["--", "-f", "evil.ninja"]
)]
#[case::explicit_working_directory(
    RequestedTargets { explicit: &["-C", "evil", "default"], ..RequestedTargets::default() },
    &["--", "-C", "evil", "default"]
)]
fn option_like_targets_follow_the_operand_separator(
    fake_ninja_fixture: Result<FakeNinjaFixture>,
    #[case] requested: RequestedTargets<'_>,
    #[case] expected_tail: &[&str],
) -> Result<()> {
    let recorded = logged_build_args(&fake_ninja_fixture?, requested)?;
    let arguments: Vec<&str> = recorded.iter().map(String::as_str).collect();
    ensure!(
        arguments.ends_with(expected_tail),
        "targets must follow '--', got: {arguments:?}"
    );
    Ok(())
}

#[cfg(unix)]
/// Create trusted and attacker-controlled Ninja build files for integration tests.
fn create_real_ninja_build_files(trusted_dir: &Path, evil_dir: &Path) -> Result<PathBuf> {
    use std::fs;

    fs::create_dir(trusted_dir)
        .with_context(|| format!("create trusted directory {}", trusted_dir.display()))?;
    fs::create_dir(evil_dir)
        .with_context(|| format!("create attacker directory {}", evil_dir.display()))?;
    let trusted_build_file = trusted_dir.join("build.ninja");
    fs::write(
        &trusted_build_file,
        concat!(
            "rule touch\n",
            "  command = touch $out\n",
            "build safe-output: touch\n",
            "build safe: phony safe-output\n",
            "build -C: phony\n",
            "build ../evil: phony\n",
            "build default: phony\n"
        ),
    )
    .with_context(|| format!("write trusted build file {}", trusted_build_file.display()))?;
    fs::write(
        evil_dir.join("build.ninja"),
        concat!(
            "rule attack\n",
            "  command = touch attacker-output\n",
            "build safe: attack\n",
            "default safe\n"
        ),
    )
    .context("write attacker-controlled build file")?;
    Ok(trusted_build_file)
}

#[cfg(unix)]
#[rstest]
fn real_ninja_treats_option_like_targets_as_operands() -> Result<()> {
    let Some(workspace) = ninja_gen::ninja_integration_setup() else {
        return Ok(());
    };
    let trusted_dir = workspace.path().join("trusted");
    let evil_dir = workspace.path().join("evil");
    let trusted_build_file = create_real_ninja_build_files(&trusted_dir, &evil_dir)?;
    let targets = vec![
        String::from("safe"),
        String::from("-C"),
        String::from("../evil"),
        String::from("default"),
    ];
    let build_targets = BuildTargets::new(&targets);
    let options = NinjaProcessOptions {
        working_dir: Some(
            Utf8PathBuf::from_path_buf(trusted_dir.clone())
                .map_err(|path| anyhow::anyhow!("trusted path is not UTF-8: {}", path.display()))?,
        ),
        ..NinjaProcessOptions::default()
    };
    let build_file = Utf8PathBuf::from_path_buf(trusted_build_file).map_err(|path| {
        anyhow::anyhow!("trusted build file path is not UTF-8: {}", path.display())
    })?;
    let env = CommandEnv::inherit();
    let request = NinjaBuildRequest {
        program: Utf8Path::new("ninja"),
        options: &options,
        build_file: &build_file,
        targets: &build_targets,
        env: &env,
        stderr_mode: StderrMode::Forward,
    };

    run_ninja_with(&request).context("run real ninja with option-like target operands")?;

    ensure!(
        trusted_dir.join("safe-output").is_file(),
        "trusted build recipe should run in the trusted directory"
    );
    ensure!(
        !evil_dir.join("safe-output").exists(),
        "the -C operand must not redirect Ninja into the attacker directory"
    );
    ensure!(
        !evil_dir.join("attacker-output").exists(),
        "the attacker-controlled build file must not run"
    );
    Ok(())
}

/// A discovered project configuration names targets holding terminal controls
/// through both of its target fields. The verbose command log must show them
/// escaped, while Ninja receives the configured bytes as its operands.
#[rstest]
fn discovered_config_targets_are_escaped_in_logs_and_literal_in_ninja_args(
    fake_ninja_fixture: Result<FakeNinjaFixture>,
) -> Result<()> {
    let fixture = fake_ninja_fixture?;
    let (temp, _manifest_path) = create_test_manifest()?;
    test_support::fs::write(
        temp.path().join(".netsuke.toml"),
        concat!(
            "default_targets = [\"first\\r\\nforged\"]\n",
            "[cmds.build]\n",
            "targets = [\"second\\u001b[31m\\u202e\"]\n",
        ),
    )
    .context("write project configuration")?;

    let output = assert_cmd::cargo::cargo_bin_cmd!("netsuke")
        .current_dir(temp.path())
        .env_clear()
        .env("HOME", temp.path())
        .env("XDG_CONFIG_HOME", temp.path().join(".config"))
        .env(NINJA_ENV, &fixture.ninja_path)
        .args(["--verbose", "--color", "never", "build"])
        .output()
        .context("run netsuke with configured control-bearing targets")?;
    let stderr = String::from_utf8(output.stderr).context("stderr should be UTF-8")?;
    ensure!(output.status.success(), "build should succeed: {stderr:?}");

    let command_log = stderr
        .split('\n')
        .find(|line| line.contains("Executing command: "))
        .with_context(|| format!("missing command log in {stderr:?}"))?;
    ensure!(
        command_log.contains(r"-- first\r\nforged second\u{1b}[31m\u{202e} "),
        "expected escaped targets in {command_log:?}"
    );
    ensure!(
        !stderr.contains("first\r\nforged") && !stderr.contains("second\u{1b}[31m\u{202e}"),
        "raw target text reached stderr: {stderr:?}"
    );

    let recorded = recorded_arguments(&fixture)?;
    let arguments: Vec<&str> = recorded.iter().map(String::as_str).collect();
    ensure!(
        arguments.ends_with(&["--", "first\r\nforged", "second\u{1b}[31m\u{202e}"]),
        "Ninja should receive each literal target as one argument, got: {arguments:?}"
    );
    Ok(())
}
