//! Cases for the quoted-string and `argv` decoders.
//!
//! Each case is a fragment `strace` really writes: an escaped quote inside a
//! path, an octal byte, a truncated run, and an `argv` array with an embedded
//! space. A decoder that split on commas or quotes would misread each of them.

use super::{argv_array, decode_escaped, quoted, result_separator};
use rstest::rstest;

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
