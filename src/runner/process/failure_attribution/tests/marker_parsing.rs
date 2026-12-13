//! Marker-recognition tests across writes, eviction and malformed input.

use super::support::{
    ACTION_IDENTITY, attribution, marker, marker_line, recover_after_write, recover_after_writes,
    tail_writer,
};
use rstest::rstest;
use std::io::Write;

#[test]
fn a_marker_split_at_every_offset_is_recovered() {
    let line = marker_line(3);
    let bytes = line.as_bytes();

    for split in 0..=bytes.len() {
        let (first, second) = bytes.split_at(split);
        let mut writer = tail_writer();
        writer
            .write_all(first)
            .expect("the first fragment should forward");
        writer
            .write_all(second)
            .expect("the second fragment should forward");

        assert_eq!(
            attribution(writer),
            Some(marker(3)),
            "splitting the marker at byte {split} must not change attribution"
        );
    }
}

#[test]
fn a_marker_spanning_the_ring_wrap_boundary_is_recovered() {
    let mut filler = vec![b'x'; 449];
    filler.push(b'\n');
    let line = marker_line(3);

    let mut writer = tail_writer();
    writer
        .write_all(&filler)
        .expect("the filler should forward");
    writer
        .write_all(line.as_bytes())
        .expect("the marker should forward");

    let (front_len, back_len) = {
        let (front, back) = writer.tail.as_slices();
        (front.len(), back.len())
    };
    assert!(
        front_len > 0 && back_len > 0,
        "the wrap must expose two non-empty slices, got {front_len} and {back_len}"
    );
    let retained = writer.retained();
    let marker_start = retained.len().saturating_sub(line.len());
    assert!(
        front_len > marker_start && front_len < retained.len(),
        "the physical seam must fall inside the marker: seam {front_len}, marker {marker_start}..{}",
        retained.len()
    );
    assert_eq!(attribution(writer), Some(marker(3)));
}

/// One multi-chunk scenario: the bytes written and the attribution expected.
struct SequenceCase {
    /// Human-readable scenario name for diagnostics.
    name: &'static str,
    /// Chunks written in order.
    chunks: Vec<Vec<u8>>,
    /// Attribution the writer must recover.
    expected: Option<String>,
}

/// Build the multi-chunk scenario table.
fn sequence_cases() -> Vec<SequenceCase> {
    vec![
        SequenceCase {
            name: "the later valid marker must replace the earlier one",
            chunks: vec![
                marker_line(2).into_bytes(),
                marker_line(5).into_bytes(),
                b"ordinary output\n".to_vec(),
            ],
            expected: Some(marker(5)),
        },
        SequenceCase {
            name: "a malformed line must not replace the earlier valid marker",
            chunks: vec![
                marker_line(4).into_bytes(),
                b"netsuke command-list failure: action not-a-fingerprint, entry 9\n".to_vec(),
            ],
            expected: Some(marker(4)),
        },
        SequenceCase {
            name: "invalid UTF-8 must not replace the earlier valid marker",
            chunks: vec![marker_line(4).into_bytes(), vec![0xff, 0xfe, b'\n']],
            expected: Some(marker(4)),
        },
        SequenceCase {
            name: "a final marker without a newline must still be recovered",
            chunks: vec![b"ordinary output\n".to_vec(), marker(6).into_bytes()],
            expected: Some(marker(6)),
        },
        SequenceCase {
            name: "a marker must survive eviction of only later bytes",
            chunks: vec![marker_line(7).into_bytes(), vec![b'z'; 100]],
            expected: Some(marker(7)),
        },
        SequenceCase {
            name: "a marker pushed out of the ring must not be recovered",
            chunks: vec![marker_line(7).into_bytes(), vec![b'z'; 512]],
            expected: None,
        },
    ]
}

#[test]
fn a_sequence_of_writes_has_one_outcome() {
    for case in sequence_cases() {
        let chunks = case.chunks.iter().map(Vec::as_slice).collect::<Vec<_>>();
        assert_eq!(
            recover_after_writes(&chunks),
            case.expected,
            "{}",
            case.name
        );
    }
}

/// One rejected-shape scenario: the input and why it must yield no marker.
struct RejectedCase {
    /// Human-readable rationale for the rejection.
    name: &'static str,
    /// Bytes written in one call.
    input: Vec<u8>,
}

/// Build the rejected-shape scenario table.
fn rejected_cases() -> Vec<RejectedCase> {
    let mut boundary = b"noise".to_vec();
    boundary.extend_from_slice(marker_line(3).as_bytes());
    boundary.extend_from_slice(&[b'z'; 500]);

    vec![
        RejectedCase {
            name: "a CRLF line must not parse as a marker",
            input: format!("{}\r\n", marker(3)).into_bytes(),
        },
        RejectedCase {
            name: "trailing text must not parse as a marker",
            input: format!("{} extra\n", marker(3)).into_bytes(),
        },
        RejectedCase {
            name: "a marker fragment without its prefix must not be attributed",
            input: boundary,
        },
    ]
}

#[test]
fn a_rejected_shape_yields_no_attribution() {
    for case in rejected_cases() {
        assert_eq!(recover_after_write(&case.input), None, "{}", case.name);
    }
}

#[rstest]
#[case::too_short("0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcde")]
#[case::too_long("0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef0")]
#[case::non_hex("g123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef")]
fn invalid_action_fingerprints_are_rejected(#[case] fingerprint: &str) {
    let line = format!("netsuke command-list failure: action {fingerprint}, entry 3\n");

    assert_eq!(
        recover_after_write(line.as_bytes()),
        None,
        "fingerprint {fingerprint:?} must be rejected"
    );
}

#[rstest]
#[case::zero("0")]
#[case::overflow("18446744073709551616")]
fn invalid_entry_indices_are_rejected(#[case] entry: &str) {
    let line = format!("netsuke command-list failure: action {ACTION_IDENTITY}, entry {entry}\n");

    assert_eq!(
        recover_after_write(line.as_bytes()),
        None,
        "entry {entry:?} must be rejected"
    );
}
