//! Warning-contract tests for directory-rule budget exhaustion.
//!
//! The classifier's budget is derived from the manifest, so a correct pass
//! never exhausts it and no supported manifest can trigger the defensive
//! warning. These tests force the explicit-budget seam instead: one case stops
//! during the scan after a seed is classified, one stops during propagation,
//! and a third drives the event through the formatted tracing pipeline the
//! binary installs.

use std::sync::{Arc, Mutex};

use rstest::rstest;
use tracing_subscriber::filter::LevelFilter;
use tracing_subscriber::{fmt, prelude::*, registry::Registry};

use super::classify::{DirectoryRules, NoScanObserver};

/// A manifest whose rule chain is `a` (mkdir) <- `b` <- `c`.
///
/// The names sort as `a`, `b`, `c` in the rule index, so budget exhaustion can
/// be aimed at the scan and propagate stages deterministically: scanning `a`
/// seeds the classification, and propagation then walks `a` -> `b` -> `c`.
fn chained_rule_manifest() -> &'static str {
    concat!(
        "netsuke_version: \"1.0.0\"\n",
        "rules:\n",
        "  - name: a\n",
        "    command: \"mkdir -p out\"\n",
        "  - name: b\n",
        "    rule: a\n",
        "  - name: c\n",
        "    rule: b\n",
        "targets:\n",
        "  - name: build\n",
        "    rule: c\n",
        "  - name: build/report.txt\n",
        "    deps: build\n",
        "    command: \"report > {{ outs }}\"\n",
    )
}

/// Bytes written by the formatted tracing layer, shared with the test.
#[derive(Clone, Default)]
struct CapturedBytes(Arc<Mutex<Vec<u8>>>);

impl CapturedBytes {
    /// Return the bytes written so far.
    fn snapshot(&self) -> Vec<u8> {
        self.0
            .lock()
            .expect("the capture buffer should not be poisoned")
            .clone()
    }
}

impl std::io::Write for CapturedBytes {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0
            .lock()
            .expect("the capture buffer should not be poisoned")
            .extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl<'a> fmt::MakeWriter<'a> for CapturedBytes {
    type Writer = Self;

    fn make_writer(&'a self) -> Self::Writer {
        self.clone()
    }
}

/// Budget exhaustion reports the stage, budget, and counts it stopped with.
///
/// A budget of one stops during the scan after the mkdir seed `a` is
/// classified, and a budget of six completes the scan and stops inside
/// propagation after `b` is marked. The partial classification is a strict
/// subset of the full one.
#[rstest]
#[case(1, "scan", 1)]
#[case(6, "propagate", 2)]
fn budget_exhaustion_reports_its_stage_and_counts(
    #[case] budget: usize,
    #[case] stage: &str,
    #[case] classified: usize,
) {
    let manifest =
        crate::manifest::from_str(chained_rule_manifest()).expect("fixture manifest should parse");
    let mut observer = NoScanObserver;
    let exhausted = DirectoryRules::classify_with_budget(&manifest.rules, budget, &mut observer)
        .expect_err("the budget should exhaust");
    let outcome = exhausted.outcome();
    assert_eq!(outcome.stage, stage, "the stop stage for budget {budget}");
    assert_eq!(outcome.budget, budget, "the reported budget");
    assert_eq!(outcome.rules, 3, "the indexed rule count");
    assert_eq!(
        outcome.classified, classified,
        "the classified count for budget {budget}"
    );

    let target = manifest
        .targets
        .first()
        .expect("fixture should declare the selected target");
    let full = DirectoryRules::classify(&manifest.rules, &mut observer)
        .expect("the derived budget should complete");
    assert!(
        full.creates_directory(&target.recipe),
        "the full pass should classify the selected rule as a directory"
    );
    assert!(
        !exhausted.into_partial().creates_directory(&target.recipe),
        "a truncated pass must not claim a directory it did not prove"
    );
}

/// The telemetry adapter emits exactly one warning for each stage's report.
///
/// The rule hands a `ClassificationIncomplete` report to the engine; the
/// adapter owns the event. Each case drives the adapter with the outcome the
/// explicit-budget seam produces and asserts one event carrying that stage's
/// fields, so both exhaustion stages are covered end to end.
#[rstest]
#[case(1, "budget=1", "classified=1", "stage=\"scan\"")]
#[case(6, "budget=6", "classified=2", "stage=\"propagate\"")]
fn the_telemetry_adapter_emits_one_warning_per_stage(
    #[case] budget: usize,
    #[case] budget_field: &str,
    #[case] classified_field: &str,
    #[case] stage_field: &str,
) {
    let manifest =
        crate::manifest::from_str(chained_rule_manifest()).expect("fixture manifest should parse");
    let (targets, report) = super::directory_rule_report_with_budget_for_tests(&manifest, budget);
    assert!(
        targets.is_empty(),
        "a truncated pass should not classify the selecting target: {targets:?}"
    );
    assert!(report.is_some(), "budget {budget} should report exhaustion");
    let writer = CapturedBytes::default();
    let subscriber = Registry::default()
        .with(LevelFilter::WARN)
        .with(fmt::layer().with_ansi(false).with_writer(writer.clone()));
    tracing::subscriber::with_default(subscriber, || {
        crate::lint::telemetry::emit(report);
    });
    let recorded = String::from_utf8_lossy(&writer.snapshot()).into_owned();
    assert_eq!(
        recorded
            .matches("directory-rule classification exhausted")
            .count(),
        1,
        "expected exactly one exhaustion event for budget {budget}: {recorded:?}"
    );
    for expected in [
        "operation=\"directory_rule_classification\"",
        budget_field,
        "rules=3",
        classified_field,
        stage_field,
    ] {
        assert!(
            recorded.contains(expected),
            "expected {expected} in the collected warning: {recorded:?}"
        );
    }
}
