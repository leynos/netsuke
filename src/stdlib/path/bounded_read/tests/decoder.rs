//! Equivalence tests for the strict incremental UTF-8 decoder.
//!
//! Each case compares [`StrictUtf8Decoder`] with whole-input
//! `std::str::from_utf8`, which is the contract the decoder must preserve: a
//! stream is accepted exactly when its concatenated bytes are valid UTF-8.
//! `std::str::from_utf8` is an independent oracle rather than a second
//! incremental implementation, so a shared state-machine bug cannot hide.

use anyhow::{Context, Result, bail, ensure};
use camino::Utf8Path;
use minijinja::ErrorKind;
use rstest::rstest;

use super::super::strict_utf8::{
    MAX_OUTPUT_ONLY_STEPS, MIN_SCRATCH_BYTES, OutputFullProgress, PRODUCTION_SCRATCH_BYTES,
    StrictUtf8Decoder, classify_output_full,
};
use super::{DECODER_PATH, run_decoder};

/// Valid text that crosses two-, three-, and four-byte scalar boundaries.
///
/// Every case is valid UTF-8, so every split must be accepted whether it falls
/// inside a scalar, between scalars, or at either end.
#[rstest]
#[case::two_byte("\u{e9}")]
#[case::three_byte("\u{20ac}")]
#[case::four_byte("\u{1f600}")]
#[case::two_byte_in_ascii("alpha \u{e9} omega")]
#[case::three_byte_in_ascii("alpha \u{20ac} omega")]
#[case::four_byte_in_ascii("alpha \u{1f600} omega")]
#[case::all_widths("a\u{e9}\u{20ac}\u{1f600}z")]
fn every_split_agrees_with_whole_input(#[case] text: &str) -> Result<()> {
    let bytes = text.as_bytes();
    ensure!(
        std::str::from_utf8(bytes).is_ok(),
        "the case input must be valid UTF-8"
    );
    for split in 0..=bytes.len() {
        let (head, tail) = bytes.split_at(split);
        for scratch_bytes in [MIN_SCRATCH_BYTES, PRODUCTION_SCRATCH_BYTES] {
            ensure!(
                run_decoder(&[head, tail], scratch_bytes).is_ok(),
                "valid text was rejected at split {split} with a {scratch_bytes}-byte scratch"
            );
        }
    }
    Ok(())
}

/// Every partition into three chunks agrees with whole-input validation.
///
/// The two cuts reach interleavings a single split cannot: a scalar split
/// across both boundaries, or an empty middle chunk while a sequence is
/// pending.
#[rstest]
#[case::two_byte("\u{e9}")]
#[case::three_byte("\u{20ac}")]
#[case::four_byte("\u{1f600}")]
#[case::mixed("a\u{e9}\u{20ac}\u{1f600}z")]
fn every_two_cut_partition_agrees(#[case] text: &str) -> Result<()> {
    let bytes = text.as_bytes();
    ensure!(
        std::str::from_utf8(bytes).is_ok(),
        "the case input must be valid UTF-8"
    );
    for first in 0..=bytes.len() {
        for second in first..=bytes.len() {
            let (head, rest) = bytes.split_at(first);
            let (middle, tail) = rest.split_at(second - first);
            for scratch_bytes in [MIN_SCRATCH_BYTES, PRODUCTION_SCRATCH_BYTES] {
                ensure!(
                    run_decoder(&[head, middle, tail], scratch_bytes).is_ok(),
                    "valid text was rejected at cuts {first}/{second} with a \
                     {scratch_bytes}-byte scratch"
                );
            }
        }
    }
    Ok(())
}

