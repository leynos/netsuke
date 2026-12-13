//! Structured facts rules hand to the telemetry adapter.
//!
//! The engine owns telemetry: a rule returns one of these reports from
//! `check_reporting`, and `lint::telemetry` translates it into the structured
//! event and counter. Splitting the types out of `rule.rs` keeps that module
//! within the repository's line limit.

/// Structured facts a rule hands to the telemetry adapter.
///
/// A report is produced by [`GraphRule::check_reporting`] and consumed by the
/// engine's adapter; the rule never interprets it as output.
#[derive(Debug, Clone, Copy)]
pub enum RuleReport {
    /// The rule stopped at its cumulative scan budget.
    ScanIncomplete(ScanOutcome),
    /// A manifest-stage classification stopped at its work budget.
    ClassificationIncomplete(ClassificationOutcome),
}

/// What one directory-rule classification pass did, reported for telemetry.
#[derive(Debug, Clone, Copy)]
pub struct ClassificationOutcome {
    /// The total work the pass was allowed.
    pub budget: usize,
    /// The number of indexed rules.
    pub rules: usize,
    /// The number of rules classified before the pass stopped.
    pub classified: usize,
    /// The stage that stopped the pass: `"scan"` or `"propagate"`.
    pub stage: &'static str,
}

/// What one scan pass did, reported for telemetry.
#[derive(Debug, Clone, Copy)]
pub struct ScanOutcome {
    /// The configured cumulative work limit.
    pub limit: usize,
    /// The work admitted before the refusal.
    pub charged_bytes: usize,
    /// The number of targets the rule visited.
    pub targets_visited: usize,
    /// Whether the budget refused further work.
    pub incomplete: bool,
}
