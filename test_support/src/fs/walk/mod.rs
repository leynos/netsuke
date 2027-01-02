//! Directory-listing and entry-kind helpers for the ambient boundary.
//!
//! Tree snapshots need three readings the general helpers cannot give: the
//! directory entries themselves, an entry's kind *without* following a
//! symbolic link, and a link's target. They live in their own file so
//! [`super`] stays within the repository's size cap, and they go through
//! `std::fs` here rather than anywhere else, because they are a descendant of
//! the sanctioned `test_support::fs` exclusion.
//!
//! Scope and reuse policy: test fixtures and assertions only. A caller that
//! needs the contents of a file it just listed uses [`super::read`]; these
//! helpers report structure, not content, and never recurse by themselves. The
//! caller decides the walk order and the depth, so a snapshot can omit a
//! directory it is not allowed to enter without this module silently skipping
//! it.

use std::fs;
use std::io;
use std::path::PathBuf;

/// The kind of a directory entry as its own directory entry records it.
///
/// A symbolic link is [`Self::Symlink`] even when its target exists and is a
/// directory, because the entry that the directory listing returned is the
/// link. That is the distinction a tree snapshot needs: following the link
/// would report the target's kind and lose the fact that the workspace holds a
/// link at all.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryKind {
    /// A regular file.
    File,
    /// A directory.
    Directory,
    /// A symbolic link or, on Windows, a junction.
    Symlink,
    /// Anything else: a device node, socket, or FIFO.
    Other,
}

/// One directory entry as a tree walk sees it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DirEntry {
    /// The entry's name within its parent, not a full path.
    ///
    /// Named rather than pathed so a caller can join it onto whichever root it
    /// is walking; a full path would make two roots holding the same names
    /// indistinguishable until the caller stripped a prefix back off.
    pub name: String,
    /// The entry's kind, without following a symbolic link.
    pub kind: EntryKind,
}

/// Return the entries of `path`, sorted by name, without following links.
///
/// The sort makes a snapshot deterministic regardless of the order the host
/// filesystem returns entries in, which differs between filesystems and is not
/// stable across a directory's lifetime. A name that is not valid UTF-8 is
/// rejected rather than replaced lossily, so two distinct native names cannot
/// collapse into one snapshot key.
///
/// # Errors
///
/// Propagates the underlying directory-read or per-entry metadata failure, and
/// returns [`io::ErrorKind::InvalidData`] when an entry name is not valid UTF-8.
/// A missing directory is an error, not an empty listing, so a caller cannot
/// mistake a tree that never existed for one that stayed empty.
///
/// # Examples
///
/// ```
/// let dir = tempfile::tempdir().expect("create tempdir");
/// test_support::fs::write(dir.path().join("b.txt"), "b").expect("write b");
/// test_support::fs::write(dir.path().join("a.txt"), "a").expect("write a");
/// let names: Vec<_> = test_support::fs::walk::read_dir(dir.path())
///     .expect("list fixtures")
///     .into_iter()
///     .map(|entry| entry.name)
///     .collect();
/// assert_eq!(names, ["a.txt", "b.txt"]);
/// ```
pub fn read_dir(path: impl AsRef<std::path::Path>) -> io::Result<Vec<DirEntry>> {
    let mut entries = Vec::new();
    for entry in fs::read_dir(path)? {
        let walked = entry?;
        let kind = entry_kind(&walked)?;
        let name = walked.file_name().into_string().map_err(|raw_name| {
            let display_name = raw_name.to_string_lossy();
            io::Error::new(
                io::ErrorKind::InvalidData,
                format!("directory entry name {display_name} is not valid UTF-8"),
            )
        })?;
        entries.push(DirEntry { name, kind });
    }
    entries.sort_by(|left, right| left.name.cmp(&right.name));
    Ok(entries)
}

