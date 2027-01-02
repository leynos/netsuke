//! Cases for the quoted-string and `argv` decoders.
//!
//! Each case is a fragment `strace` really writes: an escaped quote inside a
//! path, an octal byte, a truncated run, and an `argv` array with an embedded
//! space. A decoder that split on commas or quotes would misread each of them.

use super::{argv_array, decode_escaped, quoted, result_separator};
use proptest::prelude::*;
use rstest::rstest;
use std::fmt::Write as _;

#[rstest]
#[case(r#""/tmp/a\"b""#, vec![r#"/tmp/a"b"#])]
#[case(r#""/tmp/plain""#, vec!["/tmp/plain"])]
#[case(r#""/tmp/a\nb""#, vec!["/tmp/a\nb"])]
#[case(r#""/tmp/\141""#, vec!["/tmp/a"])]
#[case(r#""/tmp/\303\251""#, vec!["/tmp/é"])]
#[case(r#""/tmp/\v\f\a\b""#, vec!["/tmp/\u{0b}\u{0c}\u{07}\u{08}"])]
#[case(r#""first", "second""#, vec!["first", "second"])]
#[case(r#""unterminated"#, vec![])]
#[case("no quotes at all", vec![])]
fn quoted_runs_are_decoded(#[case] text: &str, #[case] expected: Vec<&str>) {
    let decoded = quoted(text);
    let expected_owned: Vec<String> = expected.into_iter().map(str::to_owned).collect();
    assert_eq!(
        decoded, expected_owned,
        "decoding {text:?} should yield {expected_owned:?}, got {decoded:?}"
    );
}

#[rstest]
#[case(r#"["/bin/sh", "-c", "echo hi"], 0x7ffd /* 40 vars */"#, Some(vec!["/bin/sh", "-c", "echo hi"]))]
#[case(r#"["/bin/true"], 0x5615 /* 40 vars */"#, Some(vec!["/bin/true"]))]
#[case(r#"["/bin/sh", "-c", "echo ] [ hi"], 0x0 /* 1 vars */"#, Some(vec!["/bin/sh", "-c", "echo ] [ hi"]))]
#[case(
    r#""/tmp/tool[1]", ["/tmp/tool[1]", "x"], 0x0 /* 1 vars */"#,
    Some(vec!["/tmp/tool[1]", "x"])
)]
#[case("0x7ffd /* 40 vars */", None)]
fn argv_arrays_are_decoded(#[case] text: &str, #[case] expected: Option<Vec<&str>>) {
    let decoded = argv_array(text);
    let expected_owned: Option<Vec<String>> =
        expected.map(|values| values.into_iter().map(str::to_owned).collect());
    assert_eq!(
        decoded, expected_owned,
        "decoding the arguments {text:?} should yield {expected_owned:?}, got {decoded:?}"
    );
}

#[rstest]
#[case(r"/tmp", "/tmp")]
#[case(r"/tmp/a\nb", "/tmp/a\nb")]
#[case(r"/tmp/\303\251", "/tmp/é")]
#[case(r"/tmp/a\076b", "/tmp/a>b")]
fn escaped_text_is_decoded_for_descriptor_annotations(#[case] text: &str, #[case] expected: &str) {
    let decoded = decode_escaped(text);
    assert_eq!(
        decoded, expected,
        "decoding the descriptor annotation {text:?} should yield {expected:?}, got {decoded:?}"
    );
}

#[rstest]
fn an_empty_argv_array_decodes_to_no_elements() {
    assert_eq!(
        argv_array("[], 0x7ffd /* 40 vars */"),
        Some(Vec::new()),
        "an empty argv array should decode to no elements"
    );
}

#[rstest]
#[case::single_space(") = 0", Some(2))]
#[case::padded(")  = 0", Some(3))]
#[case::descriptor_annotation("3</tmp/a>) = 4", Some(11))]
#[case::no_result("(3, \"a\")", None)]
fn result_separator_finds_the_closing_paren_result(
    #[case] tail: &str,
    #[case] expected: Option<usize>,
) {
    assert_eq!(
        result_separator(tail),
        expected,
        "the result separator of {tail:?} should be {expected:?}"
    );
}

/// Encode `bytes` as one three-digit octal escape per byte.
fn octal_escapes(bytes: &[u8]) -> String {
    let mut encoded = String::new();
    for byte in bytes {
        write!(encoded, "\\{byte:03o}").expect("writing to a String cannot fail");
    }
    encoded
}

/// Check every byte from 0 to 255 round-trips through an octal escape.
#[test]
fn every_byte_round_trips_through_an_octal_escape() {
    let bytes: Vec<u8> = (0..=255).collect();
    let encoded = octal_escapes(&bytes);
    let expected = String::from_utf8_lossy(&bytes).into_owned();
    assert_eq!(
        decode_escaped(&encoded),
        expected,
        "decode_escaped should recover every byte value from its octal escape"
    );
    assert_eq!(
        quoted(&format!("\"{encoded}\"")),
        vec![expected],
        "quoted should recover every byte value from its octal escape"
    );
}

proptest! {
    /// Check octal escapes round-trip arbitrary bytes through both decoders.
    #[test]
    fn octal_escapes_round_trip_arbitrary_bytes(
        bytes in prop::collection::vec(any::<u8>(), 1..=32),
    ) {
        let encoded = octal_escapes(&bytes);
        let expected = String::from_utf8_lossy(&bytes).into_owned();
        let decoded = decode_escaped(&encoded);
        prop_assert_eq!(
            decoded.as_str(),
            expected.as_str(),
            "decoding octal escapes should recover the original bytes"
        );
        let quoted_text = format!("\"{encoded}\"");
        prop_assert_eq!(
            quoted(&quoted_text),
            vec![expected],
            "quoted should decode the same octal escapes"
        );
    }

    /// Check brackets inside quoted strings do not steer `argv` scanning.
    #[test]
    fn quoted_brackets_do_not_steer_argv_scanning(
        program in "[A-Za-z0-9_./-]{0,8}\\[[A-Za-z0-9_./-]{0,8}\\]",
        argument in "[A-Za-z0-9_./ -]{0,12}",
    ) {
        let text = format!("\"{program}\", [\"{program}\", \"{argument}\"], 0x0");
        prop_assert_eq!(
            argv_array(&text),
            Some(vec![program, argument]),
            "quoted brackets should not open or close the argument array"
        );
    }

    /// Check plain ASCII text without escapes passes through unchanged.
    #[test]
    fn ascii_text_without_escapes_passes_through_unchanged(
        text in "[A-Za-z0-9_./ -]{0,24}",
    ) {
        let decoded = decode_escaped(&text);
        prop_assert_eq!(
            decoded.as_str(),
            text.as_str(),
            "unescaped ASCII text should pass through decode_escaped"
        );
        let quoted_text = format!("\"{text}\"");
        prop_assert_eq!(
            quoted(&quoted_text),
            vec![text],
            "unescaped ASCII text should pass through quoted"
        );
    }
}
