//! Path resolution helpers for the runner module.
//!
//! Centralises manifest, output, and working-directory logic so the main
//! runner module stays focused on command dispatch.

use crate::cli::Cli;
use crate::localization::{self, keys};
use crate::status::{PipelineStage, StatusReporter, report_pipeline_stage};
use crate::terminal_text::terminal_safe;
use anyhow::{Context, Result, anyhow};
use camino::{Utf8Path, Utf8PathBuf};
use cap_std::{ambient_authority, fs_utf8::Dir};
use std::borrow::Cow;
use std::io::{self, ErrorKind};
use std::path::Path;

use super::RunnerError;

/// Determine the manifest path respecting the CLI's directory option.
///
/// # Errors
/// Returns an error when the resulting manifest path has no file name.
///
/// # Examples
/// ```ignore
/// use crate::cli::Cli;
/// use crate::runner::resolve_manifest_path;
/// let cli = Cli::default();
/// let path = resolve_manifest_path(&cli).expect("valid manifest path");
/// assert!(path.as_str().ends_with("Netsukefile"));
/// ```
pub(super) fn resolve_manifest_path(cli: &Cli) -> Result<Utf8PathBuf> {
    let resolved = cli
        .directory
        .as_ref()
        .map_or_else(|| cli.file.clone(), |dir| dir.join(&cli.file));
    if resolved.file_name().is_none() {
        return Err(anyhow!(
            "{}",
            localization::message(keys::RUNNER_MANIFEST_PATH_MISSING_NAME)
                .with_arg("path", terminal_safe(resolved.as_str()))
        ));
    }
    Ok(resolved)
}

/// Resolve an output path relative to the CLI working directory.
///
/// The Netsuke `-C/--directory` option behaves like a working directory change
/// for any filesystem paths supplied on the command line. When `path` is
/// relative and a directory has been configured, the returned path is
/// `directory/path`.
#[must_use]
pub(super) fn resolve_output_path<'a>(cli: &Cli, path: &'a Path) -> Cow<'a, Path> {
    if path.is_relative() {
        cli.directory.as_ref().map_or(Cow::Borrowed(path), |dir| {
            Cow::Owned(dir.as_std_path().join(path))
        })
    } else {
        Cow::Borrowed(path)
    }
}

/// Return the working directory `-C/--directory` selects.
///
/// `-C/--directory` behaves like a working directory change for the child
/// process, so every command that inspects or clears generated build state
/// resolves paths against this directory rather than the caller's process
/// working directory. An unset option keeps the process working directory.
pub(super) fn selected_directory(cli: &Cli) -> Utf8PathBuf {
    cli.directory
        .clone()
        .unwrap_or_else(|| Utf8PathBuf::from("."))
}

/// Canonicalize and open one working directory.
///
/// Every command that judges or writes generated state goes through this
/// opener, so publication, the reservation refusal, and the reset all act on
/// the same canonical directory rather than on their own reading of the
/// selected path.
///
/// # Errors
///
/// Returns an error when the directory does not exist, cannot be read,
/// resolves to a path that is not valid UTF-8, or cannot be opened.
pub(super) fn open_directory(root: &Utf8Path) -> Result<(Utf8PathBuf, Dir)> {
    let canonical = root
        .canonicalize_utf8()
        .with_context(|| open_context(root))?;
    let dir = Dir::open_ambient_dir(&canonical, ambient_authority())
        .with_context(|| open_context(root))?;
    Ok((canonical, dir))
}

/// Build the context for a directory that cannot be resolved or opened.
fn open_context(path: &Utf8Path) -> localization::LocalizedMessage {
    localization::message(keys::RUNNER_IO_OPEN_AMBIENT_DIR).with_arg("path", path.as_str())
}

