//! Marker-recognition tests across writes, eviction and malformed input.

use super::support::{ACTION_IDENTITY, attribution, marker, marker_line, tail_writer};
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

#[test]
fn the_last_valid_marker_line_wins() {
    let mut writer = tail_writer();
    writer
        .write_all(marker_line(2).as_bytes())
        .expect("the first marker should forward");
    writer
        .write_all(marker_line(5).as_bytes())
        .expect("the second marker should forward");
    writer
        .write_all(b"ordinary output\n")
        .expect("ordinary output should forward");

    assert_eq!(attribution(writer), Some(marker(5)));
}

#[test]
fn a_malformed_line_after_a_valid_marker_does_not_replace_it() {
    let mut writer = tail_writer();
    writer
        .write_all(marker_line(4).as_bytes())
        .expect("the valid marker should forward");
    writer
        .write_all(b"netsuke command-list failure: action not-a-fingerprint, entry 9\n")
        .expect("the malformed line should forward");

    assert_eq!(attribution(writer), Some(marker(4)));
}

#[test]
fn invalid_utf8_after_a_valid_marker_does_not_replace_it() {
    let mut writer = tail_writer();
    writer
        .write_all(marker_line(4).as_bytes())
        .expect("the valid marker should forward");
    writer
        .write_all(&[0xff, 0xfe, b'\n'])
        .expect("invalid UTF-8 should still forward");

    assert_eq!(attribution(writer), Some(marker(4)));
}

#[test]
fn a_final_marker_without_a_newline_is_recovered() {
    let mut writer = tail_writer();
    writer
        .write_all(b"ordinary output\n")
        .expect("ordinary output should forward");
    writer
        .write_all(marker(6).as_bytes())
        .expect("the unterminated marker should forward");

    assert_eq!(attribution(writer), Some(marker(6)));
}

#[test]
fn a_marker_survives_partial_eviction() {
    let mut writer = tail_writer();
    writer
        .write_all(marker_line(7).as_bytes())
        .expect("the marker should forward");
    writer
        .write_all(&[b'z'; 100])
        .expect("the trailing output should forward");

    assert_eq!(attribution(writer), Some(marker(7)));
}

#[test]
fn a_marker_is_dropped_after_full_eviction() {
    let mut writer = tail_writer();
    writer
        .write_all(marker_line(7).as_bytes())
        .expect("the marker should forward");
    writer
        .write_all(&[b'z'; 512])
        .expect("the evicting output should forward");

    assert!(
        attribution(writer).is_none(),
        "a marker pushed out of the ring must not be recovered"
    );
}

#[test]
fn a_marker_fragment_exposed_at_the_oldest_boundary_is_rejected() {
    let mut input = b"noise".to_vec();
    input.extend_from_slice(marker_line(3).as_bytes());
    input.extend_from_slice(&[b'z'; 500]);

    let mut writer = tail_writer();
    writer
        .write_all(&input)
        .expect("the combined input should forward");

    assert!(
        attribution(writer).is_none(),
        "a marker fragment without its prefix must not be attributed"
    );
}

#[test]
fn a_crlf_terminated_marker_is_rejected() {
    let mut writer = tail_writer();
    writer
        .write_all(format!("{}\r\n", marker(3)).as_bytes())
        .expect("the CRLF marker should forward");

    assert!(
        attribution(writer).is_none(),
        "a CRLF line must not parse as a marker"
    );
}

#[test]
fn trailing_text_after_the_entry_index_is_rejected() {
    let mut writer = tail_writer();
    writer
        .write_all(format!("{} extra\n", marker(3)).as_bytes())
        .expect("the trailing-text line should forward");

    assert!(
        attribution(writer).is_none(),
        "trailing text must not parse as a marker"
    );
}

#[rstest]
#[case::too_short("0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcde")]
#[case::too_long("0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef0")]
#[case::non_hex("g123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef")]
fn invalid_action_fingerprints_are_rejected(#[case] fingerprint: &str) {
    let line = format!("netsuke command-list failure: action {fingerprint}, entry 3\n");
    let mut writer = tail_writer();
    writer
        .write_all(line.as_bytes())
        .expect("the malformed fingerprint should forward");

    assert!(
        attribution(writer).is_none(),
        "fingerprint {fingerprint:?} must be rejected"
    );
}

#[rstest]
#[case::zero("0")]
#[case::overflow("18446744073709551616")]
fn invalid_entry_indices_are_rejected(#[case] entry: &str) {
    let line = format!("netsuke command-list failure: action {ACTION_IDENTITY}, entry {entry}\n");
    let mut writer = tail_writer();
    writer
        .write_all(line.as_bytes())
        .expect("the invalid entry should forward");

    assert!(
        attribution(writer).is_none(),
        "entry {entry:?} must be rejected"
    );
}
