//! Environment access for the manifest `env()` Jinja helper.
//!
//! The reader port keeps process access at the composition root while tests
//! inject deterministic values without mutating global state.

use std::{env::VarError, sync::Arc};

use minijinja::{Error, ErrorKind};

use crate::localization::{self, keys};

use super::super::EnvAccessPolicy;
use super::telemetry::{self, record_env_lookup};

/// Manifest-owned failure returned by an [`EnvReader`].
///
/// This type distinguishes a missing variable from a value that cannot be
/// represented as UTF-8 without exposing the process adapter's error type.
#[derive(Clone, Copy, Debug, Eq, PartialEq, thiserror::Error)]
pub enum EnvReadError {
    /// The requested variable is absent.
    #[error("environment variable is not present")]
    NotPresent,
    /// The requested variable cannot be represented as UTF-8.
    #[error("environment variable contains invalid UTF-8")]
    NotUnicode,
}

impl From<VarError> for EnvReadError {
    fn from(error: VarError) -> Self {
        match error {
            VarError::NotPresent => Self::NotPresent,
            VarError::NotUnicode(_) => Self::NotUnicode,
        }
    }
}

/// Thread-safe environment reader supplied to the `env()` Jinja helper.
///
/// Readers return owned UTF-8 values and report lookup failures through
/// [`EnvReadError`]. Tests can inject a closure-backed reader without mutating
/// the process environment.
///
/// # Examples
///
/// ```rust
/// use netsuke::manifest::{EnvReadError, EnvReader};
/// use std::sync::Arc;
///
/// let reader: EnvReader = Arc::new(|name| match name {
///     "PROFILE" => Ok("release".to_owned()),
///     _ => Err(EnvReadError::NotPresent),
/// });
///
/// assert_eq!(reader("PROFILE"), Ok("release".to_owned()));
/// assert_eq!(reader("MISSING"), Err(EnvReadError::NotPresent));
/// ```
pub type EnvReader = Arc<dyn Fn(&str) -> Result<String, EnvReadError> + Send + Sync>;

/// Bundle an environment reader with the access policy governing its use.
///
/// On-disk manifest loaders consume this bundle at their Jinja boundary. It
/// keeps the reader and the policy together, so callers cannot accidentally
/// inject a reader without also making the applicable access decision. It is
/// cheap to clone: the reader is shared and the policy is small.
#[derive(Clone)]
pub struct ManifestEnvironment<'a> {
    /// Supplies values to the Jinja `env()` helper after policy evaluation.
    reader: &'a EnvReader,
    /// Decides whether each requested variable name may reach the reader.
    access_policy: EnvAccessPolicy,
}

impl<'a> ManifestEnvironment<'a> {
    /// Construct manifest environment inputs from a reader and access policy.
    #[must_use]
    pub fn new(reader: &'a EnvReader, access_policy: EnvAccessPolicy) -> Self {
        Self {
            reader,
            access_policy,
        }
    }

    /// Return the reader used by the manifest `env()` helper.
    pub(in crate::manifest) const fn reader(&self) -> &'a EnvReader {
        self.reader
    }

    /// Return the access policy evaluated before each environment read.
    pub(in crate::manifest) const fn access_policy(&self) -> &EnvAccessPolicy {
        &self.access_policy
    }
}

/// Construct the process-backed environment reader used by production loads.
///
/// # Examples
///
/// ```rust,no_run
/// use netsuke::manifest::{EnvReadError, process_env_reader};
///
/// let reader = process_env_reader();
/// match reader("PATH") {
///     Ok(path) => assert!(!path.is_empty(), "PATH should not be empty"),
///     Err(EnvReadError::NotPresent | EnvReadError::NotUnicode) => {}
/// }
/// ```
#[must_use]
pub fn process_env_reader() -> EnvReader {
    #[expect(
        clippy::disallowed_methods,
        reason = "composition root for EnvReader. DefaultEnv::raw logs computed keys at TRACE"
    )]
    let read = |key: &str| std::env::var(key).map_err(EnvReadError::from);
    Arc::new(read)
}

