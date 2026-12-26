//! Unit, contract and property tests for bounded failure attribution.

use super::*;
use rstest::rstest;

mod marker_parsing;
mod property;
mod support;
mod writer_contract;

use support::{
    ACTION_IDENTITY, TAIL_CAPACITY, expected_suffix, marker, patterned_bytes, tail_writer,
};

#[test]
fn extracts_a_valid_marker_split_across_writes() {
    let mut writer = FailureAttributionWriter::new(Vec::new());
    writer
        .write_all(b"ninja output\nnetsuke command-list fail")
        .expect("first chunk should write");
    writer
        .write_all(format!("ure: action {ACTION_IDENTITY}, entry 3\n").as_bytes())
        .expect("second chunk should write");

    let failure = writer.into_failure().map(|failure| failure.to_string());
    assert_eq!(
        failure.as_deref(),
        Some(
            "netsuke command-list failure: action 0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef, entry 3"
        )
    );
}

/// The longest retained line must survive whole, so a cap that is one byte
/// short, or that forgets the bytes already pending, loses the last digit.
#[test]
fn a_marker_filling_the_line_cap_is_recovered_at_every_split() {
    let entry = 1_234_567_890_123_456_789;
    let line = marker(entry);
    assert_eq!(
        line.len(),
        FailureAttributionWriter::<Vec<u8>>::MAX_LINE_BYTES,
        "the marker must fill the cap exactly"
    );
    for split in 0..=line.len() {
        let (first, second) = line.split_at(split);
        let mut writer = FailureAttributionWriter::new(Vec::new());
        for part in [first, second, "\n"] {
            writer
                .write_all(part.as_bytes())
                .expect("each part should write");
        }
        assert_eq!(
            writer.into_failure().map(|failure| failure.entry_index()),
            Some(entry),
            "splitting at byte {split} must keep the whole marker"
        );
    }
}

#[test]
fn retains_a_marker_when_later_output_has_no_marker() {
    let mut writer = FailureAttributionWriter::new(Vec::new());
    writer
        .write_all(format!("{}\n", marker(3)).as_bytes())
        .expect("failure marker should write");
    writer
        .write_all(b"ordinary command output\n")
        .expect("ordinary output should write");

    assert_eq!(
        writer.into_failure().map(|failure| failure.to_string()),
        Some(marker(3))
    );
}

#[test]
fn ignores_malformed_or_unbounded_markers() {
    let mut writer = FailureAttributionWriter::new(Vec::new());
    writer
        .write_all(b"netsuke command-list failure: action zero, entry 2\n")
        .expect("malformed marker should write");
    writer
        .write_all(&[b'x'; FailureAttributionWriter::<Vec<u8>>::MAX_LINE_BYTES + 1])
        .expect("unbounded marker should write");
    writer
        .write_all(format!("{}\n", marker(3)).as_bytes())
        .expect("valid marker after unbounded content should write");

    assert!(writer.into_failure().is_none());
}

#[rstest]
#[case::empty(0)]
#[case::single_byte(1)]
#[case::one_below_capacity(511)]
#[case::exact_capacity(512)]
#[case::one_above_capacity(513)]
#[case::much_larger(2_000)]
fn a_single_write_retains_the_exact_accepted_suffix(#[case] length: usize) {
    let input = patterned_bytes(length);
    let mut writer = tail_writer();

    let count = writer
        .write(&input)
        .expect("the vector sink should accept the whole write");

    assert_eq!(count, length, "the wrapper must report the forwarded count");
    assert!(
        writer.tail_len() <= TAIL_CAPACITY,
        "retention must never exceed the ring capacity"
    );
    assert_eq!(
        writer.retained(),
        expected_suffix(&input),
        "the ring must retain exactly the final bounded suffix"
    );
    assert_eq!(writer.inner, input, "forwarding must remain byte-for-byte");
}

#[rstest]
#[case::one_byte_chunks(1)]
#[case::seven_byte_chunks(7)]
#[case::thirty_seven_byte_chunks(37)]
fn repeated_short_writes_retain_the_exact_accepted_suffix(#[case] chunk_size: usize) {
    // More than ten capacities of input force several wraparounds, and neither
    // 7 nor 37 divides 512, so a write straddles the ring's wrap boundary.
    let input = patterned_bytes(TAIL_CAPACITY * 10 + chunk_size);
    let mut writer = tail_writer();

    for chunk in input.chunks(chunk_size) {
        writer
            .write_all(chunk)
            .expect("the vector sink should accept each chunk");
        let forwarded = writer.inner.len();
        assert!(
            writer.tail_len() <= TAIL_CAPACITY,
            "retention must stay bounded after every chunk"
        );
        assert_eq!(
            writer
                .inner
                .get(forwarded - chunk.len()..)
                .expect("the forwarded prefix bounds the forwarded chunk"),
            chunk,
            "every chunk must be forwarded intact"
        );
        assert_eq!(
            writer.retained(),
            expected_suffix(
                input
                    .get(..forwarded)
                    .expect("the forwarded length stays within the input")
            ),
            "the ring must track the accepted suffix after every chunk"
        );
    }
}

#[test]
fn one_oversized_write_matches_the_same_bytes_in_short_chunks() {
    let input = patterned_bytes(TAIL_CAPACITY * 4 + 3);
    let mut whole = tail_writer();
    whole
        .write_all(&input)
        .expect("the vector sink should accept the whole input");

    let mut chunked = tail_writer();
    for chunk in input.chunks(37) {
        chunked
            .write_all(chunk)
            .expect("the vector sink should accept each chunk");
    }

    assert_eq!(
        whole.retained(),
        chunked.retained(),
        "one oversized write and many short writes must retain the same suffix"
    );
    assert_eq!(
        whole.inner, input,
        "whole-write forwarding must be complete"
    );
    assert_eq!(
        chunked.inner, input,
        "chunked-write forwarding must be complete"
    );
}

#[test]
fn a_wrap_leaves_both_physical_slices_non_empty() {
    let mut writer = tail_writer();
    writer
        .write_all(&[b'x'; TAIL_CAPACITY])
        .expect("the full-capacity write should forward");
    writer
        .write_all(&[b'y'; 10])
        .expect("the wrap-causing write should forward");

    let (front_len, back_len) = {
        let (front, back) = writer.tail.as_slices();
        (front.len(), back.len())
    };
    assert!(
        front_len > 0 && back_len > 0,
        "the wrap must expose two non-empty slices, got {front_len} and {back_len}"
    );

    let mut expected = vec![b'x'; TAIL_CAPACITY - 10];
    expected.extend_from_slice(&[b'y'; 10]);
    assert_eq!(
        writer.retained(),
        expected,
        "the retained bytes must follow logical order across the seam"
    );
}

#[test]
fn retains_a_bounded_ninja_output_tail_for_failure_attribution() {
    let mut input = vec![b'x'; 256 * 1024];
    input.push(b'\n');
    input.extend_from_slice(format!("{}\n", marker(3)).as_bytes());

    let mut writer = tail_writer();
    writer
        .write_all(&input)
        .expect("large command output should forward");

    assert!(
        writer.tail_len() <= TAIL_CAPACITY,
        "Ninja failure attribution must retain a fixed-size output tail"
    );
    assert_eq!(
        writer.retained(),
        expected_suffix(&input),
        "the tail must retain exactly the final bounded suffix"
    );
    let failure = writer
        .into_failure()
        .expect("the trailing marker must survive the eviction");
    assert_eq!(
        failure.to_string(),
        marker(3),
        "the recovered marker must match the trailing line"
    );
}
