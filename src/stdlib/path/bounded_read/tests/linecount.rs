//! Line-counting and read-boundary tests for `linecount` and `contents`.
//!
//! The cases pin the reference line semantics, the byte-budget diagnostic and
//! its precedence over validation, and the BOM-as-content policy that the
//! incremental decoder must preserve.

use anyhow::{Result, bail, ensure};
use camino::Utf8Path;
use minijinja::ErrorKind;
use rstest::rstest;

use super::super::{linecount, linecount_from, read_utf8_from};
use super::{
    FIXTURE_NAME, UNBOUNDED, assert_stops_at_the_budget_plus_one_sentinel_byte, budget,
    consumed_before_rejection, fixture, readable,
};
use crate::stdlib::path::ReadingRoot;
use crate::stdlib::path::fs_utils::ReadScope;

#[rstest]
#[case::empty("", 0)]
#[case::no_terminator("alpha", 1)]
#[case::single_terminator("alpha\n", 1)]
#[case::blank_line("alpha\n\n", 2)]
#[case::two_terminated_lines("alpha\nbeta\n", 2)]
#[case::trailing_fragment("alpha\nbeta", 2)]
fn linecount_counts_the_reference_lines(#[case] text: &str, #[case] expected: usize) -> Result<()> {
    let (_dir, file) = fixture(text.as_bytes())?;
    let counted = linecount(
        &file,
        ReadScope::new(&UNBOUNDED, &ReadingRoot::for_fixture(&file)?),
    )?;
    ensure!(
        counted == expected,
        "expected {expected} lines for {text:?} but counted {counted}"
    );
    Ok(())
}

/// A byte-order mark is content, not a stripped prefix: it forms a line of its
/// own when nothing terminates it.
#[rstest]
#[case::bom_only(b"\xef\xbb\xbf", 1)]
#[case::bom_then_terminated_line(b"\xef\xbb\xbfa\n", 1)]
#[case::bom_then_fragment(b"\xef\xbb\xbfa", 1)]
#[case::bom_then_two_lines(b"\xef\xbb\xbfa\nb\n", 2)]
fn linecount_treats_a_bom_as_content(
    #[case] payload: &[u8],
    #[case] expected: usize,
) -> Result<()> {
    let (_dir, file) = fixture(payload)?;
    let counted = linecount(
        &file,
        ReadScope::new(&UNBOUNDED, &ReadingRoot::for_fixture(&file)?),
    )?;
    ensure!(
        counted == expected,
        "expected {expected} lines for {payload:?} but counted {counted}"
    );
    Ok(())
}

/// A single line larger than the budget must fail without being buffered.
///
/// The previous implementation read until a terminator arrived, so an
/// unbounded line was allocated in full before the budget was consulted.
/// This file has no terminator at all, so only an incremental guard can
/// reject it.
#[test]
fn linecount_rejects_a_line_longer_than_the_budget() -> Result<()> {
    let (_dir, file) = fixture(&[b'x'; 32])?;
    let err = linecount(
        &file,
        ReadScope::new(&budget(8), &ReadingRoot::for_fixture(&file)?),
    )
    .expect_err("a 32-byte unterminated line must exceed an 8-byte budget");
    ensure!(
        err.kind() == ErrorKind::InvalidOperation,
        "expected InvalidOperation but was {:?}",
        err.kind()
    );
    let message = readable(&err.to_string());
    ensure!(
        message.contains("8 bytes"),
        "the diagnostic should quote the limit: {message}"
    );
    Ok(())
}

/// `contents` stops one byte past the budget rather than reading the file out.
#[test]
fn contents_stops_at_the_budget_plus_one_sentinel_byte() -> Result<()> {
    assert_stops_at_the_budget_plus_one_sentinel_byte("contents", |file| {
        read_utf8_from(file, Utf8Path::new(FIXTURE_NAME), 4).map(drop)
    })
}

/// `linecount` streams the same way: it may not read the file out to count it.
#[test]
fn linecount_stops_at_the_budget_plus_one_sentinel_byte() -> Result<()> {
    assert_stops_at_the_budget_plus_one_sentinel_byte("linecount", |file| {
        linecount_from(file, Utf8Path::new(FIXTURE_NAME), 4).map(drop)
    })
}

