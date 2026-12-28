//! Cases for the recording Ninja shim.
//!
//! The shim's own test harness stands in for Netsuke: it invokes the installed
//! `ninja` with a crafted argument vector and reads back what was recorded. A
//! real `/bin/sh` stands in for the real Ninja, because the shim's contract is
//! about what it records and the argument vector it forwards, not about what
//! Ninja builds.

use super::{NinjaInvocation, RecordingNinja, WITNESS_VARIABLE};
use crate::fs as test_fs;
use anyhow::{Context, Result, ensure};
use camino::{Utf8Path, Utf8PathBuf};
use rstest::{fixture, rstest};
use std::process::Command;
use tempfile::TempDir;

/// A run-shaped layout: a `bin/` on `PATH`, a log directory, and a workspace.
struct Layout {
    /// Holds every directory alive for the test's duration.
    _root: TempDir,
    /// The directory the run's `PATH` names.
    bin: Utf8PathBuf,
    /// The directory the shim records into.
    log: Utf8PathBuf,
    /// The working directory the shim runs in.
    workspace: Utf8PathBuf,
    /// The build file a run would pass after `-f`.
    build_file: Utf8PathBuf,
}

/// Build a staged shim layout with a trivial build file.
#[fixture]
fn layout() -> Result<Layout> {
    let root = tempfile::tempdir().context("create shim layout")?;
    let raw_root = Utf8PathBuf::try_from(root.path().to_path_buf())
        .context("shim layout path should be UTF-8")?;
    let root_path = test_fs::canonicalize(&raw_root)
        .with_context(|| format!("canonicalize shim layout root {raw_root}"))?;
    let bin = root_path.join("bin");
    let log = root_path.join("log");
    let workspace = root_path.join("workspace");
    test_fs::create_dir_all(bin.as_std_path())?;
    test_fs::create_dir_all(workspace.as_std_path())?;
    let build_file = workspace.join("build.ninja");
    test_fs::write(&build_file, "build hello.txt: phony\n")?;
    Ok(Layout {
        bin,
        log,
        workspace,
        build_file,
        _root: root,
    })
}

/// Write a stub "real Ninja" that ignores its arguments and exits zero.
///
/// The shim `exec`s the real Ninja with the original argv, which includes
/// `-j 3 -f …`; `/bin/sh` would reject that, so the fake must accept any
/// arguments. Tests that need `-t commands` output write their own stub.
fn fake_real_ninja(layout: &Layout, script: &str) -> Result<camino::Utf8PathBuf> {
    let path = layout.workspace.join("fake-real-ninja");
    crate::fs::write(&path, script)?;
    crate::fs::set_mode(&path, 0o755)?;
    Ok(path)
}

/// Install a shim whose "real Ninja" is a stub that ignores its arguments.
fn install(layout: &Layout) -> Result<RecordingNinja> {
    let real = fake_real_ninja(layout, "#!/bin/sh\nexit 0\n")?;
    RecordingNinja::install(&layout.bin, &layout.log, &real)
}

/// Run the installed shim in `layout.workspace` with `args` and a witness value.
fn run_shim(layout: &Layout, args: &[&str], witness: &str) -> Result<()> {
    let status = Command::new(layout.bin.join("ninja").as_std_path())
        .args(args)
        .current_dir(layout.workspace.as_std_path())
        .env_clear()
        .env("PATH", layout.bin.as_str())
        .env(WITNESS_VARIABLE, witness)
        .status()
        .context("run the recording shim")?;
    ensure!(status.success(), "the shim should exit successfully");
    Ok(())
}

#[rstest]
fn the_shim_records_one_invocation_per_call(layout: Result<Layout>) -> Result<()> {
    let staging = layout?;
    let ninja = install(&staging)?;

    run_shim(&staging, &["-f", staging.build_file.as_str()], "first")?;
    run_shim(&staging, &["-f", staging.build_file.as_str()], "second")?;

    let invocations = ninja.invocations()?;
    ensure!(
        invocations.len() == 2,
        "two calls to the shim should record two invocations, got {invocations:#?}"
    );
    Ok(())
}

