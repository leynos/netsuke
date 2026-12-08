//! Tests for report bounding and summarizing.

use proptest::prelude::*;
use rstest::rstest;

use super::{Bounds, Report};
use crate::lint::engine::Outcome;
use crate::lint::finding::Finding;
use crate::lint::registry;
use crate::lint::severity::{FailOn, Severity};

/// Build an outcome holding one finding per entry of `severities`.
macro_rules! outcome {
    ($severities:expr $(,)?) => {
        build_outcome(
            registry::meta_by_name("background-job").expect("the rule should be registered"),
            $severities,
        )
    };
}

/// Build an outcome attributing every finding to `meta`.
fn build_outcome(meta: &'static crate::lint::rule::RuleMeta, severities: &[Severity]) -> Outcome {
    Outcome {
        findings: severities
            .iter()
            .enumerate()
            .map(|(index, severity)| {
                Finding::detached(meta, *severity, "detached", format!("target `{index}`"))
            })
            .collect(),
        suppressed: 2,
    }
}

/// Build a report over some severities, bounded to a limit.
macro_rules! report {
    ($severities:expr, $limit:expr, $threshold:expr $(,)?) => {
        Report::new(
            outcome!($severities),
            Bounds {
                limit: $limit,
                threshold: $threshold,
            },
        )
    };
}

#[test]
fn a_report_counts_findings_by_severity() {
    let built = report!(
        &[Severity::Error, Severity::Warning, Severity::Warning],
        0,
        FailOn::Error,
    );
    assert_eq!(built.count_at(Severity::Error), 1);
    assert_eq!(built.count_at(Severity::Warning), 2);
    assert_eq!(built.count_at(Severity::Advice), 0);
    assert_eq!(built.suppressed(), 2);
}

#[rstest]
#[case(0, 3, 0)]
#[case(5, 3, 0)]
#[case(2, 2, 1)]
#[case(1, 1, 2)]
fn a_limit_bounds_the_report_and_records_what_it_dropped(
    #[case] limit: usize,
    #[case] reported: usize,
    #[case] truncated: usize,
) {
    let built = report!(
        &[Severity::Error, Severity::Warning, Severity::Advice],
        limit,
        FailOn::Error,
    );
    assert_eq!(built.findings().len(), reported);
    assert_eq!(built.truncated(), truncated);
}

/// A manifest-wide notice anchored at the document start survives a report
/// that keeps only one finding.
#[test]
fn a_global_notice_survives_truncation() {
    use crate::lint::document::Span;

    let meta =
        registry::meta_by_name("undeclared-target-input").expect("the rule should be registered");
    let mut findings: Vec<Finding> = (0..5)
        .map(|index| {
            Finding::detached(
                meta,
                Severity::Warning,
                "detached",
                format!("target `{index}`"),
            )
        })
        .collect();
    findings.push(Finding::global(
        meta,
        Severity::Warning,
        "analysis stopped",
        Span::new(0, 0),
    ));
    // A first-line directive can produce a finding at the same anchor whose
    // rule name sorts earlier; the global notice must still come first.
    let competing =
        registry::meta_by_name("background-job").expect("the rule should be registered");
    findings.push(Finding::spanned(
        competing,
        Severity::Warning,
        "first-line directive without a reason",
        Span::new(0, 1),
    ));
    findings.sort_by(Finding::compare);
    let built = Report::new(
        Outcome {
            findings,
            suppressed: 0,
        },
        Bounds {
            limit: 1,
            threshold: FailOn::Error,
        },
    );
    assert_eq!(
        built.findings().len(),
        1,
        "the limit should keep one finding"
    );
    assert!(
        built.findings().first().is_some_and(Finding::is_global),
        "the global notice should be the retained finding"
    );
    assert_eq!(
        built.truncated(),
        6,
        "the competing findings should be omitted"
    );
}

