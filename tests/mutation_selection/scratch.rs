//! Disposable copies of the tracked tree for counterfactual observations.
//!
//! The counterfactual needs a tree in which the exclusion attributes are
//! absent, without touching the working tree. Each copy is made from
//! `git ls-files`, so it reflects the working tree rather than `HEAD` and
//! carries no build output. `--list` compiles nothing, so a copy pays for
//! metadata only; the Cargo package cache is the caller's shared one.

use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result, ensure};
use tempfile::TempDir;

/// A disposable copy of the tracked tree, removed on drop.
pub struct Scratch {
    /// Owns the directory; the copy is deleted when this drops.
    _temp: TempDir,
    /// The copy's root.
    root: PathBuf,
}

impl Scratch {
    /// Copy every tracked file of `repo` into a fresh temporary directory.
    ///
    /// # Errors
    ///
    /// Returns an error when Git cannot list the tracked files, when a file
    /// cannot be read or written, or when the copy would escape its root.
    pub fn copy_of(repo: &Path) -> Result<Self> {
        let temp = tempfile::tempdir().context("create a scratch directory")?;
        let root = temp.path().to_path_buf();
        let destination = super::files::open(&root)?;
        for relative in tracked_files(repo)? {
            ensure!(
                !relative.starts_with('/') && !relative.contains(".."),
                "refusing to copy suspicious tracked path {relative}"
            );
            // `git ls-files` reports index entries, which outlive a file
            // deleted from the working tree. Such a file is simply absent from
            // the copy, as it is from the tree the lane would mutate.
            if !repo.join(&relative).is_file() {
                continue;
            }
            super::files::copy_into(repo, &relative, &destination)?;
        }
        Ok(Self { _temp: temp, root })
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

/// The repository's tracked files, relative to `repo`.
fn tracked_files(repo: &Path) -> Result<Vec<String>> {
    let output = Command::new("git")
        .args(["ls-files", "-z"])
        .current_dir(repo)
        .output()
        .context("list tracked files with `git ls-files`")?;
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