#[rstest]
fn the_shim_records_argv_cwd_witness_and_build_file(layout: Result<Layout>) -> Result<()> {
    let staging = layout?;
    let ninja = install(&staging)?;

    run_shim(
        &staging,
        &[
            "-j",
            "3",
            "-f",
            staging.build_file.as_str(),
            "--",
            "hello.txt",
        ],
        "witness-value",
    )?;

    let NinjaInvocation {
        argv,
        working_directory,
        witness,
        build_file,
        ..
    } = ninja
        .invocations()?
        .into_iter()
        .next()
        .context("the shim should have recorded one invocation")?;
    ensure!(
        argv == [
            "-j",
            "3",
            "-f",
            staging.build_file.as_str(),
            "--",
            "hello.txt"
        ],
        "the shim should record the argument vector exactly as passed, got {argv:?}"
    );
    ensure!(
        working_directory == staging.workspace.as_str(),
        "the shim should record its working directory, got {working_directory:?}"
    );
    ensure!(
        witness.as_deref() == Some("witness-value"),
        "the shim should record the witness variable, got {witness:?}"
    );
    ensure!(
        build_file == "build hello.txt: phony\n",
        "the shim should copy the build file it was given, got {build_file:?}"
    );
    Ok(())
}

#[rstest]
fn the_shim_plan_uses_the_real_ninja_commands_output(layout: Result<Layout>) -> Result<()> {
    let staging = layout?;
    // Install a "real Ninja" that answers `-t commands` with two fixed lines.
    let real = staging.workspace.join("fake-real-ninja");
    test_fs::write(&real, "#!/bin/sh\nprintf 'echo one\\necho two\\n'\n")?;
    test_fs::set_mode(&real, 0o755)?;
    let ninja = RecordingNinja::install(&staging.bin, &staging.log, &real)?;

    run_shim(&staging, &["-f", staging.build_file.as_str()], "witness")?;

    let invocation = ninja
        .invocations()?
        .into_iter()
        .next()
        .context("the shim should have recorded one invocation")?;
    ensure!(
        invocation.planned_commands == ["echo one", "echo two"],
        "the shim should record the command plan the real Ninja printed, got {:?}",
        invocation.planned_commands
    );
    ensure!(
        invocation.plan_succeeded,
        "the plan should be recorded as succeeded"
    );
    Ok(())
}

#[rstest]
fn the_shim_does_not_mistake_a_job_count_for_the_build_file(layout: Result<Layout>) -> Result<()> {
    let staging = layout?;
    let real = staging.workspace.join("fake-real-ninja");
    test_fs::write(&real, "#!/bin/sh\nprintf 'echo planned\\n'\n")?;
    test_fs::set_mode(&real, 0o755)?;
    let ninja = RecordingNinja::install(&staging.bin, &staging.log, &real)?;

    // `-j 3` comes first, so a shim that took the first non-flag argument would
    // copy the file `3` — which does not exist — instead of the build file.
    run_shim(
        &staging,
        &["-j", "3", "-f", staging.build_file.as_str()],
        "w",
    )?;

    let invocation = ninja
        .invocations()?
        .into_iter()
        .next()
        .context("the shim should have recorded one invocation")?;
    ensure!(
        invocation.planned_commands == ["echo planned"],
        "the shim should plan against the build file named after -f, not the job count, got {:?}",
        invocation.planned_commands
    );
    Ok(())
}

#[rstest]
fn a_shim_that_never_ran_reports_no_invocations(layout: Result<Layout>) -> Result<()> {
    let staging = layout?;
    let ninja = install(&staging)?;

    ensure!(
        ninja.invocations()?.is_empty(),
        "a shim that never ran should report no invocations"
    );
    Ok(())
}

