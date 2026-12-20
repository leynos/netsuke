//! Bind each rule to its severity and the optional command-wide allowance.

use super::{Finding, RuleMeta, Severity, Span};
use crate::lint::collection::Budget;

/// Collects findings on behalf of exactly one rule.
///
/// Binding the sink to a rule for the duration of its `check` call is what
/// prevents a rule from attributing a finding to another rule, and is why a
/// rule never names a severity: the engine stamps the resolved policy value.
pub struct FindingSink<'a> {
    /// The rule currently running.
    meta: &'static RuleMeta,
    /// The severity policy resolved for that rule.
    severity: Severity,
    /// The command shares one allowance across all rule invocations.
    budget: Option<&'a mut Budget>,
    /// Where accepted findings accumulate.
    findings: &'a mut Vec<Finding>,
}

impl<'a> FindingSink<'a> {
    /// Bind a sink to `meta` at the policy-resolved `severity`.
    pub const fn new(
        meta: &'static RuleMeta,
        severity: Severity,
        findings: &'a mut Vec<Finding>,
    ) -> Self {
        Self {
            meta,
            severity,
            findings,
            budget: None,
        }
    }

    /// Attach the command allowance without changing the public sink API.
    pub(crate) const fn with_budget(mut self, budget: Option<&'a mut Budget>) -> Self {
        self.budget = budget;
        self
    }

    /// Stop repeated matches once collection has failed.
    pub(crate) fn exhausted(&self) -> bool {
        self.budget.as_deref().and_then(Budget::refusal).is_some()
    }

    /// Retain an entire finding only after its text and slot fit.
    fn record(&mut self, finding: Finding) {
        if self
            .budget
            .as_deref_mut()
            .is_none_or(|budget| budget.admit(&finding))
        {
            self.findings.push(finding);
        }
    }

    /// Describe the running rule, for messages that quote their own metadata.
    #[must_use]
    pub const fn meta(&self) -> &'static RuleMeta {
        self.meta
    }

    /// Report a finding anchored at `span`.
    pub fn at(&mut self, span: Span, message: impl Into<String>) {
        self.record(Finding::spanned(self.meta, self.severity, message, span));
    }

    /// Report a manifest-wide finding anchored at `span`.
    ///
    /// The anchor orders the finding in the output; a node-scoped suppression
    /// directive does not silence it.
    pub fn at_global(&mut self, span: Span, message: impl Into<String>) {
        self.record(Finding::global(self.meta, self.severity, message, span));
    }

    /// Report a finding that could not be resolved to a source span.
    ///
    /// `location` names the target, action, or rule the finding concerns, so
    /// the reader can still find it without a line number.
    pub fn detached(&mut self, location: impl Into<String>, message: impl Into<String>) {
        self.record(Finding::detached(
            self.meta,
            self.severity,
            message,
            location,
        ));
    }

    /// Report a finding at `span` when one is known, and detached otherwise.
    pub fn at_or_detached(
        &mut self,
        span: Option<Span>,
        location: impl Into<String>,
        message: impl Into<String>,
    ) {
        match span {
            Some(found) => self.at(found, message),
            None => self.detached(location, message),
        }
    }
}