/// Read an entry's kind from the directory listing, falling back to a link-safe
/// metadata read when the listing does not know it.
///
/// Some filesystems leave the kind unset in a directory entry, and
/// `DirEntry::file_type` returns an error there rather than guessing. Falling
/// back to `symlink_metadata` reads the entry itself without following it, so
/// the fallback reports the same kind the listing would have.
fn entry_kind(entry: &fs::DirEntry) -> io::Result<EntryKind> {
    let file_type = match entry.file_type() {
        Ok(file_type) => file_type,
        Err(_) => fs::symlink_metadata(entry.path())?.file_type(),
    };
    Ok(kind_of(file_type))
}

/// Map a [`std::fs::FileType`] onto the snapshot's vocabulary.
fn kind_of(file_type: fs::FileType) -> EntryKind {
    if file_type.is_symlink() {
        EntryKind::Symlink
    } else if file_type.is_dir() {
        EntryKind::Directory
    } else if file_type.is_file() {
        EntryKind::File
    } else {
        EntryKind::Other
    }
}

/// Return the kind of `path` without following a symbolic link.
///
/// Unlike [`super::inspect_path`], which follows a link and so reports a
/// dangling link as absent, this reports the link entry itself. A snapshot
/// needs that: a run that replaced a file with a link to nowhere has changed
/// the tree, and a following probe would call the result "absent" exactly like
/// a run that deleted the file.
///
/// # Errors
///
/// Propagates the underlying metadata failure. A missing path is an error here
/// because the caller asked for the kind of an entry it expected to exist.
///
/// # Examples
///
/// ```
/// use test_support::fs::walk::{EntryKind, symlink_metadata_kind};
///
/// let dir = tempfile::tempdir().expect("create tempdir");
/// let file = dir.path().join("file");
/// test_support::fs::write(&file, "contents").expect("write file");
/// assert_eq!(
///     symlink_metadata_kind(&file).expect("kind of file"),
///     EntryKind::File
/// );
/// ```
pub fn symlink_metadata_kind(path: impl AsRef<std::path::Path>) -> io::Result<EntryKind> {
    Ok(kind_of(symlink_metadata(path)?.file_type()))
}

/// Return the metadata of `path` without following a symbolic link.
///
/// This is the link-safe metadata read the snapshot helpers build on, exposed
/// directly so a caller that needs timestamps, permissions or sizes of the
/// entry itself does not have to reach for `std::fs` outside the boundary.
///
/// # Errors
///
/// Propagates the underlying metadata failure, including a missing path.
///
/// # Examples
///
/// ```
/// let dir = tempfile::tempdir().expect("create tempdir");
/// let file = dir.path().join("file");
/// test_support::fs::write(&file, "contents").expect("write file");
/// assert!(
///     test_support::fs::walk::symlink_metadata(&file)
///         .expect("metadata")
///         .is_file()
/// );
/// ```
pub fn symlink_metadata(path: impl AsRef<std::path::Path>) -> io::Result<fs::Metadata> {
    fs::symlink_metadata(path)
}

/// Return the target a symbolic link at `path` points to, unresolved.
///
/// The target is returned exactly as it was recorded, so a relative target
/// stays relative. Resolving it here would require a working directory the
/// caller has not supplied, and a snapshot records what the link says, not
/// where it would lead.
///
/// # Errors
///
/// Propagates the underlying link read, including the case where `path` is not
/// a symbolic link.
///
/// # Examples
///
/// ```
/// # #[cfg(unix)]
/// # {
/// let dir = tempfile::tempdir().expect("create tempdir");
/// let link = dir.path().join("link");
/// test_support::fs::symlink("target.txt", &link).expect("create symlink");
/// assert_eq!(
///     test_support::fs::walk::read_link(&link).expect("read link"),
///     std::path::PathBuf::from("target.txt")
/// );
/// # }
/// ```
pub fn read_link(path: impl AsRef<std::path::Path>) -> io::Result<PathBuf> {
    fs::read_link(path)
}

#[cfg(test)]
mod tests;