#[rstest]
fn reinstalling_starts_a_fresh_recording_namespace(layout: Result<Layout>) -> Result<()> {
    let staging = layout?;
    let first = install(&staging)?;
    run_shim(&staging, &["-f", staging.build_file.as_str()], "first")?;
    ensure!(
        first.invocations()?.len() == 1,
        "the first installation should record one invocation"
    );

    let second = install(&staging)?;
    run_shim(&staging, &["-f", staging.build_file.as_str()], "second")?;

    let invocations = second.invocations()?;
    ensure!(
        invocations.len() == 1,
        "a fresh installation should not see the previous run's records, got {invocations:#?}"
    );
    ensure!(
        invocations
            .first()
            .is_some_and(|invocation| invocation.witness.as_deref() == Some("second")),
        "the fresh namespace should hold only the new run's invocation"
    );
    Ok(())
}

#[rstest]
fn the_plan_query_preserves_target_boundaries(layout: Result<Layout>) -> Result<()> {
    let staging = layout?;
    let real = staging.workspace.join("fake-real-ninja");
    test_fs::write(
        &real,
        "#!/bin/sh\ncase \" $* \" in\n  *\" -t commands \"*) printf '%s\\n' \"$@\" ;;\n  *) exit 0 ;;\nesac\n",
    )?;
    test_fs::set_mode(&real, 0o755)?;
    let ninja = RecordingNinja::install(&staging.bin, &staging.log, &real)?;
    test_fs::write(staging.workspace.join("matched.txt"), "content")?;

    run_shim(
        &staging,
        &[
            "-f",
            staging.build_file.as_str(),
            "--",
            "hello world.txt",
            "*.txt",
        ],
        "witness",
    )?;

    let invocation = ninja
        .invocations()?
        .into_iter()
        .next()
        .context("the shim should have recorded one invocation")?;
    let plan = &invocation.planned_commands;
    ensure!(
        plan.iter().any(|line| line == "hello world.txt"),
        "a target with a space should remain one plan argument, got {plan:?}"
    );
    ensure!(
        plan.iter().any(|line| line == "*.txt"),
        "a target with a wildcard should not expand in the plan query, got {plan:?}"
    );
    ensure!(
        !plan.iter().any(|line| line == "matched.txt"),
        "the wildcard should not expand against workspace files, got {plan:?}"
    );
    ensure!(
        invocation.argv
            == [
                "-f",
                staging.build_file.as_str(),
                "--",
                "hello world.txt",
                "*.txt"
            ],
        "the delegated build should still receive the original argument vector, got {:?}",
        invocation.argv
    );
    Ok(())
}

#[rstest]
fn a_build_flag_after_the_separator_is_not_taken_as_the_build_file(
    layout: Result<Layout>,
) -> Result<()> {
    let staging = layout?;
    let real = staging.workspace.join("fake-real-ninja");
    test_fs::write(
        &real,
        "#!/bin/sh\ncase \" $* \" in\n  *\" -t commands \"*) printf '%s\\n' \"$@\" ;;\n  *) exit 0 ;;\nesac\n",
    )?;
    test_fs::set_mode(&real, 0o755)?;
    let ninja = RecordingNinja::install(&staging.bin, &staging.log, &real)?;

    run_shim(
        &staging,
        &["-f", staging.build_file.as_str(), "--", "-f", "decoy.txt"],
        "witness",
    )?;

    let invocation = ninja
        .invocations()?
        .into_iter()
        .next()
        .context("the shim should have recorded one invocation")?;
    ensure!(
        invocation.build_file == "build hello.txt: phony\n",
        "a target named -f after -- must not replace the build file, got {:?}",
        invocation.build_file
    );
    ensure!(
        invocation
            .planned_commands
            .iter()
            .any(|line| line == "decoy.txt"),
        "the target after -- should reach the plan query, got {:?}",
        invocation.planned_commands
    );
    Ok(())
}

#[test]
fn the_shim_does_not_rewrite_placeholder_text_in_a_path() {
    let log = Utf8Path::new("/tmp/@REAL@/log");
    let real = Utf8Path::new("/tmp/@LOG@/ninja");
    let script = super::shim_script(log, real);
    let expected_header = format!("#!/bin/sh\nset -u\nlog='{log}'\nreal='{real}'\n");
    assert!(
        script.starts_with(&expected_header),
        "placeholder text in a path must not be substituted again, got header {:?}",
        script.lines().take(4).collect::<Vec<_>>()
    );
}
