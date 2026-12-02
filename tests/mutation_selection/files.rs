//! Filesystem access for the contract, through a capability.
//!
//! Every read and write here goes through a [`Dir`] opened on a named root
//! rather than through `std::fs`. The repository's capability-filesystem policy
//! applies to tests as it does to production code: a path built by
//! concatenation can reach anywhere, while a capability cannot. It also keeps
//! the contract honest about what it touches — the repository, and one scratch
//! directory — rather than whatever the ambient process can see.

use std::path::Path;

use anyhow::{Context, Result};
use camino::Utf8Path;
use cap_std::{ambient_authority, fs_utf8::Dir};

/// Open `root` as a capability.
///
/// # Errors
///
/// Returns an error when `root` is not valid UTF-8 or cannot be opened.
pub fn open(root: &Path) -> Result<Dir> {
    let utf8 = Utf8Path::from_path(root)
        .with_context(|| format!("{} is not valid UTF-8", root.display()))?;
    Dir::open_ambient_dir(utf8, ambient_authority())
        .with_context(|| format!("open {}", root.display()))
}

/// Read a UTF-8 file beneath `root`.
///
/// # Errors
///
/// Returns an error when the file cannot be read.
pub fn read(root: &Path, relative: &str) -> Result<String> {
    open(root)?
        .read_to_string(relative)
        .with_context(|| format!("read {relative}"))
}

/// Write `contents` to `relative` beneath `root`.
///
/// # Errors
///
/// Returns an error when the file cannot be written.
pub fn write(root: &Path, relative: &str, contents: &str) -> Result<()> {
    open(root)?
        .write(relative, contents)
        .with_context(|| format!("write {relative}"))
}

/// Copy `relative` from `source_root` into `destination`.
///
/// The bytes are read through one capability and written through another, so
/// neither side can follow a path out of its own root.
///
/// # Errors
///
/// Returns an error when the source cannot be read, when its parent directory
/// cannot be created, or when the destination cannot be written.
pub fn copy_into(source_root: &Path, relative: &str, destination: &Dir) -> Result<()> {
    let bytes = open(source_root)?
        .read(relative)
        .with_context(|| format!("read {relative}"))?;
    if let Some(parent) = Utf8Path::new(relative).parent()
        && !parent.as_str().is_empty()
    {
        destination
            .create_dir_all(parent)
            .with_context(|| format!("create {parent}"))?;
    }
    destination
        .write(relative, bytes)
        .with_context(|| format!("write {relative} into the scratch tree"))
}
