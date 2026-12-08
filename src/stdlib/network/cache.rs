//! Fetch cache storage for the stdlib network helpers.
//!
//! Cache entries live under a capability-scoped directory derived from the
//! workspace root. Keys are SHA-256 digests of the fetched URL, so lookups
//! never trust remote input as a path. Consumed by the `fetch` helper in the
//! parent module.

use std::{cmp::Ordering, fmt, io, sync::Arc};

use camino::{Utf8Path, Utf8PathBuf};
use cap_std::fs_utf8::{Dir, File, OpenOptions};
use minijinja::{Error, ErrorKind};
use sha2::{Digest, Sha256};

use super::{NetworkConfig, StdlibConfig, io_error, response_limit_error_from_cache};
use crate::hex::to_lower_hex;
use crate::localization::{self, keys};
use std::io::Read;

/// A single cache entry addressed relative to the cache directory.
pub(super) struct CacheEntry<'a> {
    /// The capability-scoped directory the entry lives in.
    dir: &'a Dir,
    /// The entry name, relative to the cache directory.
    name: &'a str,
    /// The entry's file name as a path.
    path: Utf8PathBuf,
}

impl<'a> CacheEntry<'a> {
    /// Build an entry for a name within a cache directory.
    pub(super) fn new(dir: &'a Dir, name: &'a str) -> Self {
        Self {
            dir,
            name,
            path: Utf8PathBuf::from(name),
        }
    }

    /// Return the entry's file path.
    pub(super) fn path(&self) -> &Utf8Path {
        self.path.as_path()
    }

    /// Open the entry for writing, truncating any existing content.
    ///
    /// # Errors
    ///
    /// Returns an error when the cache entry cannot be created, opened, or
    /// truncated for writing.
    pub(super) fn open_writer(&self) -> Result<File, Error> {
        open_cache_writer(self.dir, self.path())
    }

    /// Remove the entry file from the cache directory.
    fn remove_file(&self) -> io::Result<()> {
        self.dir.remove_file(self.path())
    }

    /// Return the entry's name.
    pub(super) const fn name(&self) -> &str {
        self.name
    }
}

/// Remove a partially written cache entry, logging (rather than propagating)
/// any cleanup failure so the original fetch error stays primary.
pub(super) fn discard_partial_cache(cache: &CacheEntry<'_>) {
    if let Err(remove_err) = cache.remove_file()
        && remove_err.kind() != io::ErrorKind::NotFound
    {
        tracing::warn!(
            "failed to clean up partial fetch cache '{}': {remove_err}",
            cache.name()
        );
    }
}

/// Open the cache directory at `relative` under `root`, creating it as needed.
///
/// The relative path is validated against the cache-boundary rules before any
/// directory is created.
///
/// # Errors
///
/// Returns an error when `relative` violates the cache-boundary rules, or when
/// the directory cannot be created or opened under `root`.
pub(super) fn open_cache_dir(root: &Dir, relative: &Utf8Path) -> Result<Dir, Error> {
    tracing::debug!(cache_dir = %relative, "opening fetch cache directory");
    if let Err(err) = StdlibConfig::validate_cache_relative(relative) {
        return Err(Error::new(ErrorKind::InvalidOperation, err.to_string()));
    }

    root.create_dir_all(relative).map_err(|err| {
        tracing::warn!(cache_dir = %relative, error = %err, "failed to create fetch cache directory");
        io_error(keys::STDLIB_FETCH_ACTION_CREATE_CACHE_DIR, relative, err)
    })?;
    root.open_dir(relative).map_err(|err| {
        tracing::warn!(cache_dir = %relative, error = %err, "failed to open fetch cache directory");
        io_error(keys::STDLIB_FETCH_ACTION_OPEN_CACHE_DIR, relative, err)
    })
}

/// Read a cached entry, returning `None` when it does not exist.
///
/// Enforces the response size limit on the exact bytes read from the entry.
///
/// # Errors
///
/// Returns an error when the entry cannot be opened, its metadata cannot be
/// read, its contents cannot be read, or its contents exceed `limit` bytes.
pub(super) fn read_cached(dir: &Dir, name: &str, limit: u64) -> Result<Option<Vec<u8>>, Error> {
    let path = Utf8Path::new(name);
    let mut options = OpenOptions::new();
    options.read(true);
    match dir.open_with(path, &options) {
        Ok(file) => read_cached_file(name, file, limit).map(Some),
        Err(err) if err.kind() == io::ErrorKind::NotFound => {
            tracing::debug!(key = name, "cache entry not found");
            Ok(None)
        }
        Err(err) => {
            tracing::warn!(key = name, error = %err, "cache read failed");
            Err(Error::new(
                ErrorKind::InvalidOperation,
                localization::message(keys::STDLIB_FETCH_CACHE_OPEN_FAILED)
                    .with_arg("name", name)
                    .with_arg("details", err.to_string())
                    .to_string(),
            ))
        }
    }
}