#[test]
fn linecount_rejects_undecodable_bytes() -> Result<()> {
    let cases: [(&str, &[u8]); 2] = [
        ("stray continuation", b"alpha\n\xff\xfe\nomega\n"),
        ("truncated final sequence", b"alpha\n\xc3"),
    ];
    for (label, payload) in cases {
        let (_dir, file) = fixture(payload)?;
        let Err(err) = linecount(
            &file,
            ReadScope::new(&UNBOUNDED, &ReadingRoot::for_fixture(&file)?),
        ) else {
            bail!("{label}: invalid UTF-8 must be rejected rather than counted");
        };
        ensure!(
            err.kind() == ErrorKind::InvalidOperation,
            "{label}: expected InvalidOperation but was {:?}",
            err.kind()
        );
    }
    Ok(())
}

/// Invalid data in a chunk the budget admitted is reported before a later
/// over-budget read can replace the diagnostic.
///
/// The fixture is one whole read buffer plus one byte, with the invalid byte at
/// the end of the first buffer. The first read is admitted at exactly the
/// budget, so validation runs and rejects; a reader that waited for the budget
/// to fail first would instead report the later over-limit read.
#[test]
fn linecount_reports_invalid_data_before_a_later_budget_failure() -> Result<()> {
    const LIMIT: u64 = 8192;
    let mut payload = vec![b'a'; 8191];
    payload.push(0xff);
    payload.push(b'a');
    let (_dir, file) = fixture(&payload)?;
    let err = linecount(
        &file,
        ReadScope::new(&budget(LIMIT), &ReadingRoot::for_fixture(&file)?),
    )
    .expect_err("invalid data in the first buffer must be rejected");
    ensure!(
        err.kind() == ErrorKind::InvalidOperation,
        "expected InvalidOperation but was {:?}",
        err.kind()
    );
    let message = readable(&err.to_string());
    ensure!(
        message.contains("invalid"),
        "the invalid-data diagnostic must win over the later budget failure: {message}"
    );
    Ok(())
}

/// A read that would itself exceed the budget wins over invalid bytes it also
/// contains: the stream is abandoned at the budget, not decoded.
#[test]
fn budget_failure_precedes_invalid_data_in_an_unadmitted_read() -> Result<()> {
    const LIMIT: u64 = 4;
    let consumed = consumed_before_rejection(&[0xff; 10], LIMIT, |file| {
        linecount_from(file, Utf8Path::new(FIXTURE_NAME), LIMIT).map(drop)
    })?;
    ensure!(
        consumed <= LIMIT + 1,
        "the rejected read consumed {consumed} bytes for a {LIMIT}-byte budget"
    );
    let (_dir, file) = fixture(&[0xff; 10])?;
    let err = linecount(
        &file,
        ReadScope::new(&budget(LIMIT), &ReadingRoot::for_fixture(&file)?),
    )
    .expect_err("ten invalid bytes must exceed a four-byte budget");
    let message = readable(&err.to_string());
    ensure!(
        message.contains("4 bytes"),
        "the budget diagnostic must quote the limit: {message}"
    );
    Ok(())
}

/// A pending split sequence is abandoned when the next read exceeds the
/// budget, because the stream is never finalised.
#[test]
fn budget_failure_abandons_a_pending_sequence() -> Result<()> {
    const LIMIT: u64 = 8192;
    let mut payload = vec![b'a'; 8191];
    payload.push(0xc3);
    payload.extend_from_slice(b"tail");
    let (_dir, file) = fixture(&payload)?;
    let err = linecount(
        &file,
        ReadScope::new(&budget(LIMIT), &ReadingRoot::for_fixture(&file)?),
    )
    .expect_err("the next read must exceed the budget before the sequence is finalised");
    let message = readable(&err.to_string());
    ensure!(
        message.contains("8192 bytes"),
        "the budget diagnostic must win over finalising the pending sequence: {message}"
    );
    Ok(())
}
