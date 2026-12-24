//! Stage execution, suppression, and ordering.
//!
//! The engine runs each enabled rule against the artefact its stage owns,
//! stamps the policy-resolved severity onto every finding, lets the directive
//! stage report on the suppression comments themselves, applies suppression,
//! and orders the result deterministically.

use crate::ast::NetsukeManifest;
use crate::ir::BuildGraph;

use super::collection::Budget;
use super::document::Document;
use super::finding::Finding;
use super::policy::Policy;
use super::registry::{self, Registered};
use super::rule::{DirectiveContext, FindingSink, GraphContext, ManifestContext};
use super::severity::Severity;
use super::suppress::{self, Directive, Scope};
use super::telemetry;

/// The artefacts one lint run inspects.
pub struct Analysis<'a> {
    /// The authored source, indexed with spans.
    pub document: &'a Document,
    /// The expanded and rendered manifest.
    pub manifest: &'a NetsukeManifest,
    /// The lowered build graph.
    pub graph: &'a BuildGraph,
}

/// Findings and suppression bookkeeping from one lint run.
#[derive(Debug)]
pub struct Outcome {
    /// Reported findings, ordered for output.
    pub findings: Vec<Finding>,
    /// Number of findings a directive silenced.
    pub suppressed: usize,
}

impl Outcome {
    /// Count the reported findings at `severity`.
    #[must_use]
    pub fn count_at(&self, severity: Severity) -> usize {
        self.findings
            .iter()
            .filter(|finding| finding.severity == severity)
            .count()
    }

    /// Report whether any finding reaches `threshold`.
    #[must_use]
    pub fn has_severity_at_least(&self, threshold: Severity) -> bool {
        self.findings
            .iter()
            .any(|finding| finding.severity >= threshold)
    }
}

/// Run every rule `policy` enables over `analysis`.
#[must_use]
pub fn run(analysis: &Analysis<'_>, policy: &Policy) -> Outcome {
    collect(analysis, policy, None)
}

/// Run all passes with the same optional raw collection allowance.
pub(super) fn collect(
    analysis: &Analysis<'_>,
    policy: &Policy,
    mut budget: Option<&mut Budget>,
) -> Outcome {
    let directives = suppress::collect(analysis.document);
    let mut findings = run_stage_rules(analysis, policy, budget.as_deref_mut());
    // Two directive passes. The rules that only inspect a directive's text run
    // first; the counts are then recomputed so a rule reading them sees those
    // findings too, and a directive silencing one is credited for it.
    for consumes_usage in [false, true] {
        if budget.as_deref().and_then(Budget::refusal).is_some() {
            break;
        }
        let usage = usage_counts(&findings, &directives);
        findings.extend(run_directive_rules(
            &DirectivePass {
                document: analysis.document,
                directives: &directives,
                usage: &usage,
                consumes_usage,
            },
            policy,
            budget.as_deref_mut(),
        ));
    }
    if budget.as_deref().and_then(Budget::refusal).is_some() {
        findings.clear();
    }
    let before = findings.len();
    findings.retain(|finding| !is_suppressed(finding, &directives));
    let suppressed = before - findings.len();
    findings.sort_by(Finding::compare);
    Outcome {
        findings,
        suppressed,
    }
}

/// Run each enabled document, manifest, and graph rule.
fn run_stage_rules(
    analysis: &Analysis<'_>,
    policy: &Policy,
    mut budget: Option<&mut Budget>,
) -> Vec<Finding> {
    let mut findings = Vec::new();
    let manifest_ctx = ManifestContext {
        manifest: analysis.manifest,
        document: analysis.document,
    };
    let graph_ctx = GraphContext {
        graph: analysis.graph,
        manifest: analysis.manifest,
        document: analysis.document,
    };
    for entry in registry::all() {
        if budget.as_deref().and_then(Budget::refusal).is_some() {
            break;
        }
        let Some(mut sink) = bind(policy, &entry, &mut findings, budget.as_deref_mut()) else {
            continue;
        };
        match entry {
            Registered::Document(rule) => rule.check(analysis.document, &mut sink),
            Registered::Manifest(rule) => {
                let report = rule.check_reporting(&manifest_ctx, &mut sink);
                telemetry::emit(report);
            }
            Registered::Graph(rule) => {
                let report = rule.check_reporting(&graph_ctx, &mut sink);
                telemetry::emit(report);
            }
            Registered::Directive(_) => {}
        }
    }
    findings
}

/// Run each enabled directive rule over the collected directives.
fn run_directive_rules(
    pass: &DirectivePass<'_>,
    policy: &Policy,
    mut budget: Option<&mut Budget>,
) -> Vec<Finding> {
    let ctx = DirectiveContext {
        directives: pass.directives,
        usage: pass.usage,
        document: pass.document,
    };
    let mut findings = Vec::new();
    for entry in registry::all() {
        if budget.as_deref().and_then(Budget::refusal).is_some() {
            break;
        }
        let Registered::Directive(rule) = entry else {
            continue;
        };
        if rule.consumes_usage() != pass.consumes_usage {
            continue;
        }
        let Some(severity) = policy.severity_of(rule.meta().name) else {
            continue;
        };
        let mut sink = FindingSink::new(rule.meta(), severity, &mut findings)
            .with_budget(budget.as_deref_mut());
        rule.check(&ctx, &mut sink);
    }
    findings
}

/// One pass of the directive stage.
struct DirectivePass<'a> {
    /// The authored source, for span context.
    document: &'a Document,
    /// Every directive found in the manifest.
    directives: &'a [Directive],
    /// How many findings each directive has silenced so far.
    usage: &'a [usize],
    /// Which half of the stage this pass runs: the rules that read the counts,
    /// or the rules that do not.
    consumes_usage: bool,
}

/// Bind a sink to `entry` when policy enables it.
fn bind<'a>(
    policy: &Policy,
    entry: &Registered,
    findings: &'a mut Vec<Finding>,
    budget: Option<&'a mut Budget>,
) -> Option<FindingSink<'a>> {
    let meta = entry.meta();
    let severity = policy.severity_of(meta.name)?;
    Some(FindingSink::new(meta, severity, findings).with_budget(budget))
}

/// Count how many findings each directive silences.
///
/// Counting happens before suppression is applied, so a directive that did its
/// job is recorded as used even though the finding it silenced never reaches
/// the output.
fn usage_counts(findings: &[Finding], directives: &[Directive]) -> Vec<usize> {
    directives
        .iter()
        .map(|directive| {
            findings
                .iter()
                .filter(|finding| directive_suppresses(directive, finding))
                .count()
        })
        .collect()
}

/// Report whether any directive silences `finding`.
fn is_suppressed(finding: &Finding, directives: &[Directive]) -> bool {
    directives
        .iter()
        .any(|directive| directive_suppresses(directive, finding))
}

/// Report whether `directive` silences `finding`.
///
/// A global finding is exempt from node-scoped directives: its span is a
/// reporting anchor rather than a declaration, so a directive governing the
/// first line must not silence a manifest-wide notice. The file-scoped form
/// still applies.
fn directive_suppresses(directive: &Directive, finding: &Finding) -> bool {
    if !directive.names(finding.meta.name) {
        return false;
    }
    match directive.scope {
        Scope::File => true,
        Scope::Unresolved => false,
        Scope::Node(_) if finding.is_global() => false,
        Scope::Node(_) => directive.covers(finding.span()),
    }
}

#[cfg(test)]
mod collection_tests;
#[cfg(test)]
mod tests;
