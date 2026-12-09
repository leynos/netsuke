//! Filesystem access for the contract, through a capability.
//!
//! Every read and write here goes through a [`Dir`] opened on a named root
//! rather than through `std::fs`. The repository's capability-filesystem policy
//! applies to tests as it does to production code: a path built by
//! concatenation can reach anywhere, while a capability cannot. It also keeps
//! the contract honest about what it touches — the repository, and one scratch
//! directory — rather than whatever the ambient process can see.

use std::{io, path::Path};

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

/// True when `relative` beneath `root` is a regular file.
///
/// # Errors
///
/// Returns an error when `root` cannot be opened or the entry cannot be
/// inspected for a reason other than being absent.
pub fn is_file(root: &Path, relative: &str) -> Result<bool> {
    match open(root)?.metadata(relative) {
        Ok(metadata) => Ok(metadata.is_file()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(error).with_context(|| format!("inspect {relative}")),
    }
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

/// Copy `relative` from `source_root` into `destination`, preserving its mode.
///
/// The bytes are read through one capability and written through another, so
/// neither side can follow a path out of its own root. The mode travels with
/// the bytes because the scratch tree is compiled: `.cargo/mold-linker` is
/// selected by `.cargo/config.toml` and must stay executable, or a build in the
/// copy fails for a reason that has nothing to do with the exclusion under
/// test. The copy's owner-write bit is forced on because the scratch tree is
/// rewritten regardless of the source's permissions.
///
/// # Errors
///
/// Returns an error when the source cannot be read or inspected, when its
/// parent directory cannot be created, or when the destination cannot be
/// written or given the source's permissions.
pub fn copy_into(source_root: &Path, relative: &str, destination: &Dir) -> Result<()> {
    let source = open(source_root)?;
    let bytes = source
        .read(relative)
        .with_context(|| format!("read {relative}"))?;
    let mut permissions = source
        .metadata(relative)
        .with_context(|| format!("inspect {relative}"))?
        .permissions();
    // The scratch tree is rewritten by the poisoner, its restore, and the
    // skip neutraliser, so a copy of a read-only source must still be
    // writable. The executable bits are what the copy has to preserve.
    permissions.set_readonly(false);
    if let Some(parent) = Utf8Path::new(relative).parent()
        && !parent.as_str().is_empty()
    {
        destination
            .create_dir_all(parent)
            .with_context(|| format!("create {parent}"))?;
    }
    destination
        .write(relative, bytes)
        .with_context(|| format!("write {relative} into the scratch tree"))?;
    destination
        .set_permissions(relative, permissions)
        .with_context(|| format!("preserve the mode of {relative}"))
}
