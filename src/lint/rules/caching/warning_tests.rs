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

/// Budget exhaustion emits exactly one warning carrying the full contract.
///
/// A budget of one stops during the scan after the mkdir seed `a` is
/// classified, and a budget of six completes the scan and stops inside
/// propagation after `b` is marked. Both events must report their own stage,
/// budget, rule count, and the number of rules classified before stopping.
#[rstest]
#[case(1, "scan", 1)]
#[case(6, "propagate", 2)]
fn budget_exhaustion_emits_one_structured_warning(
    #[case] budget: usize,
    #[case] stage: &str,
    #[case] classified: usize,
) {
    let manifest =
        crate::manifest::from_str(chained_rule_manifest()).expect("fixture manifest should parse");
    let captured = crate::test_tracing_capture::with_test_subscriber(LevelFilter::WARN, |events| {
        let mut observer = NoScanObserver;
        let result = DirectoryRules::classify_with_budget(&manifest.rules, budget, &mut observer);
        assert!(result.is_err(), "budget {budget} should exhaust");
        events.snapshot()
    });
    assert_eq!(
        captured.len(),
        1,
        "expected exactly one warning for budget {budget}: {captured:?}"
    );
    let event = captured
        .first()
        .expect("the length assertion guarantees one warning");
    for expected in [
        "operation=\"directory_rule_classification\"".to_owned(),
        format!("budget={budget}"),
        "rules=3".to_owned(),
        format!("classified={classified}"),
        format!("stage=\"{stage}\""),
    ] {
        assert!(
            event.contains(&expected),
            "expected {expected} in the captured warning: {event}"
        );
    }
}

/// The formatted tracing pipeline the binary installs collects the warning.
///
/// This uses the same registry, level filter, and formatting layer shape as
/// `main_tracing::init_tracing`, rather than the test-only capture layer, so
/// the event is shown to survive the application's collection path.
#[test]
fn the_formatted_collection_path_captures_the_exhaustion_warning() {
    let manifest =
        crate::manifest::from_str(chained_rule_manifest()).expect("fixture manifest should parse");
    let writer = CapturedBytes::default();
    let subscriber = Registry::default()
        .with(LevelFilter::WARN)
        .with(fmt::layer().with_ansi(false).with_writer(writer.clone()));
    tracing::subscriber::with_default(subscriber, || {
        let mut observer = NoScanObserver;
        let result = DirectoryRules::classify_with_budget(&manifest.rules, 1, &mut observer);
        assert!(result.is_err(), "budget 1 should exhaust");
    });
    let recorded = String::from_utf8_lossy(&writer.snapshot()).into_owned();
    assert!(
        recorded.contains("operation=\"directory_rule_classification\""),
        "expected the classification operation in {recorded:?}"
    );
    assert!(
        recorded.contains("classified=1"),
        "expected the classified count in {recorded:?}"
    );
    assert!(
        recorded.contains("stage=\"scan\""),
        "expected the scan stage in {recorded:?}"
    );
}
