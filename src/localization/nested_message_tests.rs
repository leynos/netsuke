//! Verify deferred nested messages and the existing typed argument builders.

use super::{keys, message};
use crate::cli_localization::build_localizer;
use rstest::rstest;
use test_support::fluent::normalize_fluent_isolates;

#[test]
fn one_message_uses_each_supplied_localizer_for_both_lookups() {
    let nested = message(keys::IR_INVALID_COMMAND).with_message(
        "reason",
        message(keys::IR_INVALID_COMMAND_REASON_UNMATCHED_BACKTICK),
    );
    let english = build_localizer(Some("en-US"));
    let french = build_localizer(Some("fr"));
    assert_eq!(
        normalize_fluent_isolates(&nested.render_with(english.as_ref())),
        "Invalid command interpolation: unmatched backtick.",
        "the source localizer must render both the sentence and reason"
    );
    assert_eq!(
        normalize_fluent_isolates(&nested.render_with(french.as_ref())),
        "Interpolation de commande non valide : accent grave non apparié.",
        "rendering the same message again must use the new localizer throughout"
    );
}

#[test]
fn rtl_nested_argument_keeps_fluent_isolates() {
    let arabic = build_localizer(Some("ar"));
    let reason = message(keys::IR_INVALID_COMMAND_REASON_UNMATCHED_BACKTICK);
    let rendered = message(keys::IR_INVALID_COMMAND)
        .with_message("reason", reason.clone())
        .render_with(arabic.as_ref());
    let isolated = format!("\u{2068}{}\u{2069}", reason.render_with(arabic.as_ref()));
    assert!(
        rendered.contains(&isolated),
        "the raw Arabic message must isolate its nested argument: {rendered:?}"
    );
}

#[rstest]
#[case::singular(1, "Processed 1 file.", "Processed 1 files.")]
#[case::plural(2, "Processed 2 files.", "Processed 2 files.")]
fn existing_builders_keep_numeric_and_text_semantics(
    #[case] count: usize,
    #[case] numeric: &str,
    #[case] text: &str,
) {
    let english = build_localizer(Some("en-US"));
    let counted = message(keys::EXAMPLE_FILES_PROCESSED)
        .with_count("count", count)
        .render_with(english.as_ref());
    let textual = message(keys::EXAMPLE_FILES_PROCESSED)
        .with_arg("count", count)
        .render_with(english.as_ref());
    assert_eq!(
        normalize_fluent_isolates(&counted),
        numeric,
        "with_count must preserve Fluent's numeric plural selection"
    );
    assert_eq!(
        normalize_fluent_isolates(&textual),
        text,
        "with_arg must retain its eager string conversion"
    );
}