/// Verify the selected manifest exists, reporting `PipelineStage::ManifestIngestion`
/// when the manifest is not found.
///
/// # Errors
///
/// Returns an error when the manifest cannot be read or does not exist; the
/// ingestion stage is reported only for a not-found manifest.
pub(super) fn ensure_manifest_exists_or_error(
    cli: &Cli,
    reporter: &dyn StatusReporter,
    manifest_path: &Utf8PathBuf,
) -> Result<()> {
    let result = ensure_manifest_exists(cli, manifest_path);
    if result
        .as_ref()
        .err()
        .and_then(|error| error.downcast_ref::<RunnerError>())
        .is_some_and(|error| matches!(error, RunnerError::ManifestNotFound { .. }))
    {
        report_pipeline_stage(reporter, PipelineStage::ManifestIngestion, None);
    }
    result
}

/// Verify the selected manifest exists without emitting command status.
///
/// Commands that need to separate a pure manifest query from status reporting
/// reuse this check, while the normal build path retains its ingestion report.
pub(super) fn ensure_manifest_exists(cli: &Cli, manifest_path: &Utf8PathBuf) -> Result<()> {
    match manifest_metadata(manifest_path) {
        Ok(()) => return Ok(()),
        Err(error) if error.kind() != ErrorKind::NotFound => {
            return Err(error).with_context(|| {
                format!(
                    "inspect manifest metadata at {}",
                    terminal_safe(manifest_path.as_str())
                )
            });
        }
        Err(_) => {}
    }

    // `resolve_manifest_path()` validates that `file_name()` is Some.
    let manifest_name = manifest_path
        .file_name()
        .ok_or_else(|| {
            anyhow!(
                "{}",
                localization::message(keys::RUNNER_MANIFEST_PATH_MISSING_NAME)
                    .with_arg("path", terminal_safe(manifest_path.as_str()))
            )
        })?
        .to_owned();
    let directory = if cli.directory.is_some() {
        let parent = manifest_path
            .parent()
            .map_or_else(|| manifest_path.as_str(), camino::Utf8Path::as_str);
        localization::message(keys::RUNNER_MANIFEST_DIRECTORY)
            .with_arg("directory", terminal_safe(parent))
            .to_string()
    } else {
        localization::message(keys::RUNNER_MANIFEST_CURRENT_DIRECTORY).to_string()
    };
    let message = localization::message(keys::RUNNER_MANIFEST_NOT_FOUND)
        .with_arg("manifest_name", terminal_safe(&manifest_name))
        .with_arg("directory", &directory);
    Err(RunnerError::ManifestNotFound {
        manifest_name,
        directory,
        path: manifest_path.to_path_buf().into_std_path_buf(),
        message,
        help: localization::message(keys::RUNNER_MANIFEST_NOT_FOUND_HELP),
    }
    .into())
}

/// Inspect the selected manifest through a capability-scoped directory handle.
///
/// The explicit metadata result preserves permission and other I/O failures;
/// callers may map only a genuine missing path to the user-facing diagnostic.
fn manifest_metadata(manifest_path: &Utf8Path) -> io::Result<()> {
    let parent = manifest_path
        .parent()
        .filter(|path| !path.as_str().is_empty())
        .unwrap_or_else(|| Utf8Path::new("."));
    let directory = Dir::open_ambient_dir(parent, ambient_authority())?;
    let name = manifest_path.file_name().ok_or_else(|| {
        io::Error::new(
            ErrorKind::InvalidInput,
            format!(
                "manifest path {} has no file name",
                terminal_safe(manifest_path.as_str())
            ),
        )
    })?;
    directory.metadata(Utf8Path::new(name))?;
    Ok(())
}

#[cfg(all(test, unix))]
mod tests {
    //! Verify that every manifest path diagnostic escapes the path it shows,
    //! and that presentation leaves the path used for lookups intact.
    use super::*;
    use rstest::rstest;