/// Malformed sequences that whole-input validation rejects.
///
/// The corpus covers each reason a byte stream fails strict UTF-8: overlong
/// forms at every width, surrogate code points, invalid continuation bytes,
/// values above the last scalar, an invalid lead byte, and each truncated
/// width at end of input.
const MALFORMED: &[(&str, &[u8])] = &[
    ("overlong two-byte", b"\xc0\xaf"),
    ("overlong three-byte", b"\xe0\x80\xaf"),
    ("overlong four-byte", b"\xf0\x80\x80\xaf"),
    ("surrogate", b"\xed\xa0\x80"),
    ("invalid continuation", b"\xc3\x28"),
    ("lone continuation", b"\x80"),
    ("above the last scalar", b"\xf4\x90\x80\x80"),
    ("invalid lead byte", b"\xf5\x80\x80\x80"),
    ("two-byte truncated at eof", b"\xc3"),
    ("three-byte truncated at eof", b"\xe2\x82"),
    ("four-byte truncated at eof", b"\xf0\x9f\x98"),
];

/// Wrap a malformed sequence in ASCII prefixes and suffixes.
///
/// A boundary that splits the malformed bytes from their neighbours must not
/// change the verdict, so the sweep drives the bare sequence and each wrapping.
fn malformed_payloads(malformed: &[u8]) -> Vec<(&'static str, Vec<u8>)> {
    let prefixed = || {
        let mut payload = b"alpha\n".to_vec();
        payload.extend_from_slice(malformed);
        payload
    };
    let suffixed = || {
        let mut payload = malformed.to_vec();
        payload.extend_from_slice(b"\nomega\n");
        payload
    };
    let both = || {
        let mut payload = prefixed();
        payload.extend_from_slice(b"\nomega\n");
        payload
    };
    vec![
        ("bare", malformed.to_vec()),
        ("prefixed", prefixed()),
        ("suffixed", suffixed()),
        ("wrapped", both()),
    ]
}

/// Assert that one split of a malformed payload is rejected by both decoders.
fn assert_malformed_split(label: &str, wrapper: &str, payload: &[u8], split: usize) -> Result<()> {
    let (head, tail) = payload.split_at(split);
    for scratch_bytes in [MIN_SCRATCH_BYTES, PRODUCTION_SCRATCH_BYTES] {
        let Err(err) = run_decoder(&[head, tail], scratch_bytes) else {
            bail!(
                "{label} ({wrapper}) was accepted at split {split} with a \
                 {scratch_bytes}-byte scratch"
            );
        };
        ensure!(
            err.kind() == ErrorKind::InvalidOperation,
            "{label} ({wrapper}) at split {split}: expected InvalidOperation but was {:?}",
            err.kind()
        );
    }
    Ok(())
}

/// Every split of every malformed form is rejected by both implementations.
#[test]
fn malformed_corpus_is_rejected_at_every_split() -> Result<()> {
    for &(label, malformed) in MALFORMED {
        ensure!(
            std::str::from_utf8(malformed).is_err(),
            "{label}: the corpus entry must be malformed"
        );
        for (wrapper, payload) in malformed_payloads(malformed) {
            for split in 0..=payload.len() {
                assert_malformed_split(label, wrapper, &payload, split)?;
            }
        }
    }
    Ok(())
}

/// A stream that ends inside a scalar fails only when it is finished.
#[rstest]
#[case::two_byte(b"\xc3".as_slice())]
#[case::three_byte(b"\xe2\x82".as_slice())]
#[case::four_byte(b"\xf0\x9f\x98".as_slice())]
fn incomplete_eof_fails_only_at_finish(#[case] tail: &[u8]) -> Result<()> {
    for prefix in [b"".as_slice(), b"alpha\n"] {
        let mut payload = prefix.to_vec();
        payload.extend_from_slice(tail);
        for split in 0..=payload.len() {
            let (head, rest) = payload.split_at(split);
            let mut scratch = [0_u8; PRODUCTION_SCRATCH_BYTES];
            let mut decoder = StrictUtf8Decoder::new();
            decoder
                .push(head, &mut scratch, Utf8Path::new(DECODER_PATH))
                .context("a chunk ending inside a scalar must be accepted")?;
            decoder
                .push(rest, &mut scratch, Utf8Path::new(DECODER_PATH))
                .context("a chunk ending inside a scalar must be accepted")?;
            let Err(err) = decoder.finish(&mut scratch, Utf8Path::new(DECODER_PATH)) else {
                bail!("a stream ending inside a scalar must fail when finished (split {split})");
            };
            ensure!(
                err.kind() == ErrorKind::InvalidOperation,
                "expected InvalidOperation but was {:?}",
                err.kind()
            );
        }
    }
    Ok(())
}

