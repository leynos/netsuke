//! Telemetry adapter for the undeclared-input rule's scan budget.
//!
//! The rule keeps its user-visible signal in the domain: the manifest-wide
//! notice emitted through the finding sink. This module translates the rule's
//! plain [`ScanOutcome`] into the structured event and counter that operators
//! consume, so tracing and metrics vocabulary stays out of the domain rule.
//! The recorder in the binary admits the counter by the public name and label
//! values defined here.

use super::ScanOutcome;

/// Counter for recipe analyses stopped by the cumulative budget.
pub const INCOMPLETE_SCAN_COUNTER: &str = "netsuke_lint_recipe_scan_incomplete_total";
/// Bounded `rule` label value for the scan-budget counter.
pub const SCAN_BUDGET_RULE: &str = "undeclared_target_input";
/// Bounded `outcome` label value for an exhausted scan budget.
pub const SCAN_BUDGET_OUTCOME: &str = "budget_exhausted";
/// Stable operation name for the scan-budget refusal event.
const SCAN_BUDGET_OPERATION: &str = "undeclared_target_input.scan_budget";

/// Emit the scan-budget telemetry for `outcome` when the analysis is incomplete.
///
/// The event carries the limit, the admitted bytes, and the number of targets
/// visited, and the counter records the degraded outcome. Neither carries
/// recipe text or a path, and the labels stay within a closed vocabulary.
pub(super) fn scan_completed(outcome: &ScanOutcome) {
    if !outcome.incomplete {
        return;
    }
    tracing::warn!(
        operation = SCAN_BUDGET_OPERATION,
        limit = outcome.limit,
        charged_bytes = outcome.charged_bytes,
        targets_visited = outcome.targets_visited,
        "recipe analysis stopped at the lint scan budget"
    );
    metrics::counter!(
        INCOMPLETE_SCAN_COUNTER,
        "rule" => SCAN_BUDGET_RULE,
        "outcome" => SCAN_BUDGET_OUTCOME
    )
    .increment(1);
}
