//! Test-support crate for Netsuke.
//!
//! This crate provides test-only utilities for:
//! - creating fake executables and deterministic Ninja status scripts
//! - composing injected and child-process environments
//! - pinning the active locale for snapshot tests (`EnLocalizer`, `en_localizer`,
//!   `LocalizerGuard`, `localizer_test_lock`, `set_en_localizer`)
//! - computing SHA-256 hashes for cache keys (hash module)
//! - spawning lightweight HTTP servers for network tests (http module)
//! - decoding the Windows Bash command transport in generated Ninja
//!   (`shell_transport` module)
//! - sandboxing PATH and HOME for the build-tools target tests (`build_tools` module)
//! - building the shared temporary-path snapshot filter (`temp_path_filter` module)
//! - reading a `strace` syscall log into structured evidence about a traced
//!   run's programs, path attempts, and network attempts (`syscall_trace` module)
//! - observing a real `netsuke` run's Ninja invocations, filesystem effects,
//!   and network attempts (`shallow_end` module, Unix only)
//! - redacting the diagnostic generator version in snapshots
//!   (`generator_version` module)
//!
//! All items are intended for use in tests within this workspace; avoid using
//! them in production code.
//!
//! Platform notes: fake executables are implemented for Unix and Windows.

pub mod bounded_process;
#[cfg(unix)]
pub mod build_tools;
pub mod check_ninja;
pub mod command_helper;
pub mod config_metrics;
pub mod env;
pub mod exec;
pub mod exit_status;
pub mod fixture;
pub mod fluent;
pub mod fs;
pub mod generator_version;
pub mod hash;
pub mod http;
pub mod locale_stubs;
pub mod localizer;
pub mod manifest;
pub mod netsuke;
pub mod ninja;
pub mod ninja_edge;
pub mod ninja_gen;
pub mod ninja_script;
pub mod ninja_semantics;
#[cfg(unix)]
pub mod shallow_end;
pub mod shell_transport;
pub mod stdlib_assert;
pub mod syscall_trace;
pub mod temp_path_filter;
pub mod terminal;
pub mod windows_argv;
/// Re-export the SHA-256 helper for concise call sites.
pub use hash::sha256_hex;

/// Re-export localizer helpers for integration tests.
pub use localizer::{
    EnLocalizer, LocalizerGuard, en_localizer, localizer_test_lock, set_en_localizer,
};

/// Re-export manifest helpers for integration tests.
pub use manifest::ensure_manifest_exists;

/// Helpers for writing executable stubs and setting executable bits in tests.
pub use exec::{make_executable, write_exec, write_exec_with_content};

/// Re-export the exit-status adapter for renderer fixtures.
pub use exit_status::exit_status;

mod error;
/// Thread-local tracing capture for integration-test observability assertions.
pub mod tracing_capture;
pub mod ui_fixture;
use anyhow::{Context, Result};
/// Format an error and its sources (outermost → root) using `Display`, joined
/// with ": ", to produce deterministic text for test assertions.
pub use error::display_error_chain;
use std::path::PathBuf;
use std::process::Command;
use tempfile::TempDir;

/// Errors returned when probing for required binaries on the test host.
#[derive(Debug)]
pub enum ProbesError {
    /// One or more probes failed; each string describes the failing command.
    Failures(Vec<String>),
}

impl std::fmt::Display for ProbesError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Failures(failures) => write!(
                f,
                "Required binaries missing or failing: {}",
                failures.join(", ")
            ),
        }
    }
}

impl std::error::Error for ProbesError {}

/// Create a fake Ninja executable that exits with `exit_code`.
///
/// Returns the temporary directory and the path to the executable.
///
/// The returned [`TempDir`] must be kept alive for the executable to remain on
/// disk.
///
/// # Example
///
/// ```rust,ignore
/// use test_support::fake_ninja;
///
/// // Create a fake `ninja` that exits with code 1
/// let (dir, ninja_path) = fake_ninja(1u8);
///
/// // Prepend `dir.path()` to PATH via your env helper, then spawn `ninja`.
/// // When `dir` is dropped, the fake executable is removed.
/// ```
///
/// # Errors
///
/// Returns an error if the temporary directory or fake executable cannot be created.
pub fn fake_ninja(exit_code: u8) -> Result<(TempDir, PathBuf)> {
    let dir = TempDir::new().context("fake_ninja: create temporary directory")?;
    write_fake_ninja(exit_code, dir)
}

