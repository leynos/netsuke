//! Shared validation helpers for the CLI module tree.
//!
//! The error constructor is needed by both [`super::config`]
//! (layered-configuration validation) and [`super::parsing`] (Clap value
//! validation), so it lives in its own leaf module rather than in [`super`].
//! The bare Clap schema's job-count parser sits beside it. Depending only on
//! `job_range` lets the build script compile [`super::config`] without dragging
//! in the rest of the `cli` subtree.

use crate::job_range;
use ortho_config::OrthoError;
use std::sync::Arc;

/// Build a validation error for `key` with `message`.
///
/// Produces [`OrthoError::Validation`] so callers can preserve the rejected
/// field and its diagnostic while propagating a shared error value.
///
/// # Examples
///
/// ```ignore
/// let error = validation_error("jobs", "must be positive");
/// assert!(matches!(
///     error.as_ref(),
///     OrthoError::Validation { key, message }
///         if key == "jobs" && message == "must be positive"
/// ));
/// ```
pub(super) fn validation_error(key: &str, message: &str) -> Arc<OrthoError> {
    Arc::new(OrthoError::Validation {
        key: key.to_owned(),
        message: message.to_owned(),
    })
}

/// Parse a job count for the bare Clap schema, which carries no localizer.
///
/// The localized runtime parser replaces this adapter, so its English wording
/// reaches only direct schema consumers such as `Cli::try_parse_from`.
///
/// For example, `parse_schema_job_count("8")` yields `Ok(8)`.
///
/// # Errors
///
/// Returns a message when `value` is not a number or lies outside the range.
pub(super) fn parse_schema_job_count(value: &str) -> Result<usize, String> {
    value
        .parse()
        .ok()
        .filter(|jobs| job_range::accepts(*jobs))
        .ok_or_else(|| {
            format!(
                "jobs must be between {} and {}",
                job_range::MIN_JOBS,
                job_range::MAX_JOBS
            )
        })
}

#[cfg(test)]
mod tests {
    //! Unit tests for CLI validation limits and errors.

    use super::*;

    #[rstest::rstest]
    #[case::minimum("1", 1)]
    #[case::maximum("64", 64)]
    fn schema_preserves_valid_counts(#[case] raw: &str, #[case] expected: usize) {
        assert_eq!(
            parse_schema_job_count(raw),
            Ok(expected),
            "schema changed {raw:?}"
        );
    }

    #[rstest::rstest]
    #[case::zero("0")]
    #[case::too_many("65")]
    #[case::letters("abc")]
    #[case::empty("")]
    #[case::negative("-1")]
    #[case::overflow(&format!("{}0", usize::MAX))]
    fn schema_explains_invalid_counts(#[case] raw: &str) {
        let reason = parse_schema_job_count(raw).expect_err("an invalid job count must fail");
        assert_eq!(
            reason, "jobs must be between 1 and 64",
            "wrong reason for {raw:?}"
        );
    }

    /// Verify that validation errors preserve their supplied key and message.
    #[test]
    fn validation_error_preserves_its_key_and_message() {
        let error = validation_error("jobs", "message");
        let OrthoError::Validation { key, message } = error.as_ref() else {
            panic!("validation_error should construct OrthoError::Validation");
        };

        assert_eq!(key, "jobs");
        assert_eq!(message, "message");
    }
}
