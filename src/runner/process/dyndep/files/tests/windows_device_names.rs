//! Windows regression for device-named dyndep sidecars.
//!
//! Windows resolves a DOS device name before the filesystem, in every directory
//! and whatever extension it carries, so a sidecar called `prn.dd` can never be
//! opened as an ordinary file there. The retention properties exclude those
//! names for exactly that reason: see `is_windows_device_name` and
//! `writable_sidecar_name` in
//! `runner::process::dyndep::retention::tests::retention_proptests`. This
//! module pins the reason the exclusion exists instead of leaving it as an
//! unexplained precaution.
//!
//! CI run 44670862263 failed on `build-test-windows` because a generated
//! `prn.dd` could not be written, which is the observation this test keeps
//! reproducible. The risky open runs in a child process: a device open can
//! behave unlike an ordinary file error, and `output_within` bounds that child
//! so a hung device open fails this test rather than the runner.
//!
//! The test asserts the localized publication context and the directory's side
//! effects, never the platform's own error text, which is not stable across
//! Windows versions.

use super::*;
use anyhow::Context;
use mockable::{DefaultEnv, Env};
use rstest::{fixture, rstest};
use std::io::{ErrorKind, Write};
use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;
use test_support::bounded_process::output_within;

/// Environment variable carrying the worker's workspace path.
const WORKER_DIRECTORY: &str = "NETSUKE_TEST_DYNDEP_DEVICE_NAME_DIRECTORY";
/// Fully qualified name of the ignored worker, as the libtest filter matches
/// it.
const WORKER_NAME: &str =
    "runner::process::dyndep::files::tests::windows_device_names::prn_sidecar_worker";
/// Line the worker prints once its assertions pass.
const WORKER_MARKER: &str = "netsuke-dyndep-device-name:refused";
/// Sidecar path whose stem is the Windows printer device.
const DEVICE_SIDECAR_PATH: &str = ".netsuke/dyndep/prn.dd";
/// How long the device open may take before the parent fails the test.
const DEVICE_DEADLINE: Duration = Duration::from_secs(30);
/// The only dyndep entry a refused publication may leave behind.
///
/// The lease file is created before the first sidecar is attempted and stays
/// for later publications. Its name mirrors the private constant in
/// `retention`, which is not visible from this module.
const EXPECTED_DYNDEP_ENTRIES: [&str; 1] = [".netsuke-publication.lock"];

/// Open an owned workspace the parent and its child can both reach.
///
/// # Errors
///
/// Returns an error when the temporary directory cannot be created or opened
/// as a capability.
#[fixture]
fn device_workspace() -> Result<(tempfile::TempDir, Dir)> {
    let temp = tempfile::tempdir()?;
    let dir = temporary_dir(&temp)?;
    Ok((temp, dir))
}

/// Open the workspace the parent passed through the environment.
///
/// # Errors
///
/// Returns an error when the variable is absent, not UTF-8, or names a
/// directory this process cannot open.
fn worker_directory() -> Result<Dir> {
    let root = PathBuf::from(
        DefaultEnv
            .os_string(WORKER_DIRECTORY)
            .context("read the device-name worker directory")?,
    );
    let path = Utf8PathBuf::from_path_buf(root).map_err(|path| {
        anyhow::anyhow!(
            "device-name worker directory is not UTF-8: {}",
            path.display()
        )
    })?;
    Dir::open_ambient_dir(path, cap_std::ambient_authority()).map_err(Into::into)
}

/// Write the completion marker on a line of its own and flush it.
///
/// The leading line break is load-bearing. When libtest runs a test
/// single-threaded it writes `test <name> ... ` without a newline before the
/// body, so a marker written without it would share that line and the parent's
/// whole-line comparison would miss a worker that succeeded.
///
/// # Errors
///
/// Returns an error when the marker cannot be written or flushed, which would
/// hide the worker's success from the parent.
fn write_worker_marker(mut writer: impl Write, marker: &str) -> Result<()> {
    writeln!(writer, "\n{marker}")?;
    writer.flush()?;
    Ok(())
}

/// Materialize a device-named sidecar and assert the localized refusal.
///
/// The worker never spawns a process of its own, so the parent owns the only
/// wait in this test and the deadline is unambiguous.
///
/// # Errors
///
/// Returns an error when the workspace cannot be opened, when the publication
/// unexpectedly succeeds, or when the failure does not carry the localized
/// write context for the device path.
#[test]
#[ignore = "invoked by the bounded windows device-name test"]
fn prn_sidecar_worker() -> Result<()> {
    let dir = worker_directory()?;
    let device = sidecar(DEVICE_SIDECAR_PATH, "device-name regression");

    let Err(error) = materialize_dyndep_files(&dir, std::slice::from_ref(&device)) else {
        anyhow::bail!("Windows must refuse to materialize {DEVICE_SIDECAR_PATH}");
    };
    let expected = localization::message(keys::RUNNER_IO_DYNDEP_WRITE)
        .with_arg("path", DEVICE_SIDECAR_PATH)
        .to_string();
    ensure!(
        format!("{error:#}").contains(&expected),
        "the device open must surface the localized write context for \
         {DEVICE_SIDECAR_PATH}, got: {error:#}"
    );
    write_worker_marker(std::io::stdout().lock(), WORKER_MARKER)
}

/// List the dyndep directory's entry names without opening any of them.
///
/// # Errors
///
/// Returns an error when the directory cannot be traversed.
fn dyndep_entry_names(dir: &Dir) -> Result<Vec<String>> {
    dir.read_dir(DYNDEP_DIR)?
        .map(|entry| entry.and_then(|item| item.file_name()))
        .collect::<std::io::Result<Vec<_>>>()
        .map_err(Into::into)
}

/// A Windows host refuses a device-named sidecar and cleans up after itself.
///
/// The failure context is asserted in the child, so this test owns the
/// deadline, the child's status, and the workspace's side effects. It never
/// opens `prn.dd` itself: doing so would repeat the operation under test.
#[rstest]
fn a_device_named_sidecar_is_refused(
    device_workspace: Result<(tempfile::TempDir, Dir)>,
) -> Result<()> {
    let (temp, dir) = device_workspace?;
    let mut command = Command::new(std::env::current_exe()?);
    command
        .args(["--ignored", "--exact", WORKER_NAME, "--nocapture"])
        .env(WORKER_DIRECTORY, temp.path());

    let output = match output_within(&mut command, DEVICE_DEADLINE) {
        Ok(output) => output,
        Err(error) if error.kind() == ErrorKind::TimedOut => anyhow::bail!(
            "opening {DEVICE_SIDECAR_PATH} as a device did not return within {DEVICE_DEADLINE:?}"
        ),
        Err(error) => return Err(error).context("spawn the device-name worker"),
    };

    ensure!(
        output.status.success(),
        "the device-name worker failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    ensure!(
        stdout.lines().any(|line| line.trim_end() == WORKER_MARKER),
        "the worker never reported {WORKER_MARKER}; stdout: {stdout}; stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    ensure_no_temp_files(&dir)?;
    let names = dyndep_entry_names(&dir)?;
    ensure!(
        names
            .iter()
            .all(|name| EXPECTED_DYNDEP_ENTRIES.contains(&name.as_str())),
        "the refused publication must leave only its lease behind, found: {names:?}"
    );
    Ok(())
}
