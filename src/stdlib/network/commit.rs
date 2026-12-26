//! Commit boundary for one streamed fetch-cache entry.
//!
//! An entry is owned by a removal guard from the moment its writer opens until
//! the response has been transferred and synchronized. [`CacheCommit`] also
//! carries the three filesystem effects made under that guard, so tests can
//! inject the faults a loopback server cannot produce while the production
//! fetch wiring stays in the path.

use std::io::{self, Write};

use cap_std::fs_utf8::File;
use minijinja::Error;

use super::cache::{CacheEntry, discard_partial_cache};
use super::io_error;
use crate::localization::keys;

/// One cache entry and the effects used to commit or discard it.
///
/// Production code builds this with [`CacheCommit::new`]; only tests replace an
/// effect.
pub(super) struct CacheCommit<'a> {
    /// The entry being written.
    pub(super) entry: CacheEntry<'a>,
    /// Write part of a response chunk to the open entry.
    pub(super) write: &'a dyn Fn(&mut File, &[u8]) -> io::Result<usize>,
    /// Flush the completed entry to storage.
    pub(super) sync: &'a dyn Fn(&File) -> io::Result<()>,
    /// Attempt to remove an uncommitted entry, after its writer has closed.
    pub(super) discard: &'a dyn Fn(&CacheEntry<'_>),
}

impl<'a> CacheCommit<'a> {
    /// Pair `entry` with the real filesystem effects.
    pub(super) fn new(entry: CacheEntry<'a>) -> Self {
        Self {
            entry,
            write: &|file, bytes| file.write(bytes),
            sync: &File::sync_all,
            discard: &discard_partial_cache,
        }
    }
}

/// Adapt the injected write effect to [`Write`] for the response loop.
struct EntryWriter<'a> {
    /// The open entry.
    file: &'a mut File,
    /// The write effect taken from the [`CacheCommit`].
    write: &'a dyn Fn(&mut File, &[u8]) -> io::Result<usize>,
}

impl Write for EntryWriter<'_> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        (self.write)(self.file, buf)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.file.flush()
    }
}

/// Commit a cache entry only after the transfer and synchronization succeed.
///
/// Any earlier exit, by error or panic unwinding, closes the writer and then
/// attempts to remove the entry. Removal is best-effort.
///
/// # Errors
///
/// Preserve the first open, transfer or synchronization error.
pub(super) fn cache_response(
    commit: &CacheCommit<'_>,
    transfer: impl FnOnce(&mut dyn Write) -> Result<Vec<u8>, Error>,
) -> Result<Vec<u8>, Error> {
    let mut guarded = scopeguard::guard(commit.entry.open_writer()?, |file| {
        // Close first so platforms that forbid deleting open files can remove it.
        drop(file);
        (commit.discard)(&commit.entry);
    });
    let bytes = transfer(&mut EntryWriter {
        file: &mut guarded,
        write: commit.write,
    })?;
    (commit.sync)(&guarded).map_err(|err| {
        io_error(
            keys::STDLIB_FETCH_ACTION_SYNC_CACHE,
            commit.entry.path(),
            err,
        )
    })?;
    drop(scopeguard::ScopeGuard::into_inner(guarded));
    Ok(bytes)
}
