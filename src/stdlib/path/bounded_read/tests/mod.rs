//! Tests for the bounded-read boundary, `linecount`, and the strict
//! incremental UTF-8 decoder.
//!
//! `linecount` streams fixed-size chunks and validates them incrementally, so
//! the interesting behaviour lives at chunk boundaries: a dropped or
//! double-counted chunk, a lost split scalar, or a binary file counted as text
//! would each only surface here. The child modules keep decoder equivalence,
//! line-counting precedence, and generated partitions separate.

mod decoder;
mod limits;
mod linecount;
mod properties;

use anyhow::{Result, anyhow, ensure};
use camino::{Utf8Path, Utf8PathBuf};
use cap_std::{
    ambient_authority,
    fs_utf8::{Dir, File},
};
use minijinja::{Error, ErrorKind};
use std::io::Seek;
use tempfile::TempDir;

use super::Utf8Validator;
use super::strict_utf8::StrictUtf8Decoder;
use crate::stdlib::path::ReadingRoot;
use crate::stdlib::path::fs_utils::{FileReadLimits, ReadScope, open_file_checked};

/// Name of the fixture file staged inside the temporary directory.
const FIXTURE_NAME: &str = "payload";

/// Limits for a fixture that is expected to fit inside the budget.
const UNBOUNDED: FileReadLimits = FileReadLimits {
    max_bytes: u64::MAX,
    follow_symlinks: false,
};

/// Path used by decoder-only tests.
const DECODER_PATH: &str = "bounded-read";

/// Write `payload` to a temporary file and return the directory guard
/// alongside the file's path.
///
/// The write goes through a `cap_std` directory capability rather than
/// ambient `std::fs`, matching the convention the sibling test modules
/// follow. The guard must outlive the returned path: dropping it removes
/// the file.
fn fixture(payload: &[u8]) -> Result<(TempDir, Utf8PathBuf)> {
    let dir = tempfile::tempdir()?;
    let root = Utf8PathBuf::from_path_buf(dir.path().to_path_buf())
        .map_err(|path| anyhow!("temporary path is not valid UTF-8: {path:?}"))?;
    let handle = Dir::open_ambient_dir(&root, ambient_authority())?;
    handle.write(FIXTURE_NAME, payload)?;
    Ok((dir, root.join(FIXTURE_NAME)))
}

/// Limits that permit exactly `budget` bytes.
const fn budget(budget: u64) -> FileReadLimits {
    FileReadLimits {
        max_bytes: budget,
        follow_symlinks: false,
    }
}

/// Strip the Fluent isolate marks that wrap interpolated numbers.
///
/// Interpolation wraps a placeable in first-strong/paragraph-direction
/// isolates, so a message that reads `8 bytes` in the locale file contains
/// invisible characters the assertion has to remove first.
fn readable(message: &str) -> String {
    message.replace(['\u{2068}', '\u{2069}'], "")
}

/// Drive the strict decoder over `chunks` with a `scratch_bytes` destination.
///
/// Returns the first failure the stream produces, so callers can assert both
/// rejection and its diagnostic without duplicating the drive loop.
fn run_decoder(chunks: &[&[u8]], scratch_bytes: usize) -> Result<(), Error> {
    let mut scratch = vec![0_u8; scratch_bytes];
    let mut decoder = StrictUtf8Decoder::new();
    for chunk in chunks {
        decoder.push(chunk, &mut scratch, Utf8Path::new(DECODER_PATH))?;
    }
    decoder.finish(&mut scratch, Utf8Path::new(DECODER_PATH))
}

/// Drive the legacy validator over `chunks` as a temporary differential oracle.
fn run_validator(chunks: &[&[u8]]) -> Result<(), Error> {
    let mut validator = Utf8Validator::default();
    for chunk in chunks {
        validator.push(chunk, Utf8Path::new(DECODER_PATH))?;
    }
    validator.finish(Utf8Path::new(DECODER_PATH))
}

/// The bytes `read` consumed from an over-budget fixture before rejecting it.
///
/// The offset left on the handle is the read path's own instrument: a reader
/// that buffered the whole file and only then consulted the budget would leave
/// the fixture's full length here, while a streaming one asks for at most the
/// remaining budget plus the single sentinel byte that proves the file is over
/// it. Driving the filter's own entry point — not a hand-rolled read loop —
/// keeps that claim about the shipped implementation.
fn consumed_before_rejection(
    payload: &[u8],
    byte_budget: u64,
    read: impl FnOnce(&mut File) -> Result<(), Error>,
) -> Result<u64> {
    let (_dir, file) = fixture(payload)?;
    let limits = budget(byte_budget);
    let mut handle = open_file_checked(
        &file,
        ReadScope::new(&limits, &ReadingRoot::for_fixture(&file)?),
    )?;
    let err = read(&mut handle).expect_err("an over-budget fixture must be rejected");
    ensure!(
        err.kind() == ErrorKind::InvalidOperation,
        "expected InvalidOperation but was {:?}",
        err.kind()
    );
    Ok(handle.stream_position()?)
}

/// Assert that a reading entry point stops one sentinel byte past its budget.
///
/// `reader` names the entry point the diagnostic is about. The fixture is 8192
/// bytes — one whole read buffer — read on a four-byte budget, so an
/// implementation that fills the buffer before consulting the budget is
/// separated from this one by the offset it leaves behind. Each caller hands
/// that same four-byte budget to the entry point it drives.
fn assert_stops_at_the_budget_plus_one_sentinel_byte(
    reader: &str,
    read: impl FnOnce(&mut File) -> Result<(), Error>,
) -> Result<()> {
    const BUDGET: u64 = 4;
    let consumed = consumed_before_rejection(&[b'x'; 8192], BUDGET, read)?;
    ensure!(
        consumed <= BUDGET + 1,
        "{reader} consumed {consumed} bytes for a {BUDGET}-byte budget; it must stop at \
         the budget plus one sentinel byte"
    );
    Ok(())
}