/// Construct a reader that prevents template queries from disclosing host
/// environment values.
pub(in crate::manifest) fn disabled_env_reader() -> EnvReader {
    Arc::new(|_| Err(EnvReadError::NotPresent))
}

/// Resolve `name` through `read_env`, substituting `fallback` for absence.
///
/// The access policy is evaluated before the reader, so a blocked name fails
/// here whatever `fallback` holds: supplying a default must not turn a policy
/// refusal into a successful read. Note the asymmetry with `NotUnicode` below,
/// which the fallback does not rescue either.
///
/// Failures are traced with only a bounded `failure_kind`, and the localized
/// diagnostics carry fixed text. The variable name is deliberately absent from
/// both: it is manifest-controlled and unbounded, and environment variable
/// names routinely identify credentials. The Jinja error's template location
/// tells the author which `env()` call failed.
///
/// Every lookup is also counted once through
/// [`telemetry::record_env_lookup`], so an operator can measure the
/// blocked rate the access policy produces. The counter carries only the
/// bounded outcome, never the name or the value. A substituted fallback is
/// *not* a fifth outcome: the lookup genuinely succeeded, so it is counted as
/// one and recorded separately by the `fallback_used` event below.
///
/// # Errors
///
/// Returns an `UndefinedError` when the variable is absent and `fallback` is
/// `None`, and an `InvalidOperation` error when the value is not valid UTF-8 —
/// the latter regardless of `fallback`, because a present-but-undecodable
/// value is a configuration fault rather than an absence.
pub(in crate::manifest) fn env_var_with_default(
    name: &str,
    policy: &EnvAccessPolicy,
    fallback: Option<String>,
    read_env: impl FnOnce(&str) -> Result<String, EnvReadError>,
) -> Result<String, Error> {
    if policy.evaluate(name).is_err() {
        tracing::debug!(failure_kind = "blocked", "manifest env lookup failed");
        return record_env_lookup(
            telemetry::OUTCOME_BLOCKED,
            Err(Error::new(
                ErrorKind::InvalidOperation,
                localization::message(keys::MANIFEST_ENV_BLOCKED).to_string(),
            )),
        );
    }

    match read_env(name) {
        Ok(value) => record_env_lookup(telemetry::OUTCOME_SUCCESS, Ok(value)),
        Err(EnvReadError::NotPresent) => substitute_fallback(fallback),
        Err(EnvReadError::NotUnicode) => {
            tracing::debug!(failure_kind = "not_unicode", "manifest env lookup failed");
            record_env_lookup(
                telemetry::OUTCOME_NOT_UNICODE,
                Err(Error::new(
                    ErrorKind::InvalidOperation,
                    localization::message(keys::MANIFEST_ENV_INVALID_UTF8).to_string(),
                )),
            )
        }
    }
}

/// Resolve an absent variable against the supplied `fallback`.
///
/// A fallback present means the lookup succeeded — the manifests asked for a
/// substitution and got one — so it is counted as `success` and marked by a
/// `fallback_used` event, giving an operator a way to see that an exported
/// variable stopped propagating. Its absence is the pre-existing failure.
fn substitute_fallback(fallback: Option<String>) -> Result<String, Error> {
    fallback.map_or_else(
        || {
            tracing::debug!(failure_kind = "not_present", "manifest env lookup failed");
            record_env_lookup(
                telemetry::OUTCOME_NOT_PRESENT,
                Err(Error::new(
                    ErrorKind::UndefinedError,
                    localization::message(keys::MANIFEST_ENV_MISSING).to_string(),
                )),
            )
        },
        |value| {
            tracing::debug!(
                fallback_used = true,
                "manifest env lookup substituted default"
            );
            record_env_lookup(telemetry::OUTCOME_SUCCESS, Ok(value))
        },
    )
}

#[cfg(test)]
mod tests {
    //! Direct tests for the process-backed environment adapter.

    use super::*;
    use crate::test_tracing_capture::with_test_subscriber;
    use mockable::{DefaultEnv, Env};
    use rstest::rstest;
    use tracing_subscriber::filter::LevelFilter;

    /// Stands in for a credential named by a manifest; neither the variable
    /// name nor its value may reach a log line.
    const SENTINEL: &str = "s3cr3t-sentinel";
    /// Stands in for a credential value that a blocked reader must not return.
    const SENTINEL_VALUE: &str = "s3cr3t-value";

