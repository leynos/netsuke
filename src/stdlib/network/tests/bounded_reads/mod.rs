//! Deterministic seam tests for response and cache byte limits.
//!
//! The live response loop and the cached-file reader are driven through
//! scripted readers rather than a socket or a real entry, so every chunk
//! boundary, short read, probe interruption, and post-prefix failure is
//! reproducible without timing or an allocation proportional to the limit.

mod cache_commit;
use std::{
    collections::VecDeque,
    io::{self, Read, Write},
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
};

use anyhow::{Context, Result, anyhow, bail, ensure};
use minijinja::ErrorKind;
use url::Url;

use super::super::cache::{CacheReadError, read_bounded_contents};
use super::super::read_response;
use crate::localization::{self, keys};

/// One scripted result a [`ScriptedReader`] returns from a `read` call.
enum Script {
    /// Bytes delivered to the caller, possibly fewer than were scripted.
    Bytes(Vec<u8>),
    /// An explicit end-of-file result.
    Eof,
    /// An interrupted read, which the probe must retry.
    Interrupted,
    /// A hard read failure carrying `message`.
    Failed(&'static str),
    /// A count one past the caller's buffer, breaking the `Read` contract.
    Overreported,
}

/// Reader returning pre-scripted results and counting inner reads.
struct ScriptedReader {
    /// Results still to return, in order.
    scripts: VecDeque<Script>,
    /// Inner read calls observed, shared with the case.
    reads: Arc<AtomicUsize>,
}

impl ScriptedReader {
    /// Build a reader from `scripts` and return the counter it reports to.
    fn new(scripts: impl IntoIterator<Item = Script>) -> (Self, Arc<AtomicUsize>) {
        let reads = Arc::new(AtomicUsize::new(0));
        let reader = Self {
            scripts: scripts.into_iter().collect(),
            reads: Arc::clone(&reads),
        };
        (reader, reads)
    }
}

impl Read for ScriptedReader {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.reads.fetch_add(1, Ordering::SeqCst);
        match self.scripts.pop_front() {
            Some(Script::Bytes(bytes)) => {
                let take = bytes.len().min(buf.len());
                for (destination, source) in buf.iter_mut().zip(bytes.iter()).take(take) {
                    *destination = *source;
                }
                if let Some(rest) = bytes.get(take..).filter(|rest| !rest.is_empty()) {
                    self.scripts.push_front(Script::Bytes(rest.to_vec()));
                }
                Ok(take)
            }
            Some(Script::Eof) | None => Ok(0),
            Some(Script::Interrupted) => {
                Err(io::Error::new(io::ErrorKind::Interrupted, "interrupted"))
            }
            Some(Script::Failed(message)) => Err(io::Error::other(message)),
            Some(Script::Overreported) => Ok(buf.len().saturating_add(1)),
        }
    }
}

/// Sink that records every accepted write and can refuse them all.
#[derive(Default)]
struct RecordingSink {
    /// Bytes accepted so far.
    bytes: Vec<u8>,
    /// Whether every write fails.
    fail: bool,
}

