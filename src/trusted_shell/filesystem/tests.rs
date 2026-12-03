//! Real-filesystem tests for the inspection and locator adapters.
//!
//! The inspection tests drive the production adapter, so they exercise the
//! sanctioned probe itself rather than a fake. The locator tests inject a
//! fixture system directory, so they run on either host.

use super::{inspect, locate_power_shell, locate_power_shell_with};
use crate::power_shell_location::SystemDirectory;
use crate::trusted_shell::error::{Inspection, SystemLocationCause, UnusableReason};
use anyhow::{Context, Result, ensure};
use camino::{Utf8Path, Utf8PathBuf};
use rstest::{fixture, rstest};
use std::path::PathBuf;
use tempfile::TempDir;
use test_support::exec::write_exec;
use test_support::fs as test_fs;

/// Own a temporary directory addressed as UTF-8.
struct TempRoot {
    /// The directory itself.
    root: Utf8PathBuf,
    /// Keep the directory alive for the test's lifetime.
    _tempdir: TempDir,
}

impl TempRoot {
    /// Create one temporary directory.
    fn new() -> Result<Self> {
        let tempdir = TempDir::new().context("create tempdir")?;
        let root = Utf8PathBuf::from_path_buf(tempdir.path().to_path_buf())
            .map_err(|path| anyhow::anyhow!("utf8 path required, got {path:?}"))?;
        Ok(Self {
            root,
            _tempdir: tempdir,
        })
    }

    /// Borrow the directory.
    fn path(&self) -> &Utf8Path {
        self.root.as_path()
    }
}

/// Provide the temporary directory fixture.
#[fixture]
fn root() -> Result<TempRoot> {
    TempRoot::new()
}

/// Report whether this process runs as root.
///
/// A root process may inspect a mode-zero directory, so the permission case
/// cannot be exercised there.
#[cfg(target_os = "linux")]
fn running_as_root() -> bool {
    test_support::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|status| {
            status
                .lines()
                .find(|line| line.starts_with("Uid:"))
                .and_then(|line| line.split_whitespace().nth(1).map(str::to_owned))
        })
        .is_some_and(|uid| uid == "0")
}

/// Report the production locator's refusal on a non-Windows host.
#[cfg(not(windows))]
#[test]
fn the_production_locator_refuses_on_non_windows() -> Result<()> {
    match locate_power_shell() {
        Err(fault) => ensure!(
            matches!(fault.cause, SystemLocationCause::DirectoryUnusable),
            "a non-Windows host should have no usable Windows system directory"
        ),
        Ok(path) => {
            anyhow::bail!("a non-Windows host should have no Windows system directory, got {path}")
        }
    }
    Ok(())
}

/// Bind the production locator's real Windows PowerShell on Windows.
#[cfg(windows)]
#[test]
fn the_production_locator_binds_the_system_powershell() -> Result<()> {
    let path = locate_power_shell()
        .map_err(|fault| anyhow::anyhow!("the host should locate Windows PowerShell: {fault:?}"))?;
    ensure!(
        path.is_absolute(),
        "the trusted locator should return an absolute path"
    );
    Ok(())
}

/// Report an executable file as executable.
#[rstest]
fn a_regular_executable_is_reported_executable(
    #[from(root)] root_res: Result<TempRoot>,
) -> Result<()> {
    let root = root_res?;
    let executable = Utf8PathBuf::try_from(write_exec(root.path().as_std_path(), "tool")?)
        .context("the executable path should be UTF-8")?;
    ensure!(
        inspect(&executable)? == Inspection::Executable,
        "an executable file should be reported executable"
    );
    Ok(())
}

/// Report a directory as unusable rather than missing.
#[rstest]
fn a_directory_is_reported_unusable(#[from(root)] root_res: Result<TempRoot>) -> Result<()> {
    let root = root_res?;
    let directory = root.path().join("bin");
    test_fs::create_dir_all(directory.as_std_path()).context("create directory")?;
    ensure!(
        inspect(&directory)? == Inspection::Unusable(UnusableReason::NotRegularOrExecutable),
        "a directory should be unusable"
    );
    Ok(())
}

/// Report a plain file as unusable on hosts with an execute bit.
#[cfg(unix)]
#[rstest]
fn a_plain_file_is_reported_unusable(#[from(root)] root_res: Result<TempRoot>) -> Result<()> {
    let root = root_res?;
    let plain = root.path().join("plain");
    test_fs::write(plain.as_std_path(), b"not executable").context("write plain file")?;
    ensure!(
        inspect(&plain)? == Inspection::Unusable(UnusableReason::NotRegularOrExecutable),
        "a file without an execute bit should be unusable"
    );
    Ok(())
}

/// Follow a symbolic link to an executable.
#[cfg(unix)]
#[rstest]
fn a_symbolic_link_to_an_executable_is_reported_executable(
    #[from(root)] root_res: Result<TempRoot>,
) -> Result<()> {
    let root = root_res?;
    write_exec(root.path().as_std_path(), "tool")?;
    let link = root.path().join("link");
    test_fs::symlink(root.path().join("tool"), &link).context("create symlink")?;
    ensure!(
        inspect(&link)? == Inspection::Executable,
        "a symbolic link to an executable should be executable"
    );
    Ok(())
}