    /// Check that an error shows the directory name escaped and never raw.
    fn ensure_escaped(error: &impl ToString) -> Result<()> {
        let shown = error.to_string();
        anyhow::ensure!(
            shown.contains(r"line\nbreak"),
            "show the newline escaped in {shown:?}"
        );
        anyhow::ensure!(
            !shown.contains("line\nbreak"),
            "a raw newline reached {shown:?}"
        );
        Ok(())
    }

    #[test]
    fn manifest_metadata_failure_escapes_only_the_display_path() -> Result<()> {
        let workspace = tempfile::tempdir()?;
        let blocker = workspace.path().join("line\nbreak");
        test_support::fs::write(&blocker, "")?;
        let path = Utf8PathBuf::try_from(blocker.join("file"))?;
        let error = ensure_manifest_exists(&Cli::default(), &path)
            .expect_err("a file cannot act as the manifest directory");
        anyhow::ensure!(
            error.downcast_ref::<io::Error>().map(io::Error::kind)
                == Some(ErrorKind::NotADirectory),
            "metadata must inspect the literal path"
        );
        ensure_escaped(&error)
    }

    /// Check that both missing-name messages escape the path they show.
    ///
    /// A path ending in `..` has no file name. Resolution rejects it first;
    /// the existence check keeps its own refusal for a directory that is
    /// missing, so both messages need the escaping.
    #[rstest]
    #[case::resolution(|cli: &Cli| resolve_manifest_path(cli).map(drop))]
    #[case::existence(|cli: &Cli| ensure_manifest_exists(cli, &cli.file))]
    fn missing_file_name_escapes_the_display_path(
        #[case] check: fn(&Cli) -> Result<()>,
    ) -> Result<()> {
        let cli = Cli {
            file: Utf8PathBuf::from("line\nbreak/.."),
            ..Cli::default()
        };
        let error = check(&cli).expect_err("a path ending in `..` has no file name");
        anyhow::ensure!(
            error.downcast_ref::<io::Error>().is_none(),
            "the refusal must be the missing-name message, not {error:?}"
        );
        ensure_escaped(&error)
    }

    /// Check that the metadata lookup escapes a path without a file name.
    ///
    /// The lookup reaches its own missing-name refusal only when the parent
    /// directory opens, so the directory must exist here.
    #[test]
    fn metadata_without_a_file_name_escapes_the_display_path() -> Result<()> {
        let workspace = tempfile::tempdir()?;
        let parent = workspace.path().join("line\nbreak");
        test_support::fs::create_dir(&parent)?;
        let path = Utf8PathBuf::try_from(parent.join(".."))?;
        let error = manifest_metadata(&path).expect_err("the path has no file name");
        anyhow::ensure!(
            error.kind() == ErrorKind::InvalidInput,
            "expected the missing-name refusal, not {error:?}"
        );
        ensure_escaped(&error)
    }

    /// Check that a missing manifest's name and directory are shown escaped.
    ///
    /// The error itself keeps the literal name and path for callers that
    /// inspect them.
    #[test]
    fn manifest_not_found_escapes_the_name_and_directory() -> Result<()> {
        let cli = Cli {
            directory: Some(Utf8PathBuf::from("line\nbreak")),
            ..Cli::default()
        };
        let path = Utf8PathBuf::from("line\nbreak/miss\ting");
        let error = ensure_manifest_exists(&cli, &path).expect_err("the manifest does not exist");
        ensure_escaped(&error)?;
        let shown = error.to_string();
        anyhow::ensure!(
            shown.contains(r"miss\ting") && !shown.contains('\t'),
            "show the tab escaped in {shown:?}"
        );
        let Some(RunnerError::ManifestNotFound {
            manifest_name,
            path: literal,
            ..
        }) = error.downcast_ref::<RunnerError>()
        else {
            anyhow::bail!("expected a missing manifest, not {error:?}");
        };
        anyhow::ensure!(manifest_name == "miss\ting", "keep the literal name");
        anyhow::ensure!(literal == path.as_std_path(), "keep the literal path");
        Ok(())
    }
}