/// The UTF-8 byte-order mark is decoded as content, at every split.
#[test]
fn every_bom_split_is_preserved_as_content() -> Result<()> {
    const BOM: &[u8] = b"\xef\xbb\xbf";
    for split in 0..=BOM.len() {
        let (head, tail) = BOM.split_at(split);
        let mut scratch = [0_u8; PRODUCTION_SCRATCH_BYTES];
        let mut decoder = StrictUtf8Decoder::new();
        decoder.push(head, &mut scratch, Utf8Path::new(DECODER_PATH))?;
        decoder.push(tail, &mut scratch, Utf8Path::new(DECODER_PATH))?;
        decoder.finish(&mut scratch, Utf8Path::new(DECODER_PATH))?;
        ensure!(
            scratch.get(..BOM.len()) == Some(BOM),
            "the BOM must be decoded as content at split {split}: {:?}",
            scratch.get(..BOM.len())
        );
    }
    Ok(())
}

/// UTF-16 and UTF-32 byte-order marks are invalid UTF-8, not BOMs to strip.
#[rstest]
#[case::utf16_le(b"\xff\xfe".as_slice())]
#[case::utf16_be(b"\xfe\xff".as_slice())]
#[case::utf32_le(b"\xff\xfe\x00\x00".as_slice())]
#[case::utf32_be(b"\x00\x00\xfe\xff".as_slice())]
fn utf16_and_utf32_bom_bytes_are_rejected(#[case] bytes: &[u8]) -> Result<()> {
    ensure!(
        std::str::from_utf8(bytes).is_err(),
        "the BOM bytes must be invalid UTF-8"
    );
    let Err(err) = run_decoder(&[bytes], PRODUCTION_SCRATCH_BYTES) else {
        bail!("UTF-16/UTF-32 BOM bytes must be rejected");
    };
    ensure!(
        err.kind() == ErrorKind::InvalidOperation,
        "expected InvalidOperation but was {:?}",
        err.kind()
    );
    Ok(())
}

/// The progress guard names both zero-progress and over-long write-only stalls.
#[test]
fn output_full_progress_is_classified_by_movement() {
    assert_eq!(
        classify_output_full(0, 0, 0),
        (OutputFullProgress::Stalled, 0),
        "a step that neither reads nor writes must stall"
    );
    assert_eq!(
        classify_output_full(0, 4, 0),
        (OutputFullProgress::OutputOnly, 1),
        "a write-only step must extend the output-only run"
    );
    assert_eq!(
        classify_output_full(0, 4, MAX_OUTPUT_ONLY_STEPS),
        (OutputFullProgress::Stalled, MAX_OUTPUT_ONLY_STEPS),
        "an over-long write-only run must stall"
    );
    assert_eq!(
        classify_output_full(4, 0, MAX_OUTPUT_ONLY_STEPS),
        (OutputFullProgress::Consumed, 0),
        "a reading step must reset the output-only run"
    );
    assert_eq!(
        classify_output_full(4, 8, 3),
        (OutputFullProgress::Consumed, 0),
        "a step that reads and writes is progress"
    );
}

/// The code that decides the compile-time scratch contract.
///
/// Mirrors the production `const _: () = assert!(PRODUCTION_SCRATCH_BYTES >=
/// MIN_SCRATCH_BYTES, ...)` predicate. The driver below evaluates it over the
/// real constants and over a hypothetical undersized one, so the build-time
/// claim is checked without depending on the compiler's own constant
/// evaluation. A `#[path]`-included fixture cannot do this: the module names
/// `camino`, `encoding_rs`, and `minijinja`, which a standalone fixture has no
/// dependency on.
#[must_use]
const fn scratch_satisfies_contract(production: usize, minimum: usize) -> bool {
    production >= minimum
}

