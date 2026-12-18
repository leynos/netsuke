//! Telemetry adapter for lint rule reports.
//!
//! The engine drives rules through [`GraphRule::check_reporting`] and hands
//! each [`RuleReport`] here. This module translates the report into the
//! structured event and counter that operators consume, so rule implementations
//! never call tracing or metrics themselves. The recorder in the binary admits
//! the counter by the public name and label values defined here.
//!
//! [`GraphRule::check_reporting`]: crate::lint::rule::GraphRule::check_reporting
//! [`RuleReport`]: crate::lint::rule::RuleReport

use crate::lint::rule::{ClassificationOutcome, RuleReport, ScanOutcome};

/// Counter for recipe analyses stopped by the cumulative budget.
pub const INCOMPLETE_SCAN_COUNTER: &str = "netsuke_lint_recipe_scan_incomplete_total";
/// Bounded `rule` label value for the scan-budget counter.
pub const SCAN_BUDGET_RULE: &str = "undeclared_target_input";
/// Bounded `outcome` label value for an exhausted scan budget.
pub const SCAN_BUDGET_OUTCOME: &str = "budget_exhausted";
/// Stable operation name for the scan-budget refusal event.
const SCAN_BUDGET_OPERATION: &str = "undeclared_target_input.scan_budget";
/// Stable operation name for the classification-budget refusal event.
const CLASSIFICATION_OPERATION: &str = "directory_rule_classification";

/// Emit the telemetry for one rule report, if the rule produced one.
///
/// The event and the counter carry only the limit, the admitted bytes, the
/// number of targets visited, and closed label vocabularies; no recipe text or
/// path leaves the process.
pub fn emit(report: Option<RuleReport>) {
    match report {
        Some(RuleReport::ScanIncomplete(outcome)) => scan_incomplete(outcome),
        Some(RuleReport::ClassificationIncomplete(outcome)) => {
            classification_incomplete(outcome);
        }
        None => {}
    }
}

/// Emit the scan-budget warning and counter for `outcome`.
fn scan_incomplete(outcome: ScanOutcome) {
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

/// Emit the classification-budget warning for `outcome`.
///
/// The event carries bounded counts and the fixed stage label; no rule names,
/// manifest text, or command strings leave the process.
fn classification_incomplete(outcome: ClassificationOutcome) {
    tracing::warn!(
        operation = CLASSIFICATION_OPERATION,
        budget = outcome.budget,
        rules = outcome.rules,
        classified = outcome.classified,
        stage = outcome.stage,
        "directory-rule classification exhausted its work budget"
    );
}

#[cfg(test)]
mod tests;