/// Read an opened cache entry, enforcing the response size limit.
///
/// The size check reads metadata from the open file handle (an `fstat` on the
/// already-open descriptor) rather than re-resolving `name` through the
/// directory, so the limit applies to the exact bytes subsequently consumed and
/// cannot be bypassed by another process replacing the entry between the stat
/// and the read. An entry that grows through the same inode is caught by the
/// capped read and one-byte probe in [`read_cached_contents`].
fn read_cached_file(name: &str, file: File, limit: u64) -> Result<Vec<u8>, Error> {
    inspect_cached_metadata(name, &file, limit)?;
    #[cfg(test)]
    run_after_metadata_hook();
    read_cached_contents(name, file, limit)
}

/// Test-only observation point between metadata inspection and the read.
///
/// The growth test must append to the entry after the metadata check but
/// before the bounded read. A one-shot hook keeps that interleaving
/// deterministic without changing the production call order.
#[cfg(test)]
type AfterMetadataHook = Box<dyn FnOnce() + Send>;

/// The single installed after-metadata hook.
#[cfg(test)]
static AFTER_METADATA_HOOK: std::sync::Mutex<Option<AfterMetadataHook>> =
    std::sync::Mutex::new(None);

/// Return the hook lock, recovering it if a previous test panicked.
#[cfg(test)]
fn hook_guard() -> std::sync::MutexGuard<'static, Option<AfterMetadataHook>> {
    AFTER_METADATA_HOOK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Install a hook that runs once between metadata inspection and reading.
#[cfg(test)]
pub(super) fn set_after_metadata_hook(hook: impl FnOnce() + Send + 'static) {
    *hook_guard() = Some(Box::new(hook));
}

/// Remove any installed after-metadata hook.
#[cfg(test)]
pub(super) fn clear_after_metadata_hook() {
    *hook_guard() = None;
}

/// Run and consume the installed after-metadata hook, if any.
#[cfg(test)]
fn run_after_metadata_hook() {
    // Take the hook out before running it so it cannot deadlock on the lock.
    let pending = hook_guard().take();
    if let Some(hook) = pending {
        hook();
    }
}

/// Refuse an opened cache entry whose metadata length exceeds `limit`.
///
/// Split from [`read_cached_contents`] so a test can observe the entry's
/// metadata on the opened handle, grow the entry through a second handle, and
/// then read from the original handle. Production calls the two steps in order
/// with no work in between.
///
/// # Errors
///
/// Returns an error when the opened handle's metadata cannot be read, or when
/// its length exceeds `limit`.
pub(super) fn inspect_cached_metadata(name: &str, file: &File, limit: u64) -> Result<(), Error> {
    let metadata = file.metadata().map_err(|err| {
        tracing::warn!(key = name, error = %err, "cache read failed");
        io_error(
            keys::STDLIB_FETCH_ACTION_STAT_CACHE,
            Utf8Path::new(name),
            err,
        )
    })?;
    if metadata.len() > limit {
        return Err(response_limit_error_from_cache(name, limit));
    }
    Ok(())
}

/// Read an opened cache entry after its metadata has been inspected.
///
/// The read is capped at `limit` bytes and followed by a one-byte probe when
/// the cap is reached, so growth observed between the metadata inspection and
/// the read is refused rather than silently truncated. The entry on disk is
/// never modified.
///
/// # Errors
///
/// Returns an error when the entry cannot be read, or when it holds more than
/// `limit` bytes.
pub(super) fn read_cached_contents(name: &str, file: File, limit: u64) -> Result<Vec<u8>, Error> {
    read_bounded_contents(file, limit).map_err(|error| match error {
        CacheReadError::Exceeded => response_limit_error_from_cache(name, limit),
        CacheReadError::Io(err) => {
            tracing::warn!(key = name, error = %err, "cache read failed");
            Error::new(
                ErrorKind::InvalidOperation,
                localization::message(keys::STDLIB_FETCH_CACHE_READ_FAILED)
                    .with_arg("name", name)
                    .with_arg("details", err.to_string())
                    .to_string(),
            )
        }
    })
}

/// Why the bounded cache read was refused.
#[derive(Debug)]
pub(super) enum CacheReadError {
    /// The entry held more bytes than the limit.
    Exceeded,
    /// The entry could not be read or probed.
    Io(io::Error),
}

