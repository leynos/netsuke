//! Match lint findings to suppression directives by rule and source range.
//!
//! The engine owns this index. Rule implementations and output adapters see
//! only the existing directive and finding contracts.

use std::collections::{BTreeMap, BTreeSet};

use crate::lint::document::Span;
use crate::lint::finding::{Finding, Location};
use crate::lint::suppress::{Directive, Scope};

#[cfg(test)]
std::thread_local! {
    /// Count boundary comparisons without mixing concurrent test cases.
    static PROBES: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Finding positions for one rule, preserving the file-scoped count.
#[derive(Default)]
struct RuleFindings {
    /// Every finding, including global and detached locations.
    total: usize,
    /// Starts of ordinary, source-scoped findings.
    starts: Vec<usize>,
}

impl RuleFindings {
    /// Count findings within a half-open node scope.
    fn within(&self, span: Span) -> usize {
        let before = |bound| {
            self.starts.partition_point(|start| {
                #[cfg(test)]
                PROBES.set(PROBES.get() + 1);
                *start < bound
            })
        };
        let first = before(span.start);
        let past = before(span.end);
        past.saturating_sub(first)
    }
}

/// Count a directive's matched findings without visiting unrelated rules.
pub(super) struct FindingIndex<'a> {
    /// Positions grouped by the rule that emitted them.
    by_rule: BTreeMap<&'a str, RuleFindings>,
}

impl<'a> FindingIndex<'a> {
    /// Build sorted positions from the findings collected so far.
    pub(super) fn new(findings: &'a [Finding]) -> Self {
        let mut by_rule = BTreeMap::<&str, RuleFindings>::new();
        for finding in findings {
            let group = by_rule.entry(finding.meta.name).or_default();
            group.total += 1;
            if let Location::Span(span) = &finding.location {
                group.starts.push(span.start);
            }
        }
        for group in by_rule.values_mut() {
            group.starts.sort_unstable();
        }
        Self { by_rule }
    }

    /// Count each finding once per directive, including overlapping directives.
    pub(super) fn usage_counts(&self, directives: &[Directive]) -> Vec<usize> {
        directives
            .iter()
            .map(|directive| {
                let names = directive
                    .rules
                    .iter()
                    .map(String::as_str)
                    .collect::<BTreeSet<_>>();
                names
                    .into_iter()
                    .filter_map(|name| self.by_rule.get(name))
                    .map(|group| match directive.scope {
                        Scope::File => group.total,
                        Scope::Node(span) => group.within(span),
                        Scope::Unresolved => 0,
                    })
                    .sum()
            })
            .collect()
    }
}

/// Normalized node scopes and file coverage for one rule.
#[derive(Default)]
struct RuleScopes {
    /// A file directive also covers detached and global findings.
    file: bool,
    /// Disjoint, start-ordered half-open scopes after normalization.
    nodes: Vec<Span>,
}

impl RuleScopes {
    /// Add one directive scope while ignoring empty and unresolved ranges.
    fn include(&mut self, scope: Scope) {
        match scope {
            Scope::File => self.file = true,
            Scope::Node(span) if !span.is_empty() => self.nodes.push(span),
            Scope::Node(_) | Scope::Unresolved => {}
        }
    }

    /// Merge overlaps so one finding needs one membership lookup.
    fn normalize(&mut self) {
        self.nodes.sort_unstable();
        let mut merged: Vec<Span> = Vec::with_capacity(self.nodes.len());
        for span in self.nodes.drain(..) {
            if let Some(previous) = merged.last_mut().filter(|last| span.start <= last.end) {
                previous.end = previous.end.max(span.end);
                continue;
            }
            merged.push(span);
        }
        self.nodes = merged;
    }

    /// Report whether an ordinary span begins inside a node scope.
    fn contains(&self, offset: usize) -> bool {
        let past = self.nodes.partition_point(|span| {
            #[cfg(test)]
            PROBES.set(PROBES.get() + 1);
            span.start <= offset
        });
        past.checked_sub(1)
            .and_then(|index| self.nodes.get(index))
            .is_some_and(|span| span.contains_offset(offset))
    }
}

/// Match each final finding against the union of directives for its rule.
pub(super) struct SuppressionIndex<'a> {
    /// Coverage grouped by the rule named in a directive.
    by_rule: BTreeMap<&'a str, RuleScopes>,
}

impl<'a> SuppressionIndex<'a> {
    /// Build one index from every resolvable directive.
    pub(super) fn new(directives: &'a [Directive]) -> Self {
        let mut by_rule = BTreeMap::<&str, RuleScopes>::new();
        for directive in directives {
            for name in directive
                .rules
                .iter()
                .map(String::as_str)
                .collect::<BTreeSet<_>>()
            {
                by_rule.entry(name).or_default().include(directive.scope);
            }
        }
        for group in by_rule.values_mut() {
            group.normalize();
        }
        Self { by_rule }
    }

    /// Report whether the indexed directives silence a finding.
    pub(super) fn suppresses(&self, finding: &Finding) -> bool {
        let Some(group) = self.by_rule.get(finding.meta.name) else {
            return false;
        };
        group.file
            || matches!(&finding.location, Location::Span(span) if group.contains(span.start))
    }
}

#[cfg(test)]
mod tests;
