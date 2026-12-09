//! Boundary and maximum-value tests for the bounded read window.
//!
//! `read_bounded_chunk` is the only place a `limit + 1` sentinel is requested,
//! so these cases pin the inclusive limit at ordinary and maximum values. The
//! payloads are small: no case allocates or iterates in proportion to a
//! `u64::MAX` limit.

use std::io::Seek;

use anyhow::{Context, Result, ensure};
use camino::Utf8Path;
use minijinja::ErrorKind;
use rstest::rstest;

use super::super::{BoundedRead, linecount_from, read_bounded_chunk, read_utf8_from, read_window};
use super::{FIXTURE_NAME, budget, fixture};
use crate::stdlib::path::ReadingRoot;
use crate::stdlib::path::fs_utils::{ReadScope, open_file_checked};

/// The read window at the two maximum-value states that saturation cannot
/// express, plus the ordinary inclusive boundary.
///
/// The window is the only place a `limit + 1` sentinel is requested, so this
/// table is what keeps the sentinel representable for every positive `u64`.
#[rstest]
#[case::full_buffer_at_maximum(0, u64::MAX, 8192, 8192)]
#[case::two_bytes_at_maximum_minus_one(u64::MAX - 1, u64::MAX, 8192, 2)]
#[case::one_byte_at_maximum(u64::MAX, u64::MAX, 8192, 1)]
#[case::one_byte_at_an_ordinary_exact_limit(5, 5, 8192, 1)]
#[case::remaining_plus_the_sentinel(0, 5, 8192, 6)]
#[case::buffer_caps_the_window(0, 100, 4, 4)]
fn read_window_holds_the_maximum_states(
    #[case] total: u64,
    #[case] limit: u64,
    #[case] buffer_len: usize,
    #[case] expected: usize,
) {
    assert_eq!(
        read_window(total, limit, buffer_len),
        expected,
        "a total of {total} under a {limit}-byte limit with a {buffer_len}-byte buffer must \
         request {expected} bytes",
    );
}

/// The inclusive contract across the 8192-byte read-buffer boundary.
///
/// Both sides of the boundary are represented: a limit one below the buffer,
/// exactly the buffer length, and one above it, against payloads one byte
/// either side of the same boundary. A refusal must leave the opened handle at
/// most one sentinel byte past the limit, so an implementation that reads the
/// file out before checking the total is separated from the streaming one.
#[rstest]
#[case::under_by_one(8192, 8191, false)]
#[case::exact_buffer(8192, 8192, true)]
#[case::limit_past_the_buffer(8192, 8193, true)]
#[case::file_one_over_a_buffer_sized_limit(8193, 8192, false)]
#[case::file_grown_past_a_8191_limit(8193, 8191, false)]
#[case::file_matching_an_8193_limit(8193, 8193, true)]
fn chunk_boundaries_hold_the_inclusive_limit(
    #[case] payload_len: usize,
    #[case] limit: u64,
    #[case] is_accepted: bool,
) -> Result<()> {
    let (_dir, file) = fixture(&vec![b'x'; payload_len])?;
    let mut handle = open_file_checked(
        &file,
        ReadScope::new(&budget(limit), &ReadingRoot::for_fixture(&file)?),
    )?;
    let read = read_utf8_from(&mut handle, Utf8Path::new(FIXTURE_NAME), limit);
    let position = handle.stream_position()?;
    if is_accepted {
        let text = read.with_context(|| {
            format!("a {payload_len}-byte file must fit a limit of {limit} bytes")
        })?;
        ensure!(
            text.len() == payload_len,
            "an accepted read must return every byte: expected {payload_len}, got {}",
            text.len()
        );
    } else {
        let err = read.expect_err("a payload over the limit must be refused");
        ensure!(
            err.kind() == ErrorKind::InvalidOperation,
            "an over-limit read must report InvalidOperation but was {:?}",
            err.kind()
        );
        ensure!(
            position <= limit.saturating_add(1),
            "refusal at {limit} bytes consumed {position} bytes; it must stop at the limit \
             plus one sentinel byte"
        );
    }
    Ok(())
}

/// A refused charge must not advance the running total.
///
/// The payload fills the first chunk exactly and leaves one byte over, so the
/// second chunk is the refused one and the total must still be the limit
/// afterwards. An implementation that assigns before checking would report the
/// over-limit sum here.
#[test]
fn refusal_leaves_the_running_total_unchanged() -> Result<()> {
    const LIMIT: u64 = 8192;
    let (_dir, file) = fixture(&vec![b'x'; 8193])?;
    let mut handle = open_file_checked(
        &file,
        ReadScope::new(&budget(LIMIT), &ReadingRoot::for_fixture(&file)?),
    )?;
    let mut state = BoundedRead::new(LIMIT);
    let mut buffer = [0_u8; 8192];
    let first = read_bounded_chunk(&mut state, &mut handle, &mut buffer, &file)?;
    ensure!(
        first.is_some(),
        "the first 8192-byte chunk must be accepted at the exact limit"
    );
    ensure!(
        state.total == LIMIT,
        "the accepted chunk must charge the limit exactly, got {}",
        state.total
    );
    let err = read_bounded_chunk(&mut state, &mut handle, &mut buffer, &file)
        .expect_err("the one-byte-over chunk must be refused");
    ensure!(
        err.kind() == ErrorKind::InvalidOperation,
        "the refused charge must report InvalidOperation but was {:?}",
        err.kind()
    );
    ensure!(
        state.total == LIMIT,
        "a refused charge must leave the running total at {LIMIT}, got {}",
        state.total
    );
    Ok(())
}

/// An empty file is accepted at a one-byte limit by both text readers.
#[test]
fn empty_files_fit_a_one_byte_limit() -> Result<()> {
    let (_dir, file) = fixture(b"")?;
    let root = ReadingRoot::for_fixture(&file)?;
    let mut contents_handle = open_file_checked(&file, ReadScope::new(&budget(1), &root))?;
    let text = read_utf8_from(&mut contents_handle, Utf8Path::new(FIXTURE_NAME), 1)?;
    ensure!(
        text.is_empty(),
        "an empty file must render as an empty string, got {text:?}"
    );
    let mut linecount_handle = open_file_checked(&file, ReadScope::new(&budget(1), &root))?;
    let lines = linecount_from(&mut linecount_handle, Utf8Path::new(FIXTURE_NAME), 1)?;
    ensure!(lines == 0, "an empty file must have no lines, got {lines}");
    Ok(())
}

/// A small file is accepted at the two maximum-value limits.
///
/// No sentinel byte is needed for a source that ends below the limit, so these
/// cases exercise the maximum values without allocating or iterating in
/// proportion to them.
#[rstest]
#[case::maximum(u64::MAX)]
#[case::maximum_minus_one(u64::MAX - 1)]
fn maximum_limits_accept_a_small_file(#[case] limit: u64) -> Result<()> {
    const PAYLOAD: &[u8] = b"abc";
    let (_dir, file) = fixture(PAYLOAD)?;
    let mut handle = open_file_checked(
        &file,
        ReadScope::new(&budget(limit), &ReadingRoot::for_fixture(&file)?),
    )?;
    let text = read_utf8_from(&mut handle, Utf8Path::new(FIXTURE_NAME), limit)?;
    ensure!(
        text.as_bytes() == PAYLOAD,
        "a three-byte file must be returned unchanged under a limit of {limit}"
    );
    Ok(())
}
