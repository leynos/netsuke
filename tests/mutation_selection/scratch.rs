//! Disposable copies of the working tree for counterfactual observations.
//!
//! The counterfactual needs a tree in which the exclusion attributes are
//! absent, without touching the working tree. Each copy is made from the files
//! Git reports as tracked or as untracked and not ignored, read from the working
//! tree rather than from `HEAD`, and carrying no build output. The untracked
//! half matters before a new module is committed: without it the copy would
//! reference a module the copy does not contain. `--list` compiles nothing, so a
//! copy pays for metadata only; the Cargo package cache is the caller's shared
//! one.

use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
    process::Command,
};

use anyhow::{Context, Result, ensure};
use tempfile::TempDir;

/// A disposable copy of the working tree, removed on drop.
pub struct Scratch {
    /// Owns the directory; the copy is deleted when this drops.
    _temp: TempDir,
    /// The copy's root.
    root: PathBuf,
}

impl Scratch {
    /// Copy the working tree's files into a fresh temporary directory.
    ///
    /// # Errors
    ///
    /// Returns an error when Git cannot list the files, when a file cannot be
    /// read or written, or when a path would escape the copy's root.
    pub fn copy_of(repo: &Path) -> Result<Self> {
        let temp = tempfile::tempdir().context("create a scratch directory")?;
        let root = temp.path().to_path_buf();
        let destination = super::files::open(&root)?;
        for relative in working_files(repo)? {
            ensure!(
                !relative.starts_with('/') && !relative.contains(".."),
                "refusing to copy suspicious path {relative}"
            );
            // `git ls-files` reports index entries, which outlive a file
            // deleted from the working tree. Such a file is simply absent from
            // the copy, as it is from the tree the lane would mutate.
            if !super::files::is_file(repo, &relative)? {
                continue;
            }
            super::files::copy_into(repo, &relative, &destination)?;
        }
        Ok(Self { _temp: temp, root })
    }

    /// The copy's root, for callers that need a capability or a command directory.
    #[must_use]
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Run `body` with `files` restored to their original text afterwards.
    ///
    /// One copy serves both compiler probes, so the second probe must start
    /// from the working tree's text rather than the first probe's poison. The
    /// restore runs even when `body` fails. A restore failure is reported too:
    /// silently leaving a poison behind would corrupt the second probe.
    ///
    /// # Errors
    ///
    /// Returns an error when a file cannot be read or written, or when `body`
    /// fails.
    pub fn with_files_restored<T>(
        &self,
        files: &[String],
        body: impl FnOnce(&Path) -> Result<T>,
    ) -> Result<T> {
        let originals: Vec<(String, String)> = files
            .iter()
            .map(|file| Ok((file.clone(), super::files::read(&self.root, file)?)))
            .collect::<Result<_>>()?;
        let outcome = body(&self.root);
        for (file, original) in &originals {
            super::files::write(&self.root, file, original)?;
        }
        outcome
    }

    /// Rewrite `relative`, run `body`, then restore the original text.
    ///
    /// One copy serves every scenario, so the scenarios must not leak into one
    /// another. The restore runs even when `body` fails, because a scenario
    /// that panicked would otherwise leave its edit in place for the next one —
    /// the same hazard the Kani patch sweep guards against.
    ///
    /// # Errors
    ///
    /// Returns an error when the file cannot be read or written, when `edit`
    /// reports one, or when `body` fails. A restore failure is reported too:
    /// silently leaving an edit behind would corrupt every later scenario.
    pub fn with_edit<T>(
        &self,
        relative: &str,
        edit: impl FnOnce(&str) -> Result<String>,
        body: impl FnOnce(&Path) -> Result<T>,
    ) -> Result<T> {
        let original = super::files::read(&self.root, relative)?;
        let edited = edit(&original)?;
        ensure!(edited != original, "the scenario edit changed nothing");
        super::files::write(&self.root, relative, &edited)?;
        let outcome = body(&self.root);
        super::files::write(&self.root, relative, &original)?;
        outcome
    }
}

/// The working tree's tracked and untracked-but-not-ignored files.
fn working_files(repo: &Path) -> Result<Vec<String>> {
    let tracked = ls_files(repo, &["--cached"])?;
    let untracked = ls_files(repo, &["--others", "--exclude-standard"])?;
    let files: BTreeSet<String> = tracked.into_iter().chain(untracked).collect();
    Ok(files.into_iter().collect())
}

/// List the files Git reports for one `ls-files` selection.
fn ls_files(repo: &Path, selection: &[&str]) -> Result<Vec<String>> {
    let output = Command::new("git")
        .arg("ls-files")
        .args(selection)
        .arg("-z")
        .current_dir(repo)
        .output()
        .context("list files with `git ls-files`")?;
    ensure!(
        output.status.success(),
        "`git ls-files` failed: {}",
        String::from_utf8_lossy(&output.stderr).trim()
    );
    let text = String::from_utf8(output.stdout).context("git ls-files emitted non-UTF-8 paths")?;
    Ok(text
        .split('\0')
        .filter(|path| !path.is_empty())
        .map(str::to_owned)
        .collect())
}
