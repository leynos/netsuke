//! Cover every bounded rejection under every translated diagnostic locale.

use super::super::posix_lexical::{DelimiterRejection, HeredocActivationRejection};
use super::{
    RejectionReason, invalid_command_error, invalid_heredoc_boundary_error,
    invalid_heredoc_delimiter_error,
};
use crate::cli_localization::build_localizer;
use crate::ir::IrGenError;
use crate::locale_catalogues::SUPPORTED_LOCALES;
use crate::localization::{message, set_localizer_for_tests};
use ortho_config::Localizer;
use std::sync::Arc;

/// A secret sentinel that cannot overlap a translated syntax description.
const SECRET: &str = "netsuke-secret-7c894f26";
/// Retain the rejected recipe so the sweep can detect accidental disclosure.
const COMMAND: &str = "echo netsuke-secret-7c894f26 `";

/// Construct every rejection through its production constructor.
fn rejection_cases() -> Vec<(IrGenError, &'static str)> {
    let general = [
        RejectionReason::MarkerInProtectedRegion,
        RejectionReason::MarkerInHereString,
        RejectionReason::MarkerInRawArgument,
        RejectionReason::EscapeBeforeMarker,
        RejectionReason::UnsupportedMarkerPosition,
        RejectionReason::UnmatchedBacktick,
        RejectionReason::UnparseableCommand,
        RejectionReason::AmbiguousAnsiCQuote,
    ]
    .map(|reason| {
        (
            invalid_command_error(COMMAND.into(), reason),
            reason.message_key(),
        )
    });
    let delimiters = [
        DelimiterRejection::MissingDelimiter,
        DelimiterRejection::UnclosedQuote,
        DelimiterRejection::TrailingBackslash,
        DelimiterRejection::LineContinuation,
        DelimiterRejection::UnsupportedExpansion,
        DelimiterRejection::UnsupportedCommandSubstitution,
        DelimiterRejection::RenderedDelimiterInvalid,
    ]
    .map(|reason| {
        (
            invalid_heredoc_delimiter_error(COMMAND.into(), reason),
            reason.message_key(),
        )
    });
    let boundaries = [
        HeredocActivationRejection::ForeignFrame,
        HeredocActivationRejection::BacktickNewline,
        HeredocActivationRejection::ArithmeticNewline,
        HeredocActivationRejection::ParameterExpansionNewline,
    ]
    .map(|reason| {
        (
            invalid_heredoc_boundary_error(COMMAND.into(), reason),
            reason.message_key(),
        )
    });
    general
        .into_iter()
        .chain(delimiters)
        .chain(boundaries)
        .collect()
}

/// Assert the displayed and retained contracts for one localized rejection.
fn assert_localized_rejection(
    error: &IrGenError,
    key: &'static str,
    locale: &str,
    localizer: &dyn Localizer,
) {
    let IrGenError::InvalidCommand {
        reason, command, ..
    } = error
    else {
        panic!("expected an invalid-command diagnostic: {error:?}");
    };
    let rendered = error.to_string();
    let translated_reason = message(key).render_with(localizer);
    assert!(
        !rendered.contains(reason),
        "{locale} must not display the English reason {reason:?}: {rendered}"
    );
    assert!(
        !rendered.contains(COMMAND) && !rendered.contains(SECRET),
        "{locale} must not disclose the recipe or secret: {rendered}"
    );
    assert!(
        !translated_reason.is_empty()
            && translated_reason != key
            && rendered.contains(&translated_reason),
        "{locale} must display the translated {key}: {rendered}"
    );
    assert_eq!(
        command, COMMAND,
        "localized display must preserve the retained command"
    );
}

#[test]
fn every_translated_locale_displays_all_reasons_without_disclosing_commands() {
    let _lock = test_support::localizer_test_lock().expect("localizer test lock must be available");
    let cases = rejection_cases();
    assert_eq!(
        cases.len(),
        19,
        "the sweep must exercise all 19 rejection variants"
    );
    let mut locales = 0;
    for catalogue in SUPPORTED_LOCALES {
        if catalogue.tag().starts_with("en-") {
            continue;
        }
        let localizer = Arc::from(build_localizer(Some(catalogue.tag())));
        let _guard = set_localizer_for_tests(Arc::clone(&localizer));
        for (error, key) in &cases {
            assert_localized_rejection(error, key, catalogue.tag(), localizer.as_ref());
        }
        locales += 1;
    }
    assert_eq!(
        locales, 33,
        "the sweep must cover every non-English catalogue"
    );
}

#[test]
fn unsupported_locale_uses_the_source_reason_for_every_variant() {
    let source = build_localizer(Some("en-US"));
    let unsupported = build_localizer(Some("is-IS"));
    for (error, key) in rejection_cases() {
        let IrGenError::InvalidCommand { message: outer, .. } = error else {
            panic!("expected an invalid-command diagnostic: {error:?}");
        };
        assert_eq!(
            message(key).render_with(unsupported.as_ref()),
            message(key).render_with(source.as_ref()),
            "is-IS must use the source reason for {key}"
        );
        assert_eq!(
            outer.render_with(unsupported.as_ref()),
            outer.render_with(source.as_ref()),
            "is-IS must fall back for both parts of the {key} diagnostic"
        );
    }
}
