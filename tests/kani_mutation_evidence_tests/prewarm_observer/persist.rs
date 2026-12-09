//! Atomically persist evidence records.
//!
//! The temporary file is written beside the destination and renamed over it,
//! so a reader sees either the previous complete record or the new complete
//! record, never a partial write. The temporary name carries the process id and
//! a caller-owned publication sequence, so two writers cannot share it.
//!
//! Real temporary directories are the chosen filesystem seam: publication
//! tests use `tempfile` directories and assert the visible result, and the
//! failure path is exercised by publishing into a directory that does not
//! exist. A directory-opener trait with one production implementation would
//! add a speculative abstraction without a second implementation.

use std::sync::atomic::{AtomicU64, Ordering};

use anyhow::{Context, Result};
use camino::Utf8Path;
use cap_std::{ambient_authority, fs_utf8::Dir};

use super::record::Record;

/// Atomically replace `path` with `record`'s JSON rendering.
///
/// # Errors
///
/// Returns an error when the parent directory cannot be opened, the temporary
/// file cannot be written, or the rename fails.
pub(super) fn publish(path: &Utf8Path, record: &Record, sequence: &AtomicU64) -> Result<()> {
    let directory = path.parent().context("record path has no parent")?;
    let file_name = path.file_name().context("record path has no file name")?;
    let parent = Dir::open_ambient_dir(directory, ambient_authority())
        .with_context(|| format!("open record directory {directory}"))?;
    let number = sequence.fetch_add(1, Ordering::Relaxed);
    let temporary = format!(".{file_name}.tmp.{}.{number}", std::process::id());
    let json = serde_json::to_vec_pretty(record).context("serialize the prewarm record")?;
    if let Err(error) = parent.write(&temporary, &json) {
        // A partial temporary must not accumulate across publications; the
        // previous record is still intact.
        drop(parent.remove_file(&temporary));
        return Err(error).with_context(|| format!("write temporary record {temporary}"));
    }
    match parent.rename(&temporary, &parent, file_name) {
        Ok(()) => Ok(()),
        Err(error) => {
            // A failed rename leaves the previous record intact, which is the
            // useful state; only the temporary needs removing.
            drop(parent.remove_file(&temporary));
            Err(error).with_context(|| format!("replace record {path}"))
        }
    }
}