/// Report a dangling symbolic link as missing.
#[cfg(unix)]
#[rstest]
fn a_dangling_symbolic_link_is_reported_missing(
    #[from(root)] root_res: Result<TempRoot>,
) -> Result<()> {
    let root = root_res?;
    let link = root.path().join("dangling");
    test_fs::symlink(root.path().join("absent"), &link).context("create symlink")?;
    ensure!(
        inspect(&link)? == Inspection::Missing,
        "a dangling link should be missing"
    );
    Ok(())
}

/// Report a path below a regular file as missing, not as a fault.
#[cfg(unix)]
#[rstest]
fn a_path_below_a_file_is_reported_missing(#[from(root)] root_res: Result<TempRoot>) -> Result<()> {
    let root = root_res?;
    let file = root.path().join("file");
    test_fs::write(file.as_std_path(), b"contents").context("write file")?;
    ensure!(
        inspect(&file.join("child"))? == Inspection::Missing,
        "a path below a file should be missing"
    );
    Ok(())
}

/// Report an unreadable directory's candidate as unusable.
#[cfg(unix)]
#[rstest]
fn an_unreadable_directory_candidate_is_unusable(
    #[from(root)] root_res: Result<TempRoot>,
) -> Result<()> {
    let root = root_res?;
    #[cfg(target_os = "linux")]
    if running_as_root() {
        return Ok(());
    }
    let locked = root.path().join("locked");
    test_fs::create_dir_all(locked.as_std_path()).context("create directory")?;
    test_fs::set_mode(locked.as_std_path(), 0o000).context("remove permissions")?;
    let candidate = locked.join("tool");
    let result = inspect(&candidate);
    test_fs::set_mode(locked.as_std_path(), 0o755).context("restore permissions")?;
    ensure!(
        result? == Inspection::Unusable(UnusableReason::PermissionDenied),
        "an unreachable candidate should be unusable"
    );
    Ok(())
}

/// Report the fixed `/bin/sh` as executable on Unix-like hosts.
#[cfg(unix)]
#[test]
fn bin_sh_is_executable() -> Result<()> {
    ensure!(
        inspect(Utf8Path::new("/bin/sh"))? == Inspection::Executable,
        "/bin/sh should be executable"
    );
    Ok(())
}

/// A fixture system directory provider.
struct FixedSystemDirectory(Option<PathBuf>);

impl SystemDirectory for FixedSystemDirectory {
    fn system_directory(&self) -> Option<PathBuf> {
        self.0.clone()
    }
}

/// Build a system directory containing the Windows PowerShell engine file.
fn system_directory_with_engine(regular: bool) -> Result<(TempRoot, PathBuf)> {
    let root = TempRoot::new()?;
    let engine = root.path().join("WindowsPowerShell/v1.0");
    test_fs::create_dir_all(engine.as_std_path()).context("create engine directory")?;
    if regular {
        test_fs::write(engine.join("powershell.exe").as_std_path(), b"stub")
            .context("write powershell stub")?;
    }
    let provider = PathBuf::from(root.path().as_std_path());
    Ok((root, provider))
}

/// Locate the engine file from a fixture system directory.
#[test]
fn a_regular_engine_file_is_located() -> Result<()> {
    let (_root, provider) = system_directory_with_engine(true)?;
    let located = locate_power_shell_with(&FixedSystemDirectory(Some(provider.clone())))
        .map_err(|fault| anyhow::anyhow!("the fixture engine should be located: {fault:?}"))?;
    ensure!(
        located.as_std_path().starts_with(&provider),
        "the located path should sit beneath the fixture system directory"
    );
    Ok(())
}

/// Report a missing engine file as the domain's `Missing` cause.
#[test]
fn a_missing_engine_file_reports_missing() -> Result<()> {
    let (_root, provider) = system_directory_with_engine(false)?;
    match locate_power_shell_with(&FixedSystemDirectory(Some(provider))) {
        Ok(path) => anyhow::bail!("the locator should have failed, got {path}"),
        Err(fault) => {
            ensure!(
                matches!(fault.cause, SystemLocationCause::Missing),
                "the locator should report a missing engine file"
            );
            ensure!(
                fault.expected.is_some(),
                "the fault should name the expected path"
            );
        }
    }
    Ok(())
}

/// Report an absent system directory as unusable.
#[test]
fn an_absent_system_directory_is_unusable() -> Result<()> {
    match locate_power_shell_with(&FixedSystemDirectory(None)) {
        Ok(path) => anyhow::bail!("the locator should have failed, got {path}"),
        Err(fault) => ensure!(
            matches!(fault.cause, SystemLocationCause::DirectoryUnusable),
            "an absent system directory should be unusable"
        ),
    }
    Ok(())
}

/// Report a relative system directory as unusable.
#[test]
fn a_relative_system_directory_is_unusable() -> Result<()> {
    match locate_power_shell_with(&FixedSystemDirectory(Some(PathBuf::from("relative")))) {
        Ok(path) => anyhow::bail!("the locator should have failed, got {path}"),
        Err(fault) => ensure!(
            matches!(fault.cause, SystemLocationCause::DirectoryUnusable),
            "a relative system directory should be unusable"
        ),
    }
    Ok(())
}
