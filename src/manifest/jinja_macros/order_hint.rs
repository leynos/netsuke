//! Definition-order hint for a manifest macro call block across render states.
//!
//! A later-defined callee is reached through the global macro fallback, whose
//! fresh render state cannot carry the `caller` macro a `{% call %}` block
//! creates. The engine reports that as `InvalidOperation`; this module adds the
//! source-level remedy while preserving the engine's error kind and attaching
//! its explanation as the source.

use crate::localization::{self, keys};
use minijinja::{Error, ErrorKind, value::Kwargs};

/// Fragment of `MiniJinja`'s diagnostic for a macro call across render states.
///
/// The engine raises this detail when a call block's `caller` belongs to a
/// different render state. The hint must not replace any other
/// `InvalidOperation`: a query refusal carries a marker that
/// `is_manifest_query_disabled_error` reads from the outer message, and an
/// unrelated helper failure (such as an invalid range step) also uses the same
/// kind.
const STATE_MISMATCH_DETAIL: &str = "template state went away";

/// Add the definition-order remedy to a call block that crossed a state hop.
///
/// The hint applies only when the engine reports `InvalidOperation` with its
/// state-mismatch detail and the invocation carried the implicit `caller`
/// keyword argument. Any other failure, including a query refusal, an
/// unrelated `InvalidOperation`, and resource-budget exhaustion, keeps its
/// original error unchanged so typed diagnostics, query classification, and
/// their telemetry remain intact.
pub(super) fn annotate_call_block_fallback(error: Error, macro_kwargs: &Kwargs) -> Error {
    let is_state_mismatch = error.kind() == ErrorKind::InvalidOperation
        && macro_kwargs.has("caller")
        && error.to_string().contains(STATE_MISMATCH_DETAIL);
    if !is_state_mismatch {
        return error;
    }
    Error::new(
        error.kind(),
        localization::message(keys::MANIFEST_MACRO_CALL_BLOCK_ORDER_HINT).to_string(),
    )
    .with_source(error)
}

#[cfg(test)]
mod tests {
    //! Guards on the hint's narrow trigger and preserved error chain.

    use super::annotate_call_block_fallback;
    use crate::localization::{self, keys};
    use minijinja::value::{Kwargs, Value};
    use minijinja::{Error, ErrorKind};
    use rstest::rstest;
    use std::error::Error as _;
    use test_support::{EnLocalizer, en_localizer};

    /// Build keyword arguments, optionally carrying the implicit call block.
    fn kwargs(has_caller: bool) -> Kwargs {
        if has_caller {
            Kwargs::from_iter([("caller".to_owned(), Value::from("block"))])
        } else {
            Kwargs::from_iter(std::iter::empty::<(String, Value)>())
        }
    }

    #[rstest]
    fn a_call_block_failure_gains_the_order_hint(en_localizer: EnLocalizer) {
        let _en = en_localizer;
        let original = Error::new(
            ErrorKind::InvalidOperation,
            "cannot call this macro. template state went away.",
        );
        let annotated = annotate_call_block_fallback(original, &kwargs(true));

        let hint = localization::message(keys::MANIFEST_MACRO_CALL_BLOCK_ORDER_HINT).to_string();
        assert!(
            annotated.to_string().contains(&hint),
            "the hint should replace the engine detail"
        );
        assert_eq!(
            annotated.kind(),
            ErrorKind::InvalidOperation,
            "the engine error kind should be preserved"
        );
        assert!(
            annotated
                .source()
                .is_some_and(|source| source.to_string().contains("template state went away")),
            "the engine detail should stay in the source chain"
        );
    }

    #[rstest]
    fn an_error_without_a_caller_is_unchanged(en_localizer: EnLocalizer) {
        let _en = en_localizer;
        let original = Error::new(
            ErrorKind::InvalidOperation,
            "cannot call this macro. template state went away.",
        );
        let unchanged = annotate_call_block_fallback(original, &kwargs(false));

        assert!(
            unchanged.to_string().contains("template state went away"),
            "an error without caller must keep its detail"
        );
        assert!(
            unchanged.source().is_none(),
            "no source should be attached without caller"
        );
    }

    #[rstest]
    fn an_unrelated_invalid_operation_is_unchanged(en_localizer: EnLocalizer) {
        let _en = en_localizer;
        let original = Error::new(
            ErrorKind::InvalidOperation,
            "cannot create range with step of 0",
        );
        let unchanged = annotate_call_block_fallback(original, &kwargs(true));

        assert!(
            unchanged
                .to_string()
                .contains("cannot create range with step of 0"),
            "an unrelated invalid operation must keep its detail"
        );
        assert!(
            unchanged.source().is_none(),
            "no hint source should be attached to an unrelated failure"
        );
    }

    #[rstest]
    fn a_query_refusal_keeps_its_classification(en_localizer: EnLocalizer) {
        let _en = en_localizer;
        let mut env = minijinja::Environment::new();
        crate::stdlib::register_env_refusal(&mut env);
        env.add_template("refusal", "{{ env('FLAG') }}")
            .expect("refusal fixture template should compile");
        let template = env
            .get_template("refusal")
            .expect("refusal fixture template should be registered");
        let refusal = match template.render_captured(()) {
            Ok(_) => panic!("env() should refuse during a manifest query"),
            Err(error) => error,
        };

        let unchanged = annotate_call_block_fallback(refusal, &kwargs(true));

        assert!(
            crate::stdlib::is_manifest_query_disabled_error(&unchanged),
            "a wrapped refusal must stay recognisable to the classifier: {unchanged:#?}"
        );
        assert!(
            unchanged.source().is_none(),
            "a query refusal must not gain the order hint as a source"
        );
    }

    #[rstest]
    fn a_budget_error_is_unchanged(en_localizer: EnLocalizer) {
        let _en = en_localizer;
        let original = Error::new(ErrorKind::OutOfFuel, "resource budget exhausted");
        let unchanged = annotate_call_block_fallback(original, &kwargs(true));

        assert!(
            unchanged.to_string().contains("resource budget exhausted"),
            "budget exhaustion must keep its detail"
        );
        assert!(
            unchanged.source().is_none(),
            "no source should be attached to a budget error"
        );
    }
}