impl fmt::Display for CacheReadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Exceeded => f.write_str("the cache entry exceeds the response limit"),
            Self::Io(err) => write!(f, "cache read failed: {err}"),
        }
    }
}

impl std::error::Error for CacheReadError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(err) => Some(err),
            Self::Exceeded => None,
        }
    }
}

/// Read at most `limit` bytes, then prove the reader has reached EOF.
///
/// A `take(limit)` read that fills its cap does not mean the underlying reader
/// is exhausted: it may hold one byte more. The probe distinguishes the two,
/// accepts a retried [`io::ErrorKind::Interrupted`], and keeps the `limit` cap
/// representable for every positive `u64`, including [`u64::MAX`].
///
/// # Errors
///
/// Returns [`CacheReadError::Exceeded`] when the reader holds more than
/// `limit` bytes or its length cannot be represented as a `u64`, and
/// [`CacheReadError::Io`] when reading or probing fails.
pub(super) fn read_bounded_contents<R: Read>(
    reader: R,
    limit: u64,
) -> Result<Vec<u8>, CacheReadError> {
    let mut buf = Vec::new();
    let mut bounded = reader.take(limit);
    bounded.read_to_end(&mut buf).map_err(CacheReadError::Io)?;
    let read = u64::try_from(buf.len()).map_err(|_| CacheReadError::Exceeded)?;
    match read.cmp(&limit) {
        Ordering::Less => return Ok(buf),
        // `Take` caps the read, so this arm is defensive: an over-limit length
        // must still fail closed rather than fall through to the EOF probe.
        Ordering::Greater => return Err(CacheReadError::Exceeded),
        Ordering::Equal => {}
    }
    let mut source = bounded.into_inner();
    match probe_eof(&mut source).map_err(CacheReadError::Io)? {
        ProbeOutcome::Eof => Ok(buf),
        ProbeOutcome::Byte => Err(CacheReadError::Exceeded),
    }
}

/// Whether the one-byte probe that follows a full bounded read found EOF.
enum ProbeOutcome {
    /// The reader returned no byte.
    Eof,
    /// The reader still had a byte past the cap.
    Byte,
}

/// Probe `reader` for exactly one byte, retrying interrupted reads.
///
/// # Errors
///
/// Returns the probe's I/O error when it fails for a reason other than
/// [`io::ErrorKind::Interrupted`].
fn probe_eof<R: Read>(reader: &mut R) -> Result<ProbeOutcome, io::Error> {
    let mut probe = [0_u8; 1];
    loop {
        match reader.read(&mut probe) {
            Ok(0) => return Ok(ProbeOutcome::Eof),
            Ok(_) => return Ok(ProbeOutcome::Byte),
            Err(err) if err.kind() != io::ErrorKind::Interrupted => return Err(err),
            Err(_) => {}
        }
    }
}

/// Open a cache entry for writing, creating and truncating it.
///
/// # Errors
///
/// Returns an error when the entry cannot be created, opened, or truncated for
/// writing in `dir`.
fn open_cache_writer(dir: &Dir, path: &Utf8Path) -> Result<File, Error> {
    let mut options = OpenOptions::new();
    options.create(true).truncate(true).write(true);
    dir.open_with(path, &options).map_err(|err| {
        tracing::warn!(entry = %path, error = %err, "failed to open cache writer");
        io_error(keys::STDLIB_FETCH_ACTION_OPEN_CACHE_ENTRY, path, err)
    })
}

/// Hash the original caller-supplied URL into a SHA-256 cache entry key.
///
/// Redirect destinations deliberately do not become cache identities: every
/// cache miss validates each redirect hop before writing the resulting body
/// under the URL the template originally requested.
pub(super) fn cache_key(url: &str) -> String {
    to_lower_hex(&Sha256::digest(url.as_bytes()))
}

/// Internal cache configuration and directory handle.
#[derive(Clone)]
pub(super) struct FetchCache {
    /// The capability-scoped cache root directory.
    root: Arc<Dir>,
    /// The cache subdirectory relative to the root.
    relative: Utf8PathBuf,
}

impl FetchCache {
    /// Build the cache handle from the network configuration.
    pub(super) fn new(config: &NetworkConfig) -> Self {
        Self {
            root: Arc::clone(&config.cache_root),
            relative: config.cache_relative.clone(),
        }
    }

    /// Open the configured cache directory.
    ///
    /// # Errors
    ///
    /// Returns an error when the configured relative path violates the
    /// cache-boundary rules, or when the cache directory cannot be created or
    /// opened.
    #[rustfmt::skip]
    pub(super) fn open_dir(&self) -> Result<Dir, Error> { open_cache_dir(&self.root, &self.relative) }
}
