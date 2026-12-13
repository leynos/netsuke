//! The lint classification warning through the binary's startup subscriber.
//!
//! Split out of `tests.rs` to keep that module within the repository's line
//! limit.

use anyhow::{Result, ensure};
use tracing_subscriber::filter::LevelFilter;

use crate::startup_tracing::StartupWriter;

/// The application's startup collection path collects the lint warning.
///
/// The test drives the same subscriber `init_tracing` builds over a
/// `StartupWriter`, but scopes it with `with_default` instead of installing it
/// globally. That keeps the assertion independent of sibling configuration
/// tests, which switch the process-wide filter to `OFF` in JSON mode.
#[test]
fn the_startup_collection_path_collects_the_classification_warning() -> Result<()> {
    let manifest = netsuke::manifest::from_str(classification_warning_manifest())?;
    let writer = StartupWriter::buffering();
    let subscriber =
        crate::main_tracing::build_startup_subscriber(LevelFilter::WARN, writer.clone());
    let (targets, report) = tracing::subscriber::with_default(subscriber, || {
        let classified = netsuke::lint::rules::caching::directory_rule_report_with_budget_for_tests(
            &manifest, 1,
        );
        netsuke::lint::telemetry::emit(classified.1);
        classified
    });
    ensure!(
        targets.is_empty(),
        "a scan-truncated pass should not classify the selecting target: {targets:?}"
    );
    let _ = report;

    let recorded = String::from_utf8_lossy(&writer.buffered()).into_owned();
    for expected in [
        "operation=\"directory_rule_classification\"",
        "budget=1",
        "rules=3",
        "classified=1",
        "stage=\"scan\"",
    ] {
        ensure!(
            recorded.contains(expected),
            "expected {expected} in the startup collection path, got {recorded:?}"
        );
    }
    Ok(())
}

/// A manifest whose rule chain is `a` (mkdir) <- `b` <- `c`.
#[cfg(feature = "lint")]
const fn classification_warning_manifest() -> &'static str {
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
