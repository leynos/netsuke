//! Real-filesystem tests for the executable probe extracted from `which`.
//!
//! [`probe_executable`] keeps every I/O error, so the trusted shell resolver can
//! tell an absent candidate from one it may not reach. [`is_executable`] keeps
//! the `which` contract on top of it: absence is `false`, and every other error
//! is retained.

#[cfg(unix)]
use super::super::resolve_error::ResolveError;
use super::{is_executable, probe_executable};
use anyhow::{Context, Result, anyhow, bail, ensure};
use camino::{Utf8Path, Utf8PathBuf};
use rstest::{fixture, rstest};
use std::io;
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
            .map_err(|path| anyhow!("utf8 path required, got {path:?}"))?;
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

/// Report an executable file as executable.
#[rstest]
fn an_executable_file_is_reported_executable(
    #[from(root)] root_res: Result<TempRoot>,
) -> Result<()> {
    let root = root_res?;
    let executable = Utf8PathBuf::try_from(write_exec(root.path().as_std_path(), "tool")?)
        .context("the executable path should be UTF-8")?;
    ensure!(
        probe_executable(&executable)?,
        "an executable file should be reported executable"
    );
    Ok(())
}

/// Report a directory as not executable, without an error.
#[rstest]
fn a_directory_is_reported_not_executable(#[from(root)] root_res: Result<TempRoot>) -> Result<()> {
    let root = root_res?;
    let directory = root.path().join("bin");
    test_fs::create_dir_all(directory.as_std_path()).context("create directory")?;
    ensure!(
        !probe_executable(&directory)?,
        "a directory is not an executable file"
    );
    Ok(())
}

/// Report a plain file as not executable on hosts with an execute bit.
#[cfg(unix)]
#[rstest]
fn a_plain_file_is_reported_not_executable(#[from(root)] root_res: Result<TempRoot>) -> Result<()> {
    let root = root_res?;
    let plain = root.path().join("plain");
    test_fs::write(plain.as_std_path(), b"not executable").context("write plain file")?;
    ensure!(
        !probe_executable(&plain)?,
        "a file without an execute bit is not executable"
    );
    Ok(())
}

/// Keep a missing path's error rather than reducing it to absence.
#[rstest]
fn a_missing_path_keeps_not_found(#[from(root)] root_res: Result<TempRoot>) -> Result<()> {
    let root = root_res?;
    let missing = root.path().join("absent");
    match probe_executable(&missing) {
        Ok(found) => bail!("an absent path should be an error, got {found}"),
        Err(error) => ensure!(
            error.kind() == io::ErrorKind::NotFound,
            "the probe should retain the not-found error, got {error:?}"
        ),
    }
    Ok(())
}

/// Keep a path-below-a-file's error rather than reporting absence.
#[cfg(unix)]
#[rstest]
fn a_path_below_a_file_keeps_not_a_directory(
    #[from(root)] root_res: Result<TempRoot>,
) -> Result<()> {
    let root = root_res?;
    let file = root.path().join("file");
    test_fs::write(file.as_std_path(), b"contents").context("write file")?;
    let below = file.join("child");
    match probe_executable(&below) {
        Ok(found) => bail!("a path below a file should be an error, got {found}"),
        Err(error) => ensure!(
            error.kind() == io::ErrorKind::NotADirectory,
            "the probe should retain the not-a-directory error, got {error:?}"
        ),
    }
    Ok(())
}

/// Keep the `which` contract: absence is `false`, a directory is `false`.
#[rstest]
fn is_executable_reduces_absence_to_false(#[from(root)] root_res: Result<TempRoot>) -> Result<()> {
    let root = root_res?;
    let missing = root.path().join("absent");
    ensure!(!is_executable(&missing)?, "absence stays false for which");
    let directory = root.path().join("dir");
    test_fs::create_dir_all(directory.as_std_path()).context("create directory")?;
    ensure!(
        !is_executable(&directory)?,
        "a directory stays false for which"
    );
    Ok(())
}

/// Retain the `which` error for a path that cannot be inspected.
#[cfg(unix)]
#[rstest]
fn is_executable_retains_the_not_a_directory_error(
    #[from(root)] root_res: Result<TempRoot>,
) -> Result<()> {
    let root = root_res?;
    let file = root.path().join("file");
    test_fs::write(file.as_std_path(), b"contents").context("write file")?;
    let below = file.join("child");
    match is_executable(&below) {
        Err(ResolveError::IsExecutable { path, source }) => {
            ensure!(path == below, "the error should name the inspected path");
            ensure!(
                source.kind() == io::ErrorKind::NotADirectory,
                "the error should retain the inspection failure, got {source:?}"
            );
        }
        other => bail!("expected a retained inspection error, got {other:?}"),
    }
    Ok(())
}
