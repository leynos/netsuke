//! Compare indexed suppression to the original predicate for varied scopes.

use proptest::prelude::*;

use super::{FindingIndex, SuppressionIndex};
use crate::lint::document::Span;
use crate::lint::finding::Finding;
use crate::lint::severity::Severity;
use crate::lint::suppress::{Directive, Scope};

/// Apply the original per-pair contract as an independent oracle.
fn naive_match(directive: &Directive, finding: &Finding) -> bool {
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

/// Generate only registered rules so the oracle never needs numeric indexing.
fn rule_name() -> impl Strategy<Value = &'static str> {
    prop::sample::select(vec!["unused-var", "background-job", "bashism"])
}

/// Build a finding with one of the three supported location shapes.
fn finding(name: &str, offset: usize, location: u8) -> Finding {
    let meta = crate::lint::meta_by_name(name).expect("the rule should be registered");
    let span = Span::new(offset, offset + 1);
    match location {
        0 => Finding::spanned(meta, Severity::Warning, "generated", span),
        1 => Finding::global(meta, Severity::Warning, "generated", span),
        _ => Finding::detached(meta, Severity::Warning, "generated", "symbol"),
    }
}

/// Build a directive with repeated names permitted.
fn directive(names: Vec<&str>, left: usize, right: usize, kind: u8) -> Directive {
    let scope = match kind {
        0 => Scope::File,
        1 => Scope::Node(Span::new(left.min(right), left.max(right))),
        _ => Scope::Unresolved,
    };
    Directive {
        span: Span::new(0, 0),
        line: 1,
        rules: names.into_iter().map(str::to_owned).collect(),
        reason: Some("generated".to_owned()),
        scope,
    }
}

proptest! {
    /// Match the old per-pair predicate for overlap, duplicate names and bounds.
    #[test]
    fn indexed_matching_agrees_with_naive_pairs(
        finding_specs in prop::collection::vec((rule_name(), 0..30usize, 0..3u8), 0..24),
        directive_specs in prop::collection::vec((prop::collection::vec(rule_name(), 0..4), 0..30usize, 0..30usize, 0..3u8), 0..24),
    ) {
        let findings = finding_specs.into_iter().map(|(rule, at, location)| finding(rule, at, location)).collect::<Vec<_>>();
        let directives = directive_specs.into_iter().map(|(names, left, right, scope)| directive(names, left, right, scope)).collect::<Vec<_>>();
        let usage = FindingIndex::new(&findings).usage_counts(&directives);
        let indexed = SuppressionIndex::new(&directives);
        let expected_usage = directives.iter().map(|directive| findings.iter().filter(|finding| naive_match(directive, finding)).count()).collect::<Vec<_>>();
        prop_assert_eq!(usage, expected_usage, "usage differs for {:?} and {:?}", directives, findings);
        for finding in &findings {
            let expected = directives.iter().any(|directive| naive_match(directive, finding));
            prop_assert_eq!(indexed.suppresses(finding), expected, "suppression differs for {:?} and {:?}", finding, directives);
        }
    }
}

#[test]
fn many_unrelated_directives_do_not_credit_findings() {
    let findings = (0..512)
        .map(|offset| finding("unused-var", offset, 0))
        .collect::<Vec<_>>();
    let directives = (0..512)
        .map(|offset| {
            directive(
                vec!["background-job", "background-job"],
                offset,
                offset + 1,
                1,
            )
        })
        .collect::<Vec<_>>();
    assert_eq!(
        FindingIndex::new(&findings).usage_counts(&directives),
        vec![0; 512],
        "unrelated rule names cannot accrue usage"
    );
    let index = SuppressionIndex::new(&directives);
    assert!(
        findings.iter().all(|finding| !index.suppresses(finding)),
        "unrelated directives cannot suppress findings"
    );
}

#[test]
fn many_unused_variables_use_logarithmic_range_searches() {
    const COUNT: usize = 512;
    let findings = (0..COUNT)
        .map(|i| finding("unused-var", i * 2, 0))
        .collect::<Vec<_>>();
    let directives = (0..COUNT)
        .map(|i| directive(vec!["unused-var", "unused-var"], i * 2, i * 2 + 1, 1))
        .collect::<Vec<_>>();
    super::PROBES.set(0);
    for _ in 0..2 {
        let counts = FindingIndex::new(&findings).usage_counts(&directives);
        assert_eq!(
            counts,
            vec![1; COUNT],
            "each node must credit its own variable once"
        );
    }
    let index = SuppressionIndex::new(&directives);
    assert!(
        findings.iter().all(|item| index.suppresses(item)),
        "every variable should be suppressed"
    );
    let probes = super::PROBES.replace(0);
    // Two bounds per usage pass and one final membership search. A
    // partition of 512 entries needs nine halvings and one final probe.
    assert!(
        (COUNT..=5 * COUNT * 10).contains(&probes),
        "unexpected range work: {probes} probes"
    );
}
