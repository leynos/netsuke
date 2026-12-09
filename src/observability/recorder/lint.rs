//! Admit the bounded lint scan-budget counter series.
//!
//! The linter exists only with the `lint` feature, so its name predicate and
//! label vocabulary sit behind one gate here rather than among the recorder's
//! shared series. A default-feature build admits none of them.

#[cfg(feature = "lint")]
pub(super) use netsuke::lint::rules::graph::telemetry::INCOMPLETE_SCAN_COUNTER;

/// Report whether `name` is the lint scan-budget counter.
#[cfg(feature = "lint")]
pub(super) fn is_lint_scan_metric(name: &str) -> bool {
    name == INCOMPLETE_SCAN_COUNTER
}

/// Report no lint scan metrics: the linter is not compiled in.
#[cfg(not(feature = "lint"))]
pub(super) const fn is_lint_scan_metric(_name: &str) -> bool {
    false
}

/// Bounded `rule` label values emitted by lint scan telemetry.
#[cfg(feature = "lint")]
pub(super) const LINT_SCAN_RULE_VALUES: [&str; 1] =
    [netsuke::lint::rules::graph::telemetry::SCAN_BUDGET_RULE];

/// Bounded `outcome` label values emitted by lint scan telemetry.
#[cfg(feature = "lint")]
pub(super) const LINT_SCAN_OUTCOME_VALUES: [&str; 1] =
    [netsuke::lint::rules::graph::telemetry::SCAN_BUDGET_OUTCOME];

/// Admit the exact bounded lint scan counter registration.
#[cfg(feature = "lint")]
pub(super) fn accepts_registration(key: &metrics::Key) -> bool {
    key.name() == INCOMPLETE_SCAN_COUNTER
        && super::labels::exact_labels(
            key,
            &[
                ("rule", &LINT_SCAN_RULE_VALUES),
                (super::OUTCOME_LABEL, &LINT_SCAN_OUTCOME_VALUES),
            ],
        )
}

/// Admit no lint series: the linter is not compiled in.
#[cfg(not(feature = "lint"))]
pub(super) const fn accepts_registration(_key: &metrics::Key) -> bool {
    false
}
