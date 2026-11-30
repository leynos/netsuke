//! Prove a rejection names its syntax without quoting the recipe.
//!
//! The tables bind every variant to the exact fixed text it renders, so a
//! swapped or emptied description fails even though the type system already
//! rules out quoting the command.

use super::super::posix_lexical::{DelimiterRejection, HeredocActivationRejection};
use super::{
    RejectionReason, invalid_command_error, invalid_heredoc_boundary_error,
    invalid_heredoc_delimiter_error,
};
use crate::cli_localization::build_localizer;
use crate::ir::IrGenError;
use proptest::prelude::*;
use rstest::rstest;

/// A token that must never reach the rendered message.
const SECRET: &str = "s3cr3t-value";

/// Render with an explicit source localizer, independent of the global locale.
fn render_english(error: &IrGenError) -> String {
    let IrGenError::InvalidCommand { message, .. } = error else {
        panic!("expected an invalid-command diagnostic: {error:?}");
    };
    message.render_with(build_localizer(Some("en-US")).as_ref())
}

/// Build a rejected command that embeds [`SECRET`].
fn secret_command() -> String {
    format!("echo {SECRET} `")
}

/// Check independent reason text and redaction for each rejection family.
fn assert_rejection_text(error: &IrGenError, command: &str, expected: &str) {
    let rendered = render_english(error);
    assert!(
        matches!(
            error,
            IrGenError::InvalidCommand { reason: actual, .. } if actual == &expected
        ),
        "the reason field must carry {expected:?}: {error:?}"
    );
    assert!(
        rendered.contains(expected),
        "the rendered message must name {expected:?}: {rendered}"
    );
    assert!(
        !rendered.contains(command) && !rendered.contains(SECRET),
        "the rendered message must not quote the command: {rendered}"
    );
}

/// The message must carry the reason and never the rejected command.
#[test]
fn rejection_message_omits_the_command() {
    let command = secret_command();
    let error = invalid_command_error(command.clone(), RejectionReason::UnmatchedBacktick);
    let rendered = render_english(&error);
    assert!(
        !rendered.contains(SECRET) && !rendered.contains(&command),
        "the rejection must name the syntax, not quote the command: {rendered}"
    );
    assert!(
        rendered.contains("unmatched backtick"),
        "the rejection must still name the failed syntax: {rendered}"
    );
    assert!(
        matches!(
            error,
            IrGenError::InvalidCommand { reason, .. } if reason == "unmatched backtick"
        ),
        "the reason field must carry the bounded description: {error:?}"
    );
}

/// Every variant must reach the message with its own fixed description.
///
/// The description is also asserted exactly, so swapping two variants or
/// returning a constant string fails at the table row that changed.
#[rstest]
#[case::protected_region(
    RejectionReason::MarkerInProtectedRegion,
    "recipe marker inside a protected shell region"
)]
#[case::here_string(
    RejectionReason::MarkerInHereString,
    "recipe marker inside a PowerShell here-string"
)]
#[case::raw_argument(
    RejectionReason::MarkerInRawArgument,
    "recipe marker inside raw native command arguments"
)]
#[case::escape_before_marker(
    RejectionReason::EscapeBeforeMarker,
    "escape sequence before a recipe marker"
)]
#[case::unsupported_position(
    RejectionReason::UnsupportedMarkerPosition,
    "recipe marker at an unsupported source position"
)]
#[case::unmatched_backtick(RejectionReason::UnmatchedBacktick, "unmatched backtick")]
#[case::unparseable(RejectionReason::UnparseableCommand, "unparseable shell syntax")]
#[case::ansi_c(RejectionReason::AmbiguousAnsiCQuote, "escape-bearing ANSI-C quote")]
fn every_rejection_reason_renders_its_fixed_text(
    #[case] reason: RejectionReason,
    #[case] expected: &str,
) {
    let command = secret_command();
    let error = invalid_command_error(command.clone(), reason);
    assert_rejection_text(&error, &command, expected);
}