impl Write for RecordingSink {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        if self.fail {
            return Err(io::Error::other("sink refused the write"));
        }
        self.bytes.extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// Return the fixture URL every response case reports against.
fn fixture_url() -> Result<Url> {
    Url::parse("http://example.com/body").map_err(|err| anyhow!("fixture URL should parse: {err}"))
}

/// Build the localized limit diagnostic a refused response must carry.
fn response_limit_message(url: &Url, limit: u64) -> String {
    localization::message(keys::STDLIB_FETCH_RESPONSE_LIMIT_EXCEEDED)
        .with_arg("url", url.as_str())
        .with_arg("limit", limit)
        .to_string()
}

#[test]
fn empty_response_is_accepted_and_writes_nothing() -> Result<()> {
    let (reader, _reads) = ScriptedReader::new([]);
    let mut sink = RecordingSink::default();
    let url = fixture_url()?;
    let bytes = read_response(&url, reader, 16, Some(&mut sink))?;
    ensure!(
        bytes.is_empty(),
        "an empty body must produce an empty buffer, got {} bytes",
        bytes.len()
    );
    ensure!(
        sink.bytes.is_empty(),
        "an empty body must write nothing to the sink, got {} bytes",
        sink.bytes.len()
    );
    Ok(())
}

#[rstest::rstest]
#[case::at_the_boundary(8192)]
#[case::past_the_boundary(8193)]
fn body_exactly_at_the_limit_across_a_chunk_boundary_is_accepted(#[case] limit: u64) -> Result<()> {
    let body = vec![b'x'; usize::try_from(limit)?];
    let (reader, _reads) = ScriptedReader::new([
        Script::Bytes(body.get(..8000).unwrap_or_default().to_vec()),
        Script::Bytes(body.get(8000..).unwrap_or_default().to_vec()),
    ]);
    let mut sink = RecordingSink::default();
    let url = fixture_url()?;
    let bytes = read_response(&url, reader, limit, Some(&mut sink))?;
    ensure!(
        bytes == body,
        "a body exactly at a limit of {limit} must be accepted unchanged"
    );
    ensure!(
        sink.bytes == body,
        "the sink must receive every accepted byte for a limit of {limit}"
    );
    Ok(())
}

#[test]
fn one_byte_over_at_a_chunk_boundary_is_refused_without_sink_growth() -> Result<()> {
    const LIMIT: u64 = 8192;
    let body_len = usize::try_from(LIMIT)?
        .checked_add(1)
        .context("the over-limit fixture length must fit in usize")?;
    let body = vec![b'x'; body_len];
    let (reader, _reads) = ScriptedReader::new([
        Script::Bytes(body.get(..8192).unwrap_or_default().to_vec()),
        Script::Bytes(body.get(8192..).unwrap_or_default().to_vec()),
    ]);
    let mut sink = RecordingSink::default();
    let url = fixture_url()?;
    let err = read_response(&url, reader, LIMIT, Some(&mut sink))
        .expect_err("a body one byte over the limit must be refused");
    ensure!(
        err.kind() == ErrorKind::InvalidOperation,
        "an over-limit response must report InvalidOperation but was {:?}",
        err.kind()
    );
    let expected = response_limit_message(&url, LIMIT);
    ensure!(
        err.to_string().contains(&expected),
        "the refusal must quote the limit: {err}"
    );
    ensure!(
        sink.bytes.as_slice() == body.get(..8192).unwrap_or_default(),
        "the sink must hold only accepted bytes, got {}",
        sink.bytes.len()
    );
    Ok(())
}

#[test]
fn one_byte_short_reads_are_accumulated_in_order() -> Result<()> {
    let (reader, _reads) = ScriptedReader::new([
        Script::Bytes(vec![b'a']),
        Script::Bytes(vec![b'b']),
        Script::Bytes(vec![b'c']),
        Script::Bytes(vec![b'd']),
    ]);
    let mut sink = RecordingSink::default();
    let url = fixture_url()?;
    let bytes = read_response(&url, reader, 4, Some(&mut sink))?;
    ensure!(
        bytes == b"abcd",
        "four one-byte reads must assemble in order, got {bytes:?}"
    );
    ensure!(
        sink.bytes == b"abcd",
        "the sink must mirror the assembled body"
    );
    Ok(())
}

#[test]
fn read_failure_after_an_accepted_prefix_stays_a_read_error() -> Result<()> {
    let (reader, _reads) =
        ScriptedReader::new([Script::Bytes(b"abc".to_vec()), Script::Failed("boom")]);
    let mut sink = RecordingSink::default();
    let url = Url::parse(
        "http://private-user:private-key@example.com/body?private-query#private-fragment",
    )?;
    let err = read_response(&url, reader, 16, Some(&mut sink))
        .expect_err("a failure after an accepted prefix must propagate");
    let expected = localization::message(keys::STDLIB_FETCH_RESPONSE_READ_FAILED)
        .with_arg("url", "http://example.com/body")
        .with_arg("details", "boom")
        .to_string();
    ensure!(
        err.to_string().contains(&expected),
        "the injected failure must stay a read error: {err}"
    );
    ensure!(
        sink.bytes == b"abc",
        "only the accepted prefix may reach the sink, got {:?}",
        sink.bytes
    );
    Ok(())
}

#[test]
fn cache_write_failure_is_distinct_from_a_read_failure() -> Result<()> {
    let (reader, _reads) = ScriptedReader::new([Script::Bytes(b"abc".to_vec())]);
    let mut sink = RecordingSink {
        bytes: Vec::new(),
        fail: true,
    };
    let url = Url::parse(
        "http://private-user:private-key@example.com/body?private-query#private-fragment",
    )?;
    let err = read_response(&url, reader, 16, Some(&mut sink))
        .expect_err("a refused cache write must propagate");
    let expected = localization::message(keys::STDLIB_FETCH_CACHE_WRITE_FAILED)
        .with_arg("url", "http://example.com/body")
        .with_arg("details", "sink refused the write")
        .to_string();
    ensure!(
        err.to_string().contains(&expected),
        "the sink failure must stay a cache-write error: {err}"
    );
    Ok(())
}

#[test]
fn a_read_count_past_the_buffer_is_refused_with_a_redacted_url() -> Result<()> {
    let (reader, _reads) = ScriptedReader::new([Script::Overreported]);
    let mut sink = RecordingSink::default();
    let url = Url::parse(
        "http://private-user:private-key@example.com/body?private-query#private-fragment",
    )?;
    let err = read_response(&url, reader, u64::MAX, Some(&mut sink))
        .expect_err("a count past the buffer must be refused");
    let expected = localization::message(keys::STDLIB_FETCH_RESPONSE_BUFFER_OVERFLOW)
        .with_arg("url", "http://example.com/body")
        .to_string();
    ensure!(
        err.kind() == ErrorKind::InvalidOperation && err.to_string().contains(&expected),
        "the refusal must be a redacted buffer overflow: {err}"
    );
    ensure!(
        sink.bytes.is_empty(),
        "nothing may reach the sink, got {} bytes",
        sink.bytes.len()
    );
    Ok(())
}

#[test]
fn empty_cache_body_is_accepted_at_limit_one() -> Result<()> {
    let (reader, _reads) = ScriptedReader::new([]);
    let bytes = read_bounded_contents(reader, 1)?;
    ensure!(
        bytes.is_empty(),
        "an empty cache entry must be accepted at a one-byte limit"
    );
    Ok(())
}

#[test]
fn a_full_cache_read_probes_until_eof_and_retries_interrupts() -> Result<()> {
    for (trailing, minimum_reads) in [(None, 2_usize), (Some(Script::Interrupted), 3)] {
        let mut scripts = vec![Script::Bytes(vec![b'a'; 5])];
        scripts.extend(trailing);
        let (reader, reads) = ScriptedReader::new(scripts);
        let bytes = read_bounded_contents(reader, 5).with_context(|| {
            format!("a full read must accept the exact limit after {minimum_reads} inner reads")
        })?;
        ensure!(
            bytes.len() == 5,
            "the exact limit must be accepted, got {} bytes",
            bytes.len()
        );
        ensure!(
            reads.load(Ordering::SeqCst) >= minimum_reads,
            "the probe must reach EOF after at least {minimum_reads} inner reads, saw {}",
            reads.load(Ordering::SeqCst)
        );
    }
    Ok(())
}

#[test]
fn cache_body_one_byte_over_the_limit_is_refused() -> Result<()> {
    let (reader, reads) = ScriptedReader::new([Script::Bytes(vec![b'a'; 6])]);
    let err = read_bounded_contents(reader, 5)
        .expect_err("a body one byte over the limit must be refused");
    ensure!(
        matches!(&err, CacheReadError::Exceeded),
        "an over-limit cache body must be refused as Exceeded, got {err:?}"
    );
    ensure!(
        reads.load(Ordering::SeqCst) >= 2,
        "the probe must read the extra byte after the data read, saw {} inner reads",
        reads.load(Ordering::SeqCst)
    );
    Ok(())
}

#[test]
fn probe_failure_other_than_interrupt_is_an_io_error() -> Result<()> {
    let (reader, _reads) =
        ScriptedReader::new([Script::Bytes(vec![b'a'; 5]), Script::Failed("probe")]);
    let err = read_bounded_contents(reader, 5).expect_err("a hard probe failure must propagate");
    match err {
        CacheReadError::Io(cause) => ensure!(
            cause.to_string().contains("probe"),
            "the probe failure must be preserved, got {cause}"
        ),
        CacheReadError::Exceeded => {
            bail!("a hard probe failure must not be reported as an exceeded limit")
        }
    }
    Ok(())
}

#[rstest::rstest]
#[case::maximum(u64::MAX)]
#[case::maximum_minus_one(u64::MAX - 1)]
fn short_cache_body_below_a_maximum_limit_is_not_probed(#[case] limit: u64) -> Result<()> {
    let (reader, _reads) = ScriptedReader::new([
        Script::Bytes(vec![1, 2, 3]),
        Script::Eof,
        Script::Failed("a body below the limit must not be probed"),
    ]);
    let bytes = read_bounded_contents(reader, limit)?;
    ensure!(
        bytes == [1, 2, 3],
        "a three-byte body must be returned unchanged under a limit of {limit}"
    );
    Ok(())
}
