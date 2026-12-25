//! Check inclusive limits, transactional refusal, and the real ceilings that
//! separate checked library analysis from unchecked analysis.
//!
//! The ceilings are written as literals rather than read from the production
//! constants, so that changing a constant fails here.

use proptest::prelude::*;
use rstest::rstest;

use super::*;
use crate::ir::BuildGraph;
use crate::lint::document::Span;
use crate::lint::policy::Policy;
use crate::lint::rule::{Category, FindingSink, RuleMeta, Stage};
use crate::lint::severity::{DefaultSeverity, Severity};
use crate::lint::{Request, analyse, analyse_checked};
use crate::manifest;
use crate::recipe_shell::RecipeShell;

/// The documented raw finding ceiling.
const FINDING_CEILING: usize = 65_536;
/// The documented ceiling on message and detached location bytes.
const TEXT_CEILING: usize = 16 * 1024 * 1024;

/// Metadata for the findings these tests collect.
static META: RuleMeta = RuleMeta {
    name: "collection-ceiling",
    category: Category::Portability,
    stage: Stage::Document,
    default_severity: DefaultSeverity::On(Severity::Warning),
    summary: "test rule",
    rationale: "test rule",
    remediation: "test rule",
};

#[test]
fn refusal_does_not_spend_the_other_allowance() {
    let mut budget = Budget::with_limits(1, 4);
    assert_eq!(
        budget.charge(usize::MAX, 1),
        Err(Refusal::Text),
        "overflow must fail"
    );
    assert_eq!(budget.charge(4, 1), Err(Refusal::Text), "symbols count too");
    budget
        .charge(3, 1)
        .expect("the exact allowance must remain");
    assert_eq!(
        budget.charge(0, 0),
        Err(Refusal::Count),
        "empty messages consume a slot"
    );
}

/// Each refusal names its own counter and the limit a reader can act on.
#[rstest]
#[case::count(Refusal::Count, "lint-findings", 65_536)]
#[case::text(Refusal::Text, "lint-finding-bytes", 16_777_216)]
fn a_refusal_names_its_counter_and_limit(
    #[case] refusal: Refusal,
    #[case] stage: &str,
    #[case] limit: u64,
) {
    assert_eq!(refusal.diagnostic(), (stage, limit), "counter and limit");
}

/// The default budget holds exactly 65,536 findings and refuses the next.
#[test]
fn the_default_budget_admits_exactly_the_finding_ceiling() {
    let mut budget = Budget::default();
    let mut findings = Vec::new();
    let mut sink =
        FindingSink::new(&META, Severity::Warning, &mut findings).with_budget(Some(&mut budget));
    for _ in 0..FINDING_CEILING {
        sink.at(Span::new(0, 0), "");
    }
    assert!(!sink.exhausted(), "the ceiling itself must be admitted");
    sink.at(Span::new(0, 0), "");
    assert!(sink.exhausted(), "one finding past the ceiling must refuse");

    assert_eq!(findings.len(), FINDING_CEILING, "retained findings");
    assert_eq!(budget.refusal(), Some(Refusal::Count), "refused allowance");
}

/// The default budget holds exactly 16 MiB of message and symbol text.
#[rstest]
#[case::exact_fit(TEXT_CEILING - 1, None)]
#[case::one_byte_past(TEXT_CEILING, Some(Refusal::Text))]
fn the_default_budget_admits_exactly_the_text_ceiling(
    #[case] message_bytes: usize,
    #[case] refusal: Option<Refusal>,
) {
    let mut budget = Budget::default();
    let mut findings = Vec::new();

    FindingSink::new(&META, Severity::Warning, &mut findings)
        .with_budget(Some(&mut budget))
        .detached("s", "m".repeat(message_bytes));

    assert_eq!(budget.refusal(), refusal, "refused allowance");
    assert_eq!(
        findings.len(),
        usize::from(refusal.is_none()),
        "retained findings"
    );
}

/// Checked analysis stops at the real finding ceiling, while unchecked
/// analysis of the same manifest reports everything.
#[rstest]
#[case::at_the_ceiling(FINDING_CEILING, None)]
#[case::one_past_the_ceiling(FINDING_CEILING + 1, Some(Refusal::Count))]
fn only_checked_library_analysis_is_limited(
    #[case] matches: usize,
    #[case] refusal: Option<Refusal>,
) {
    // Each `[[` draws one `bashism` finding and nothing else in its category.
    let source = format!(
        concat!(
            "netsuke_version: \"1.0.0\"\n",
            "targets:\n",
            "  - name: out\n",
            "    script: \"{}\"\n",
        ),
        "[[ ".repeat(matches)
    );
    let parsed = manifest::from_str(&source).expect("fixture should parse");
    let graph = BuildGraph::from_manifest_for_shell(&parsed, RecipeShell::Posix)
        .expect("fixture should lower");
    let others: Vec<String> = Category::ALL
        .into_iter()
        .filter(|category| *category != Category::Portability)
        .map(|category| format!("{}=off", category.as_str()))
        .collect();
    let policy = Policy::resolve(&others).expect("selectors should resolve");
    let request = || Request {
        source: source.clone(),
        manifest: &parsed,
        graph: &graph,
    };

    let unchecked = analyse(request(), &policy).expect("fixture should index");
    // `None` marks an indexing failure, which no case expects.
    let checked = analyse_checked(request(), &policy)
        .map(|outcome| outcome.findings.len())
        .map_err(|failure| match failure {
            Failure::Limit(reason) => Some(reason),
            Failure::Parse(_) => None,
        });

    assert_eq!(unchecked.findings.len(), matches, "unchecked findings");
    let expected = refusal.map_or(Ok(matches), |reason| Err(Some(reason)));
    assert_eq!(checked, expected, "checked outcome");
}

proptest! {
    /// Admission follows a plain running sum: the first charge past either
    /// limit is refused, and every later one stays refused.
    #[test]
    fn admission_matches_a_reference_sum(
        finding_limit in 0_usize..8,
        text_limit in 0_usize..64,
        charges in prop::collection::vec((0_usize..24, 0_usize..8), 0..16),
    ) {
        let mut budget = Budget::with_limits(finding_limit, text_limit as u64);
        let (mut count, mut bytes, mut expected) = (0, 0, None);
        for (message, symbol) in charges {
            if expected.is_none() {
                if count == finding_limit {
                    expected = Some(Refusal::Count);
                } else if bytes + message + symbol > text_limit {
                    expected = Some(Refusal::Text);
                } else {
                    count += 1;
                    bytes += message + symbol;
                }
            }
            let finding = Finding::detached(
                &META,
                Severity::Warning,
                "m".repeat(message),
                "s".repeat(symbol),
            );

            prop_assert_eq!(budget.admit(&finding), expected.is_none(), "admission");
            prop_assert_eq!(budget.refusal(), expected, "first refusal");
        }
    }
}
