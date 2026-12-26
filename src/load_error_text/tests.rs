//! Pin which parts of a configuration error may add lines to the report.

use std::{error::Error, path::PathBuf, sync::Arc};

use ortho_config::{OrthoError, figment, toml};
use proptest::prelude::*;
use rstest::rstest;

use super::render_config_error;
use crate::terminal_text::terminal_safe;

/// Build a file error for `path` with the given cause.
fn file_error(path: &str, source: impl Error + Send + Sync + 'static) -> OrthoError {
    OrthoError::File {
        path: PathBuf::from(path),
        source: Box::new(source),
    }
}

/// Parse an invalid document and return the parser's error.
fn toml_error(document: &str) -> toml::de::Error {
    toml::from_str::<toml::Value>(document).expect_err("the document must be invalid")
}

/// Build a validation error carrying `message`.
fn validation(message: &str) -> OrthoError {
    OrthoError::Validation {
        key: "jobs".to_owned(),
        message: message.to_owned(),
    }
}

/// Aggregate the given errors in order.
fn aggregate(errors: Vec<OrthoError>) -> OrthoError {
    OrthoError::aggregate(errors.into_iter().map(Arc::new))
}

/// Build a `figment` chain of two errors.
fn figment_chain(first: &str, second: &str) -> figment::Error {
    figment::Error::from(second.to_owned()).chain(figment::Error::from(first.to_owned()))
}

/// Ordinary text renders exactly as the library displays it, so the framing
/// written here cannot drift from the dependency's.
#[rstest]
#[case::toml(file_error("a.toml", toml_error("jobs = = 4\n")))]
#[case::toml_at_end(file_error("a.toml", toml_error("jobs =")))]
#[case::io(file_error("a.toml", std::io::Error::other("missing")))]
#[case::figment_file(file_error("a.toml", figment_chain("first", "second")))]
#[case::merge(OrthoError::Merge { source: Box::new(figment_chain("first", "second")) })]
#[case::gathering(OrthoError::Gathering(Box::new(figment_chain("first", "second"))))]
#[case::validation(validation("must be positive"))]
#[case::aggregate(aggregate(vec![
    file_error("a.toml", toml_error("jobs = = 4\n")),
    validation("must be positive"),
]))]
fn ordinary_errors_render_as_displayed(#[case] error: OrthoError) {
    let rendered = render_config_error(&error);
    assert_eq!(
        rendered,
        error.to_string(),
        "framing must match the library"
    );
}

/// An aggregate keeps one member per line when a member carries a line break.
#[test]
fn contaminated_aggregate_member_stays_on_its_line() {
    let error = aggregate(vec![
        file_error("a\nb", std::io::Error::other("c\u{1b}d")),
        validation("e\n3: forged"),
    ]);
    assert_eq!(
        render_config_error(&error),
        concat!(
            "multiple configuration errors:\n",
            r"1: Configuration file error in 'a\nb': c\u{1b}d",
            "\n",
            r"2: Validation failed for 'jobs': e\n3: forged",
        ),
        "only the library's breaks may survive"
    );
}

/// Each error of a `figment` chain keeps its own line and no more.
#[test]
fn figment_chain_members_cannot_add_lines() {
    let error = OrthoError::Merge {
        source: Box::new(figment_chain("a\nforged", "b\rforged")),
    };
    assert_eq!(
        render_config_error(&error),
        concat!(
            r"Failed to merge CLI with configuration: a\nforged",
            "\n",
            r"b\rforged",
        ),
        "one line per chained error"
    );
}

/// Escaping widens the source line, so the caret moves with the text it marks.
#[rstest]
#[case::control_before(
    "a = \"\u{202e}\" x\n",
    concat!(r#"1 | a = "\u{202e}" x"#, "\n  |                ^\n")
)]
#[case::tab_before(
    "\ta = = 1\n",
    concat!(r"1 | \ta = = 1", "\n  |       ^\n")
)]
#[case::crlf("jobs = = 4\r\n", "1 | jobs = = 4\n  |        ^\n")]
#[case::control_marked(
    "a = \u{1b}\n",
    concat!(r"1 | a = \u{1b}", "\n  |     ^^^^^^\n")
)]
// The parser draws one caret for each byte of the marked text.
#[case::multibyte_control_marked(
    "\"\u{202e}\" = 1\n\"\u{202e}\" = 2\n",
    concat!(r#"2 | "\u{202e}" = 2"#, "\n  | ^^^^^^^^^^\n")
)]
#[case::multibyte_letter_marked(
    "\"\u{e9}\" = 1\n\"\u{e9}\" = 2\n",
    "2 | \"\u{e9}\" = 2\n  | ^^^\n"
)]
fn caret_follows_the_escaped_source_line(#[case] document: &str, #[case] expected: &str) {
    let error = file_error("a.toml", toml_error(document));
    let rendered = render_config_error(&error);
    assert!(
        rendered.contains(expected),
        "expected {expected:?} in {rendered:?}"
    );
}