#[cfg(all(test, unix))]
fn fake_ninja_in(exit_code: u8, parent: &std::path::Path) -> Result<(TempDir, PathBuf)> {
    let dir = tempfile::Builder::new()
        .prefix("netsuke-ninja-")
        .tempdir_in(parent)
        .context("fake_ninja: create temporary directory")?;
    write_fake_ninja(exit_code, dir)
}

/// Write a fake Ninja executable into `dir` and return it with the directory.
///
/// # Errors
///
/// Returns an error if the executable cannot be written.
fn write_fake_ninja(exit_code: u8, dir: TempDir) -> Result<(TempDir, PathBuf)> {
    #[cfg(unix)]
    let path = exec::write_exec_with_content(
        dir.path(),
        "ninja",
        &format!("#!/bin/sh\nexit {exit_code}\n"),
    )
    .context("fake_ninja: write script")?;
    #[cfg(windows)]
    let path = exec::write_exec_with_content(
        dir.path(),
        "ninja.cmd",
        &format!("@echo off\r\nexit /B {exit_code}\r\n"),
    )
    .context("fake_ninja: write batch file")?;

    Ok((dir, path))
}

#[cfg(all(test, unix))]
mod tests {
    //! Regression coverage for the fake-executable helpers on non-UTF-8
    //! temporary directories: exercises [`super::fake_ninja`] and
    //! [`super::check_ninja::fake_ninja_check_build_file`] with a temp
    //! directory rooted under a path containing invalid UTF-8 bytes,
    //! confirming both stubs are created on OS-native paths.
    use super::{TempDir, check_ninja::fake_ninja_check_build_file_in, fake_ninja_in};
    use crate::fs as test_fs;
    use anyhow::{Context, Result};
    use std::{ffi::OsString, os::unix::ffi::OsStringExt};

    #[test]
    fn fake_ninja_helpers_support_non_utf8_temp_directories() -> Result<()> {
        let parent = TempDir::new().context("create parent temporary directory")?;
        let non_utf8_root = parent.path().join(OsString::from_vec(b"tmp-\xff".to_vec()));
        test_fs::create_dir(&non_utf8_root).context("create non-UTF-8 temporary directory")?;

        let (_exit_dir, exit_script) = fake_ninja_in(0, &non_utf8_root)?;
        let (_check_dir, check_script) = fake_ninja_check_build_file_in(&non_utf8_root)?;

        anyhow::ensure!(exit_script.starts_with(&non_utf8_root));
        anyhow::ensure!(check_script.starts_with(&non_utf8_root));
        anyhow::ensure!(exit_script.exists(), "fake_ninja should create its script");
        anyhow::ensure!(
            check_script.exists(),
            "fake_ninja_check_build_file should create its script"
        );
        Ok(())
    }
}

/// Probe that required binaries are available in `PATH`.
///
/// Each entry provides the programme name and the arguments used to probe it,
/// typically `["--version"]`. The function returns `Ok(())` when every command
/// spawns and exits successfully. Failures yield `Err` containing
/// human-readable descriptions so callers can surface an appropriate skip
/// message.
///
/// # Examples
///
/// ```rust,no_run
/// use test_support::ensure_binaries_available;
///
/// if let Err(err) = ensure_binaries_available(&[("ninja", &["--version"])]) {
///     eprintln!("skipping test: {err}");
/// }
/// ```
///
/// # Errors
///
/// Returns [`ProbesError`] when one or more requested binaries cannot be executed successfully.
pub fn ensure_binaries_available(probes: &[(&str, &[&str])]) -> Result<(), ProbesError> {
    let mut failures = Vec::new();

    for (program, args) in probes {
        let probe = Command::new(program).args(*args).output();
        match probe {
            Ok(output) if output.status.success() => {}
            Ok(output) => failures.push(format!(
                "`{program}` exited with status {status}",
                status = output.status
            )),
            Err(err) => failures.push(format!("failed to spawn `{program}`: {err}")),
        }
    }

    if failures.is_empty() {
        Ok(())
    } else {
        Err(ProbesError::Failures(failures))
    }
}

/// Compiles the Rust examples in the v0.1.0 migration guide as doctests.
///
/// The guide shows embedders a rewrite for each changed API. An "after"
/// example is tagged `no_run`, so it must compile against the current API; a
/// "before" example that uses a removed name is tagged `compile_fail`, so it
/// must keep failing. Fences in other languages are not Rust and are skipped.
///
/// The hook lives here, not in the `netsuke` library, because the library's
/// module closure is the Kani proof scope and the guide is not a proof input.
#[cfg(doctest)]
#[doc = include_str!("../../docs/v0-1-0-migration-guide.md")]
pub struct MigrationGuideDoctests;