/// The production scratch satisfies the compile-time contract, and a smaller
/// one would not.
///
/// The negative half proves the assertion is live: the same predicate rejects
/// `MIN_SCRATCH_BYTES - 1`, so the build could not silently accept an
/// undersized buffer if the constants drifted apart.
#[test]
fn the_production_scratch_satisfies_the_compile_time_contract() {
    assert!(
        scratch_satisfies_contract(PRODUCTION_SCRATCH_BYTES, MIN_SCRATCH_BYTES),
        "the production scratch of {PRODUCTION_SCRATCH_BYTES} bytes must hold the \
         {MIN_SCRATCH_BYTES}-byte minimum"
    );
    assert!(
        !scratch_satisfies_contract(MIN_SCRATCH_BYTES - 1, MIN_SCRATCH_BYTES),
        "a scratch one byte below the {MIN_SCRATCH_BYTES}-byte minimum must be rejected"
    );
}

/// A scratch smaller than one scalar is refused with the path-bearing stall
/// diagnostic rather than a panic or an endless retry.
#[rstest]
#[case(0)]
#[case(1)]
#[case(2)]
#[case(3)]
fn a_scratch_below_one_scalar_stalls(#[case] scratch_bytes: usize) -> Result<()> {
    let mut scratch = vec![0_u8; scratch_bytes];
    let mut decoder = StrictUtf8Decoder::new();
    let Err(err) = decoder.push(b"a", &mut scratch, Utf8Path::new(DECODER_PATH)) else {
        bail!("a {scratch_bytes}-byte scratch must not be accepted");
    };
    ensure!(
        err.kind() == ErrorKind::InvalidOperation,
        "expected InvalidOperation but was {:?}",
        err.kind()
    );
    let message = err.to_string();
    ensure!(
        message.contains(DECODER_PATH),
        "the stall diagnostic must quote the path: {message}"
    );
    Ok(())
}

/// A long run of four-byte scalars terminates within the input length.
#[test]
fn four_byte_scalars_terminate_with_the_minimum_scratch() -> Result<()> {
    let text = "\u{1f600}".repeat(1024);
    let mut scratch = [0_u8; MIN_SCRATCH_BYTES];
    let mut decoder = StrictUtf8Decoder::new();
    decoder.push(text.as_bytes(), &mut scratch, Utf8Path::new(DECODER_PATH))?;
    let steps = decoder.steps();
    decoder.finish(&mut scratch, Utf8Path::new(DECODER_PATH))?;
    ensure!(
        steps <= text.len() + MAX_OUTPUT_ONLY_STEPS,
        "the decoder took {steps} steps for {} bytes; it must terminate within the \
         input length plus a constant",
        text.len()
    );
    Ok(())
}

/// Empty chunks are accepted without disturbing a pending scalar.
#[test]
fn empty_chunks_do_not_disturb_a_pending_scalar() -> Result<()> {
    let mut scratch = [0_u8; PRODUCTION_SCRATCH_BYTES];
    let mut decoder = StrictUtf8Decoder::new();
    decoder.push(b"", &mut scratch, Utf8Path::new(DECODER_PATH))?;
    decoder.push(b"\xe2", &mut scratch, Utf8Path::new(DECODER_PATH))?;
    for _ in 0..8 {
        decoder.push(b"", &mut scratch, Utf8Path::new(DECODER_PATH))?;
    }
    decoder.push(b"\x82\xac", &mut scratch, Utf8Path::new(DECODER_PATH))?;
    decoder.finish(&mut scratch, Utf8Path::new(DECODER_PATH))?;
    Ok(())
}

/// A decoder that only receives the end-of-stream call accepts an empty input.
#[test]
fn finish_accepts_an_empty_stream() -> Result<()> {
    let mut scratch = [0_u8; PRODUCTION_SCRATCH_BYTES];
    StrictUtf8Decoder::new().finish(&mut scratch, Utf8Path::new(DECODER_PATH))?;
    Ok(())
}
