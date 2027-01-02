//! Capture a directory tree before and after a run, and compare the two.
//!
//! A run that writes where it should not is invisible to an assertion that
//! checks only the outputs it was meant to write. Capturing the whole tree —
//! every path, its kind, and a digest of its content — makes "nothing else
//! changed" checkable, and comparing two captures makes "exactly these paths
//! appeared" checkable. Symbolic links are recorded, never followed, so a run
//! that replaced a file with a link is a change rather than a misread.
//!
//! Scope and reuse policy: test-only, reached through [`super`]. It reports
//! observations; the caller decides which paths are permitted.

use crate::fs as test_fs;
use crate::fs::walk::{self, EntryKind};
use crate::hash::sha256_hex;
use anyhow::{Context, Result};
use camino::{Utf8Path, Utf8PathBuf};
use std::collections::BTreeMap;

/// One entry in a captured tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TreeEntry {
    /// A regular file, with the SHA-256 digest of its content.
    File(String),
    /// A directory.
    Directory,
    /// A symbolic link, with its recorded target.
    Symlink(String),
    /// A device node, socket, or FIFO.
    Other,
}

/// A captured snapshot of a directory tree, keyed by path relative to its root.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TreeSnapshot {
    /// The root the snapshot was taken of.
    root: Utf8PathBuf,
    /// Every entry below the root, keyed by root-relative path.
    entries: BTreeMap<Utf8PathBuf, TreeEntry>,
}

impl TreeSnapshot {
    /// Capture every entry below `root`, following no symbolic link.
    ///
    /// # Errors
    ///
    /// Returns an error when `root` cannot be listed, an entry cannot be read,
    /// or an entry name or symlink target is not valid UTF-8. Rejecting a
    /// non-UTF-8 name or target keeps two distinct native values from collapsing
    /// into one snapshot key. A missing root is reported as an error rather than
    /// as an empty tree, so a caller cannot mistake a tree that never existed
    /// for one that stayed empty.
    ///
    /// # Examples
    ///
    /// ```rust,no_run
    /// use test_support::shallow_end::tree::TreeSnapshot;
    ///
    /// let before = TreeSnapshot::capture(camino::Utf8Path::new("/tmp/ws"))?;
    /// let after = TreeSnapshot::capture(camino::Utf8Path::new("/tmp/ws"))?;
    /// assert!(before.delta(&after).added.is_empty());
    /// # Ok::<(), anyhow::Error>(())
    /// ```
    pub fn capture(root: &Utf8Path) -> Result<Self> {
        let mut entries = BTreeMap::new();
        capture_into(root, root, &mut entries)?;
        Ok(Self {
            root: root.to_owned(),
            entries,
        })
    }

    /// Return the paths in this snapshot, relative to its root.
    #[must_use]
    pub fn paths(&self) -> Vec<Utf8PathBuf> {
        self.entries.keys().cloned().collect()
    }

    /// Return the recorded entry for `relative`, if the tree holds it.
    #[must_use]
    pub fn get(&self, relative: &Utf8Path) -> Option<&TreeEntry> {
        self.entries.get(relative)
    }

    /// Compute the change from this snapshot to `after`.
    #[must_use]
    pub fn delta(&self, after: &Self) -> TreeDelta {
        let added = after
            .entries
            .iter()
            .filter(|(path, _)| !self.entries.contains_key(*path))
            .map(|(path, entry)| (path.clone(), entry.clone()))
            .collect();
        let modified = after
            .entries
            .iter()
            .filter_map(|(path, entry)| {
                let previous = self.entries.get(path)?;
                (previous != entry).then(|| (path.clone(), (previous.clone(), entry.clone())))
            })
            .collect();
        let removed = self
            .entries
            .keys()
            .filter(|path| !after.entries.contains_key(*path))
            .cloned()
            .collect();
        TreeDelta {
            root: self.root.clone(),
            added,
            modified,
            removed,
        }
    }
}

/// The change between two captures of the same root.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TreeDelta {
    /// The root both captures share.
    pub root: Utf8PathBuf,
    /// Paths present only in the later capture.
    pub added: BTreeMap<Utf8PathBuf, TreeEntry>,
    /// Paths whose entry changed, with the before and after entries.
    pub modified: BTreeMap<Utf8PathBuf, (TreeEntry, TreeEntry)>,
    /// Paths present only in the earlier capture.
    pub removed: Vec<Utf8PathBuf>,
}

impl TreeDelta {
    /// Report whether the two captures are identical.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.added.is_empty() && self.modified.is_empty() && self.removed.is_empty()
    }

    /// Return the root-relative paths that were added, sorted.
    #[must_use]
    pub fn added_paths(&self) -> Vec<Utf8PathBuf> {
        self.added.keys().cloned().collect()
    }

    /// Return the root-relative paths that were removed, sorted.
    #[must_use]
    pub fn removed_paths(&self) -> Vec<Utf8PathBuf> {
        self.removed.clone()
    }

    /// Return the root-relative paths that changed, sorted.
    #[must_use]
    pub fn modified_paths(&self) -> Vec<Utf8PathBuf> {
        self.modified.keys().cloned().collect()
    }
}

/// Recursively record every entry below `directory` into `entries`.
fn capture_into(
    root: &Utf8Path,
    directory: &Utf8Path,
    entries: &mut BTreeMap<Utf8PathBuf, TreeEntry>,
) -> Result<()> {
    for entry in walk::read_dir(directory.as_std_path())
        .with_context(|| format!("list tree directory {directory}"))?
    {
        let path = directory.join(&entry.name);
        let relative = path
            .strip_prefix(root)
            .with_context(|| format!("{path} should lie below {root}"))?
            .to_owned();
        let recorded = record_entry(&path, entry.kind)?;
        entries.insert(relative, recorded);
        if entry.kind == EntryKind::Directory {
            capture_into(root, &path, entries)?;
        }
    }
    Ok(())
}

/// Record one entry's snapshot form.
fn record_entry(path: &Utf8Path, kind: EntryKind) -> Result<TreeEntry> {
    match kind {
        EntryKind::File => {
            let bytes = test_fs::read(path).with_context(|| format!("read file {path}"))?;
            Ok(TreeEntry::File(sha256_hex(&bytes)))
        }
        EntryKind::Directory => Ok(TreeEntry::Directory),
        EntryKind::Symlink => {
            let link_target = walk::read_link(path).with_context(|| format!("read link {path}"))?;
            let target = link_target
                .into_os_string()
                .into_string()
                .map_err(|raw_target| {
                    let display_target = raw_target.to_string_lossy();
                    anyhow::anyhow!("symlink target {display_target} for {path} is not valid UTF-8")
                })?;
            Ok(TreeEntry::Symlink(target))
        }
        EntryKind::Other => Ok(TreeEntry::Other),
    }
}

#[cfg(test)]
mod tests;
