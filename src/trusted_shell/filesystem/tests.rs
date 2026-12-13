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
#[cfg(windows)]
use mockable::{DefaultEnv, Env};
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

/// The staged entry kind a classification case uses.
#[derive(Clone, Copy, Debug)]
enum Entry {
    /// A regular executable file.
    Executable,
    /// A directory.
    Directory,
    /// A plain file without an execute bit.
    PlainFile,
    /// A symbolic link to an executable.
    SymlinkToExecutable,
    /// A symbolic link whose target is absent.
    DanglingSymlink,
    /// A path beneath a regular file.
    BelowFile,
}

impl Entry {
    /// Stage this entry beneath `root` and return the path to inspect.
    fn stage(self, root: &Utf8Path) -> Result<Utf8PathBuf> {
        match self {
            Self::Executable => Utf8PathBuf::try_from(write_exec(root.as_std_path(), "tool")?)
                .context("the executable path should be UTF-8"),
            Self::Directory => {
                let directory = root.join("bin");
                test_fs::create_dir_all(directory.as_std_path()).context("create directory")?;
                Ok(directory)
            }
            Self::PlainFile => {
                let plain = root.join("plain");
                test_fs::write(plain.as_std_path(), b"not executable")
                    .context("write plain file")?;
                Ok(plain)
            }
            Self::SymlinkToExecutable => stage_link_to_executable(root),
            Self::DanglingSymlink => stage_dangling_link(root),
            Self::BelowFile => {
                let file = root.join("file");
                test_fs::write(file.as_std_path(), b"contents").context("write file")?;
                Ok(file.join("child"))
            }
        }
    }

    /// Whether staging this entry needs a Unix-only filesystem feature.
    const fn is_unix_only(self) -> bool {
        matches!(
            self,
            Self::PlainFile | Self::SymlinkToExecutable | Self::DanglingSymlink | Self::BelowFile
        )
    }

    /// The classification this entry must produce.
    const fn expected(self) -> Inspection {
        match self {
            Self::Executable | Self::SymlinkToExecutable => Inspection::Executable,
            Self::DanglingSymlink | Self::BelowFile => Inspection::Missing,
            Self::Directory | Self::PlainFile => {
                Inspection::Unusable(UnusableReason::NotRegularOrExecutable)
            }
        }
    }
}

/// Stage a symbolic link to an executable beneath `root`.
#[cfg(unix)]
fn stage_link_to_executable(root: &Utf8Path) -> Result<Utf8PathBuf> {
    write_exec(root.as_std_path(), "tool")?;
    let link = root.join("link");
    test_fs::symlink(root.join("tool"), &link).context("create symlink")?;
    Ok(link)
}

/// Symbolic-link staging is Unix-only; the case is skipped on other hosts.
#[cfg(not(unix))]
fn stage_link_to_executable(_root: &Utf8Path) -> Result<Utf8PathBuf> {
    anyhow::bail!("symbolic-link staging is Unix-only")
}

/// Stage a dangling symbolic link beneath `root`.
#[cfg(unix)]
fn stage_dangling_link(root: &Utf8Path) -> Result<Utf8PathBuf> {
    let link = root.join("dangling");
    test_fs::symlink(root.join("absent"), &link).context("create symlink")?;
    Ok(link)
}

/// Symbolic-link staging is Unix-only; the case is skipped on other hosts.
#[cfg(not(unix))]
fn stage_dangling_link(_root: &Utf8Path) -> Result<Utf8PathBuf> {
    anyhow::bail!("symbolic-link staging is Unix-only")
}

/// Classify each staged entry through the production inspection.
#[rstest]
#[case(Entry::Executable)]
#[case(Entry::Directory)]
#[case(Entry::PlainFile)]
#[case(Entry::SymlinkToExecutable)]
#[case(Entry::DanglingSymlink)]
#[case(Entry::BelowFile)]
fn a_staged_entry_is_classified(
    #[from(root)] root_res: Result<TempRoot>,
    #[case] entry: Entry,
) -> Result<()> {
    let root = root_res?;
    // Staging the Unix-only kinds needs an execute bit or a symbolic link,
    // which the original compile-time gate supplied instead.
    if cfg!(not(unix)) && entry.is_unix_only() {
        return Ok(());
    }
    let path = entry.stage(root.path())?;
    ensure!(
        inspect(&path)? == entry.expected(),
        "{entry:?} should classify as {:?}",
        entry.expected()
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

/// Inspect the PowerShell App Execution Alias when this host has one.
///
/// GitHub's Windows runner installs PowerShell 7 from an MSI, so no alias is
/// expected there; the test reports the skip and returns. The alias directory
/// comes from the host's own environment snapshot, which the test reads as a
/// capability probe rather than as resolver behaviour.
#[cfg(windows)]
#[test]
fn an_app_execution_alias_is_reported_executable() -> Result<()> {
    let env = DefaultEnv;
    let Some(alias) = power_shell_alias(&env) else {
        tracing::info!("skipping: this host has no PowerShell App Execution Alias");
        return Ok(());
    };
    ensure!(
        inspect(&alias)? == Inspection::Executable,
        "an App Execution Alias should be reported executable"
    );
    Ok(())
}

/// Locate `pwsh.exe` in the per-user App Execution Alias directory.
#[cfg(windows)]
fn power_shell_alias(env: &impl Env) -> Option<Utf8PathBuf> {
    let base = env.os_string("LOCALAPPDATA")?;
    let alias = Utf8PathBuf::from_path_buf(
        PathBuf::from(base)
            .join("Microsoft")
            .join("WindowsApps")
            .join("pwsh.exe"),
    )
    .ok()?;
    alias.as_std_path().is_file().then_some(alias)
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

/// Report an unusable system directory as unusable.
#[rstest]
#[case::absent(None)]
#[case::relative(Some("relative"))]
fn an_unusable_system_directory_is_reported(#[case] directory: Option<&str>) -> Result<()> {
    let provider = FixedSystemDirectory(directory.map(PathBuf::from));
    match locate_power_shell_with(&provider) {
        Ok(path) => anyhow::bail!("the locator should have failed, got {path}"),
        Err(fault) => ensure!(
            matches!(fault.cause, SystemLocationCause::DirectoryUnusable),
            "{directory:?} should be an unusable system directory"
        ),
    }
    Ok(())
}