    #[rstest]
    #[case::not_present(EnvReadError::NotPresent, "not_present")]
    #[case::not_unicode(EnvReadError::NotUnicode, "not_unicode")]
    fn lookup_failures_trace_only_a_bounded_failure_kind(
        #[case] failure: EnvReadError,
        #[case] failure_kind: &str,
    ) {
        let events = with_test_subscriber(LevelFilter::DEBUG, |captured| {
            env_var_with_default(SENTINEL, &EnvAccessPolicy::default(), None, |_| {
                Err(failure)
            })
            .expect_err("the injected reader must fail");
            captured.snapshot()
        });

        assert!(
            events
                .iter()
                .any(|event| event.contains("manifest env lookup failed")
                    && event.contains(&format!("failure_kind=\"{failure_kind}\""))),
            "expected a bounded lookup-failure event in {events:?}"
        );
        assert!(
            !events.iter().any(|event| event.contains(SENTINEL)),
            "the variable name must not be logged: {events:?}"
        );
    }

    /// The returned Jinja error must carry only the fixed localized text: a
    /// credential-like variable name supplied by the manifest stays out of it.
    #[rstest]
    #[case::not_present(EnvReadError::NotPresent, ErrorKind::UndefinedError)]
    #[case::not_unicode(EnvReadError::NotUnicode, ErrorKind::InvalidOperation)]
    fn lookup_failures_omit_the_variable_name_from_the_error(
        #[case] failure: EnvReadError,
        #[case] expected_kind: ErrorKind,
    ) {
        let error = env_var_with_default(SENTINEL, &EnvAccessPolicy::default(), None, |_| {
            Err(failure)
        })
        .expect_err("the injected reader must fail");

        assert_eq!(
            error.kind(),
            expected_kind,
            "the Jinja error kind must be preserved"
        );
        assert!(
            !error.to_string().contains(SENTINEL),
            "the variable name must not reach the error: {error}"
        );
    }

    /// Reject blocked names before the reader can disclose their values.
    #[test]
    fn blocked_lookup_omits_name_and_value_from_every_diagnostic_surface() {
        let policy = EnvAccessPolicy::default().block_var(SENTINEL);
        let mut reader_was_called = false;
        let (error, events) = with_test_subscriber(LevelFilter::DEBUG, |captured| {
            let error = env_var_with_default(SENTINEL, &policy, None, |_| {
                reader_was_called = true;
                Ok(String::from(SENTINEL_VALUE))
            })
            .expect_err("blocked lookup must fail before reading the environment");
            (error, captured.snapshot())
        });

        assert!(
            !reader_was_called,
            "blocked lookup must not call the reader"
        );
        assert_eq!(error.kind(), ErrorKind::InvalidOperation);
        assert!(
            events
                .iter()
                .any(|event| event.contains("manifest env lookup failed")
                    && event.contains("failure_kind=\"blocked\"")),
            "expected a bounded blocked-lookup event in {events:?}"
        );
        for diagnostic in events.iter().chain(std::iter::once(&error.to_string())) {
            assert!(
                !diagnostic.contains(SENTINEL),
                "the variable name must not reach diagnostics: {diagnostic}"
            );
            assert!(
                !diagnostic.contains(SENTINEL_VALUE),
                "the variable value must not reach diagnostics: {diagnostic}"
            );
        }
    }

    #[test]
    fn process_lookup_name_is_absent_from_trace_events() {
        let events = with_test_subscriber(LevelFilter::TRACE, |captured| {
            let _result = process_env_reader()(SENTINEL);
            captured.snapshot()
        });
        assert!(
            events.iter().all(|event| !event.contains(SENTINEL)),
            "process reader disclosed a lookup name"
        );
    }

    #[test]
    fn process_reader_matches_default_environment_adapter() {
        let expected = DefaultEnv.raw("PATH").map_err(EnvReadError::from);
        let actual = process_env_reader()("PATH");

        assert_eq!(
            actual, expected,
            "process reader should match DefaultEnv lookup semantics"
        );
    }
}
