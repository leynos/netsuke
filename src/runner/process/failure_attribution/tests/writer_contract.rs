//! Writer-contract tests for the fixed tail ring.

use super::super::NinjaFailureOutputTail;
use super::support::{ACTION_IDENTITY, ScriptedWrite, ScriptedWriter, marker_line, tail_writer};
use std::io::Write;

/// Wrap a scripted writer in the tail under test.
const fn wrapped(inner: ScriptedWriter) -> NinjaFailureOutputTail<ScriptedWriter> {
    NinjaFailureOutputTail::new(inner)
}

#[test]
fn a_short_write_retains_only_the_accepted_prefix() {
    let mut inner = ScriptedWriter::new();
    inner.respond(ScriptedWrite::AcceptPrefix(3));
    let mut writer = wrapped(inner);

    let count = writer
        .write(b"abcdef")
        .expect("a scripted short write should succeed");

    assert_eq!(count, 3, "the wrapper must forward the inner count");
    assert_eq!(
        writer.inner.accepted,
        b"abc".to_vec(),
        "only the accepted prefix may be forwarded"
    );
    assert_eq!(
        writer.retained(),
        b"abc".to_vec(),
        "the ring must retain only the accepted prefix"
    );
    assert_eq!(
        writer.inner.write_calls, 1,
        "the wrapper must not retry a short write"
    );
}

#[test]
fn an_empty_acceptance_leaves_the_tail_unchanged() {
    let mut inner = ScriptedWriter::new();
    inner.respond(ScriptedWrite::AcceptPrefix(0));
    let mut writer = wrapped(inner);

    let count = writer
        .write(b"abc")
        .expect("an empty acceptance is a valid write result");

    assert_eq!(count, 0, "the wrapper must forward the empty count");
    assert!(
        writer.retained().is_empty(),
        "an empty acceptance must not change the retained tail"
    );
    assert!(
        writer.inner.accepted.is_empty(),
        "an empty acceptance must forward no bytes"
    );
    assert_eq!(
        writer.inner.write_calls, 1,
        "the wrapper must not retry an empty acceptance"
    );

    writer
        .write_all(b"de")
        .expect("a later default acceptance should succeed");
    assert_eq!(
        writer.retained(),
        b"de".to_vec(),
        "retention must resume from the next accepted bytes"
    );
}

#[test]
fn a_writer_error_is_propagated_without_touching_the_tail() {
    let mut inner = ScriptedWriter::new();
    inner.respond(ScriptedWrite::Error);
    let mut writer = wrapped(inner);

    let error = writer
        .write(b"abc")
        .expect_err("a scripted write error must surface");

    assert!(
        error.to_string().contains("scripted write failure"),
        "the caller must see the inner error: {error}"
    );
    assert!(
        writer.retained().is_empty(),
        "a rejected write must leave the tail unchanged"
    );
    assert!(
        writer.inner.accepted.is_empty(),
        "a rejected write must forward no bytes"
    );
    assert_eq!(
        writer.inner.write_calls, 1,
        "the wrapper must not retry a rejected write"
    );

    writer
        .write_all(b"xy")
        .expect("a later write should recover");
    assert_eq!(
        writer.retained(),
        b"xy".to_vec(),
        "recovery must retain only the later accepted bytes"
    );
}

#[test]
fn an_over_reported_count_is_rejected_without_touching_the_tail() {
    let mut inner = ScriptedWriter::new();
    inner.respond(ScriptedWrite::OverReport);
    let mut writer = wrapped(inner);

    let error = writer
        .write(b"abc")
        .expect_err("an over-reported count must be rejected");

    assert!(
        error.to_string().contains("invalid byte count"),
        "the rejection must name the invalid count: {error}"
    );
    assert!(
        writer.retained().is_empty(),
        "an invalid count must leave the tail unchanged"
    );
    assert_eq!(
        writer.inner.write_calls, 1,
        "the wrapper must call the inner writer exactly once"
    );
}

#[test]
fn flush_delegates_once_and_never_replays_retained_bytes() {
    let mut writer = wrapped(ScriptedWriter::new());
    writer
        .write_all(b"abc")
        .expect("the default acceptance should succeed");

    writer.flush().expect("a scripted flush should succeed");

    assert_eq!(writer.inner.flush_calls, 1, "flush must delegate once");
    assert_eq!(
        writer.inner.write_calls, 1,
        "flush must not write the retained bytes again"
    );
    assert_eq!(
        writer.retained(),
        b"abc".to_vec(),
        "flush must not change the retained tail"
    );
}

#[test]
fn a_flush_error_is_propagated_without_changing_the_tail() {
    let mut writer = wrapped(ScriptedWriter::failing_flush());
    writer
        .write_all(b"abc")
        .expect("the default acceptance should succeed");

    let error = writer
        .flush()
        .expect_err("a scripted flush error must surface");

    assert!(
        error.to_string().contains("scripted flush failure"),
        "the caller must see the flush error: {error}"
    );
    assert_eq!(writer.inner.flush_calls, 1, "flush must delegate once");
    assert_eq!(
        writer.retained(),
        b"abc".to_vec(),
        "a rejected flush must not change the retained tail"
    );
}

#[test]
fn a_partially_accepted_marker_is_completed_by_its_remainder() {
    let line = marker_line(3);
    let bytes = line.as_bytes();
    let (first, remainder) = bytes.split_at(10);
    let mut inner = ScriptedWriter::new();
    inner.respond(ScriptedWrite::AcceptPrefix(10));
    let mut writer = wrapped(inner);

    let prefix_count = writer
        .write(bytes)
        .expect("the scripted prefix write should succeed");

    assert_eq!(
        prefix_count, 10,
        "the wrapper must forward the accepted prefix"
    );
    assert_eq!(
        writer.retained(),
        first.to_vec(),
        "the ring must retain the partially accepted marker"
    );

    let remainder_count = writer
        .write(remainder)
        .expect("the remaining marker bytes should be accepted");

    assert_eq!(
        remainder_count,
        remainder.len(),
        "the wrapper must forward the whole remainder"
    );
    assert_eq!(
        writer.retained(),
        bytes.to_vec(),
        "the ring must reconstruct the marker after the remainder arrives"
    );
    let failure = writer
        .into_failure()
        .expect("the completed marker must be recovered");
    assert_eq!(
        failure.action_identity(),
        ACTION_IDENTITY,
        "the recovered marker must keep its action identity"
    );
    assert_eq!(
        failure.entry_index(),
        3,
        "the recovered marker must keep its entry index"
    );
}

#[test]
fn an_unused_tail_is_empty() {
    let writer = tail_writer();

    assert_eq!(writer.tail_len(), 0, "a new tail must retain nothing");
    assert!(
        writer.into_failure().is_none(),
        "an empty tail must produce no attribution"
    );
}