/// The verdict must survive truncation.
///
/// Findings are ordered by source position, not severity, so with `--limit 1`
/// an early advisory is what remains in the output. If the verdict were taken
/// from the bounded list, the later error would vanish and a run that found an
/// error-level finding would report success.
#[test]
fn a_limit_does_not_hide_a_failing_finding() {
    let built = report!(&[Severity::Advice, Severity::Error], 1, FailOn::Error);
    assert_eq!(built.findings().len(), 1, "output is bounded");
    assert_eq!(
        built.findings().first().map(|finding| finding.severity),
        Some(Severity::Advice),
        "the earlier finding is the one shown"
    );
    assert_eq!(built.failing_count(), 1, "the truncated error still counts");
    assert!(built.is_failure(), "the run must still fail");
    assert_eq!(
        built.count_at(Severity::Error),
        1,
        "the summary describes the whole run"
    );
}

/// The severity tallies and the bounded output must stay reconcilable.
///
/// A consumer reads both from one summary, so `error + warning + advice` has
/// to equal `reported + omitted` however the limit falls.
#[rstest]
#[case(0)]
#[case(1)]
#[case(2)]
#[case(5)]
fn severity_tallies_reconcile_with_the_bounded_output(#[case] limit: usize) {
    let built = report!(
        &[Severity::Error, Severity::Warning, Severity::Advice],
        limit,
        FailOn::Error
    );
    let tallied: usize = Severity::ALL
        .into_iter()
        .map(|severity| built.count_at(severity))
        .sum();
    assert_eq!(
        tallied,
        built.findings().len() + built.truncated(),
        "tallies should account for every finding, shown or omitted"
    );
}

#[rstest]
#[case(FailOn::Error, 1, true)]
#[case(FailOn::Warning, 2, true)]
#[case(FailOn::Advice, 3, true)]
#[case(FailOn::Never, 0, false)]
fn the_threshold_decides_the_verdict(
    #[case] threshold: FailOn,
    #[case] failing: usize,
    #[case] is_failure: bool,
) {
    let built = report!(
        &[Severity::Error, Severity::Warning, Severity::Advice],
        0,
        threshold,
    );
    assert_eq!(built.failing_count(), failing);
    assert_eq!(built.is_failure(), is_failure);
    assert_eq!(built.threshold(), threshold);
}

/// A clean report must not be a failure whatever the threshold.
#[test]
fn a_clean_report_never_fails() {
    for threshold in [
        FailOn::Advice,
        FailOn::Warning,
        FailOn::Error,
        FailOn::Never,
    ] {
        assert!(!report!(&[], 0, threshold).is_failure());
    }
}

proptest! {
    /// Bound report output without changing whole-run counts or its verdict.
    #[test]
    fn report_bounding_preserves_prefix_counts_and_verdict(
        severities in prop::collection::vec(
            prop_oneof![
                Just(Severity::Advice),
                Just(Severity::Warning),
                Just(Severity::Error),
            ],
            0..32,
        ),
        limit in any::<usize>(),
        threshold in prop_oneof![
            Just(FailOn::Advice),
            Just(FailOn::Warning),
            Just(FailOn::Error),
            Just(FailOn::Never),
        ],
    ) {
        let built = report!(&severities, limit, threshold);
        let reported_len = if limit == 0 {
            severities.len()
        } else {
            severities.len().min(limit)
        };
        let reported: Vec<Severity> = built
            .findings()
            .iter()
            .map(|finding| finding.severity)
            .collect();
        let expected_failing = severities
            .iter()
            .filter(|severity| threshold.is_reached_by(**severity))
            .count();

        let expected_reported: Vec<Severity> = severities
            .iter()
            .copied()
            .take(reported_len)
            .collect();
        prop_assert_eq!(reported, expected_reported);
        prop_assert_eq!(built.truncated(), severities.len() - reported_len);
        prop_assert_eq!(built.failing_count(), expected_failing);
        prop_assert_eq!(built.is_failure(), expected_failing > 0);
        for severity in Severity::ALL {
            prop_assert_eq!(
                built.count_at(severity),
                severities.iter().filter(|found| **found == severity).count(),
            );
        }
        let tallied: usize = Severity::ALL
            .into_iter()
            .map(|severity| built.count_at(severity))
            .sum();
        prop_assert_eq!(tallied, built.findings().len() + built.truncated());
    }
}