/// An error without a source excerpt, whose message is free text, is one line.
#[test]
fn message_without_an_excerpt_cannot_add_lines() {
    let cause = <toml::de::Error as serde::de::Error>::custom("duplicate `a\nforged`");
    let error = file_error("a.toml", cause);
    assert_eq!(
        render_config_error(&error),
        concat!(
            r"Configuration file error in 'a.toml': duplicate `a\nforged`",
            "\n"
        ),
        "a free-text message must stay on one line"
    );
}

/// A key holding a decoded newline cannot forge a line through the parser.
#[test]
fn duplicate_key_with_a_newline_cannot_add_lines() {
    let document = "\"a\\nforged\" = 1\n\"a\\nforged\" = 2\n";
    let rendered = render_config_error(&file_error("a.toml", toml_error(document)));
    assert_eq!(rendered.matches('\n').count(), 5, "got {rendered:?}");
}

/// Text that a TOML basic string may hold literally, weighted towards the
/// multi-byte controls that escaping widens.
fn literal_key() -> impl Strategy<Value = String> {
    let is_literal =
        |character: &char| !matches!(character, '\0'..='\u{1f}' | '"' | '\\' | '\u{7f}');
    let character = prop_oneof![
        any::<char>().prop_filter("must be literal in a basic string", is_literal),
        prop::sample::select(vec![
            'a',
            '\u{85}',
            '\u{e9}',
            '\u{202e}',
            '\u{2066}',
            '\u{1f600}'
        ]),
    ];
    prop::collection::vec(character, 0..16).prop_map(|characters| characters.into_iter().collect())
}

/// Arbitrary text, weighted towards the characters a terminal acts upon.
fn hostile_text() -> impl Strategy<Value = String> {
    let character = prop_oneof![
        any::<char>(),
        prop::sample::select(vec![
            '\n', '\r', '\t', '\u{1b}', '\u{85}', '\u{9b}', '\u{202e}', '\u{2066}', '"', '^', '|',
        ]),
    ];
    prop::collection::vec(character, 0..48).prop_map(|characters| characters.into_iter().collect())
}

proptest! {
    /// The carets cover the whole escaped key that the parser marks, and
    /// nothing after it, whatever the key's characters occupy in bytes.
    #[test]
    fn carets_cover_exactly_the_marked_key(key in literal_key()) {
        let document = format!("\"{key}\" = 1\n\"{key}\" = 2\n");
        let rendered = render_config_error(&file_error("a.toml", toml_error(&document)));

        let shown = terminal_safe(&key);
        let carets = "^".repeat(shown.chars().count() + 2);
        let expected = format!("\n2 | \"{shown}\" = 2\n  | {carets}\n");
        prop_assert!(rendered.contains(&expected), "expected {:?} in {:?}", expected, rendered);
    }

    /// Whatever the path and value hold, the report has no terminal control
    /// and its line count is fixed by its shape: the aggregate heading, one
    /// break between each of its three members, and the five that end the
    /// lines of a TOML excerpt.
    #[test]
    fn line_count_does_not_depend_on_project_text(
        path in hostile_text(),
        value in hostile_text(),
    ) {
        let error = aggregate(vec![
            file_error(&path, std::io::Error::other(value.clone())),
            validation(&value),
            file_error(&path, toml_error(&format!("jobs = = {value}\n"))),
        ]);

        let rendered = render_config_error(&error);

        prop_assert_eq!(rendered.matches('\n').count(), 8, "got {:?}", rendered);
        let is_raw_control = |character: char| matches!(
            character,
            '\0'..='\u{9}'
                | '\u{b}'..='\u{1f}'
                | '\u{7f}'..='\u{9f}'
                | '\u{61c}' | '\u{200e}' | '\u{200f}'
                | '\u{202a}'..='\u{202e}'
                | '\u{2066}'..='\u{2069}'
        );
        prop_assert!(!rendered.chars().any(is_raw_control), "got {:?}", rendered);
    }
}
