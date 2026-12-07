//! Capability-scoped file access for the characterization suite.
//!
//! The repository requires `cap_std` in place of `std::fs` so that every read
//! and write names a capability rather than an ambient path, and Whitaker
//! enforces it on test targets too. Every file operation in this crate goes
//! through the helpers here, so the policy has one place to change.

use std::path::Path;

use anyhow::{Context, Result};
use camino::Utf8Path;
use cap_std::{ambient_authority, fs_utf8::Dir};

/// Open the repository root as a capability-scoped directory.
///
/// # Errors
///
/// Returns an error when the directory cannot be opened.
pub fn repo_root() -> Result<Dir> {
    let root = Utf8Path::new(env!("CARGO_MANIFEST_DIR"));
    Dir::open_ambient_dir(root, ambient_authority())
        .with_context(|| format!("open repository root {root}"))
}

/// Read one repository-relative file as UTF-8.
///
/// # Errors
///
/// Returns an error when the file cannot be read.
pub fn read_repo_file(path: &str) -> Result<String> {
    repo_root()?
        .read_to_string(path)
        .with_context(|| format!("read {path}"))
}

/// Open an existing directory as a capability-scoped handle.
///
/// # Errors
///
/// Returns an error when the directory cannot be opened.
pub fn open_dir(path: &Path) -> Result<Dir> {
    let utf8 = Utf8Path::from_path(path)
        .with_context(|| format!("directory {} is not UTF-8", path.display()))?;
    Dir::open_ambient_dir(utf8, ambient_authority())
        .with_context(|| format!("open directory {utf8}"))
}

/// Write one file into a capability-scoped directory.
///
/// # Errors
///
/// Returns an error when the file cannot be written.
pub fn write_file(dir: &Dir, name: &str, contents: &str) -> Result<()> {
    dir.write(name, contents)
        .with_context(|| format!("write {name}"))
}