/// Every delimiter rejection must keep its own fixed description.
#[rstest]
#[case::missing(
    DelimiterRejection::MissingDelimiter,
    "unsupported heredoc delimiter syntax: missing delimiter"
)]
#[case::unclosed_quote(
    DelimiterRejection::UnclosedQuote,
    "unsupported heredoc delimiter syntax: unclosed quote"
)]
#[case::trailing_backslash(
    DelimiterRejection::TrailingBackslash,
    "unsupported heredoc delimiter syntax: trailing backslash"
)]
#[case::line_continuation(
    DelimiterRejection::LineContinuation,
    "unsupported heredoc delimiter syntax: line continuation"
)]
#[case::expansion(
    DelimiterRejection::UnsupportedExpansion,
    "unsupported heredoc delimiter syntax: expansion"
)]
#[case::command_substitution(
    DelimiterRejection::UnsupportedCommandSubstitution,
    "unsupported heredoc delimiter syntax: command substitution"
)]
#[case::rendered_delimiter(
    DelimiterRejection::RenderedDelimiterInvalid,
    "unsupported heredoc delimiter syntax: rendered delimiter"
)]
fn every_delimiter_rejection_renders_its_fixed_text(
    #[case] reason: DelimiterRejection,
    #[case] expected: &str,
) {
    let command = format!("cat <<{SECRET}\nbody\n");
    let error = invalid_heredoc_delimiter_error(command.clone(), reason);
    assert_rejection_text(&error, &command, expected);
}

#[rstest]
#[case::foreign_frame(
    HeredocActivationRejection::ForeignFrame,
    "unsupported heredoc boundary: declaration and command line span regions"
)]
#[case::backtick(
    HeredocActivationRejection::BacktickNewline,
    "unsupported heredoc boundary: command substitution newline"
)]
#[case::arithmetic(
    HeredocActivationRejection::ArithmeticNewline,
    "unsupported heredoc boundary: arithmetic expansion newline"
)]
#[case::parameter_expansion(
    HeredocActivationRejection::ParameterExpansionNewline,
    "unsupported heredoc boundary: parameter expansion newline"
)]
fn every_boundary_rejection_renders_its_fixed_text(
    #[case] reason: HeredocActivationRejection,
    #[case] expected: &str,
) {
    let command = secret_command();
    let error = invalid_heredoc_boundary_error(command.clone(), reason);
    assert_rejection_text(&error, &command, expected);
}

/// A token that also occurs inside the fixed reason is not a disclosure.
///
/// `"back"` occurs in `"unmatched backtick"`, so a test cannot assert its
/// absence from the message. It can still assert that the command is
/// absent and that the fixed reason supplies the only occurrence.
#[test]
fn a_token_shared_with_the_reason_is_not_disclosed() {
    let token = "back";
    let command = format!("echo {token} `");
    let error = invalid_command_error(command.clone(), RejectionReason::UnmatchedBacktick);
    let rendered = render_english(&error);
    assert!(
        !rendered.contains(&command),
        "the rejection must not quote the command: {rendered}"
    );
    assert!(
        matches!(
            error,
            IrGenError::InvalidCommand { reason, .. } if reason == "unmatched backtick"
        ),
        "the reason field must carry the bounded description: {error:?}"
    );
    assert_eq!(
        rendered.matches(token).count(),
        "unmatched backtick".matches(token).count(),
        "the token must not add an occurrence beyond the fixed reason: {rendered}"
    );
}

proptest! {
    /// Never quote a token embedded in a rejected command.
    ///
    /// The named tests are the readable examples; this property covers
    /// arbitrary token text, including characters that a naive formatter
    /// might treat as markup. A fixed sentinel keeps a generated token from
    /// colliding with fixed words in the reason, which would make an
    /// absence assertion fail without any disclosure.
    #[test]
    fn rejection_never_quotes_a_token_from_the_command(token in "[a-z0-9]{4,12}") {
        let secret = format!("netsuke-secret-{token}");
        let command = format!("echo {secret} `");
        let error = invalid_command_error(command.clone(), RejectionReason::UnmatchedBacktick);
        let rendered = render_english(&error);
        prop_assert!(!rendered.contains(&secret), "the token leaked: {rendered}");
        prop_assert!(!rendered.contains(&command), "the command leaked: {rendered}");
        prop_assert!(rendered.contains("unmatched backtick"));
    }
}
