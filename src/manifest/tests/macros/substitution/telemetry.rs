//! A9: bounded telemetry across the doubled dispatch paths.
//!
//! The template path is metered at the render boundary and the expression path
//! at the macro boundary. A spied template call must therefore emit no
//! macro-invocation increment, a spied expression call exactly one, and the
//! observer must add no labels.

use anyhow::{Result as AnyResult, ensure};
use metrics_util::MetricKind;
use metrics_util::debugging::{DebugValue, DebuggingRecorder};
use minijinja::value::Value;
use rstest::rstest;

use super::support::{RecordingObserver, install_ok, observer, spy};
use super::{Probe, counting_probe, definition};
use crate::manifest::jinja_macros::render_template;

const INVOCATIONS: &str = "netsuke_manifest_macro_invocations_total";
const RENDERS: &str = "netsuke_manifest_template_renders_total";

/// One drained metrics snapshot.
type Snapshot = Vec<(
    metrics_util::CompositeKey,
    Option<metrics::Unit>,
    Option<metrics::SharedString>,
    DebugValue,
)>;

/// Run `invoke` under a local recorder and return its result and snapshot.
fn recorded<T>(invoke: impl FnOnce() -> T) -> (T, Snapshot) {
    let recorder = DebuggingRecorder::new();
    let snapshotter = recorder.snapshotter();
    let value = metrics::with_local_recorder(&recorder, invoke);
    (value, snapshotter.snapshot().into_vec())
}

/// Return the counter value for `name` with an `outcome` label.
fn outcome_count(snapshot: &Snapshot, name: &str, outcome: &str) -> u64 {
    snapshot
        .iter()
        .filter_map(|(key, _unit, _description, value)| {
            if key.kind() != MetricKind::Counter || key.key().name() != name {
                return None;
            }
            let has_outcome = key
                .key()
                .labels()
                .any(|label| label.key() == "outcome" && label.value() == outcome);
            match value {
                DebugValue::Counter(count) if has_outcome => Some(*count),
                _ => None,
            }
        })
        .sum()
}

/// Return every render counter value for `has_macro_imports`.
fn render_count(snapshot: &Snapshot, has_imports: &str, outcome: &str) -> u64 {
    snapshot
        .iter()
        .filter_map(|(key, _unit, _description, value)| {
            if key.kind() != MetricKind::Counter || key.key().name() != RENDERS {
                return None;
            }
            let labels: Vec<_> = key.key().labels().collect();
            let has_outcome = labels
                .iter()
                .any(|label| label.key() == "outcome" && label.value() == outcome);
            let has_imports_label = labels
                .iter()
                .any(|label| label.key() == "has_macro_imports" && label.value() == has_imports);
            match value {
                DebugValue::Counter(count) if has_outcome && has_imports_label => Some(*count),
                _ => None,
            }
        })
        .sum()
}

/// The template path emits a render counter and no invocation counter.
#[rstest]
fn spied_template_path_emits_no_invocation_metric(
    observer: RecordingObserver,
    counting_probe: Probe,
) -> AnyResult<()> {
    let definitions = [definition("greet(name='World')", "Hello {{ name }}")];
    let installed = install_ok(&definitions, &[spy("greet")], &observer, &counting_probe)?;

    let (rendered, snapshot) =
        recorded(|| render_template(&installed.installed, "{{ greet('Ada') }}", &()));
    ensure!(
        rendered? == "Hello Ada",
        "the spied template call should render"
    );
    ensure!(
        outcome_count(&snapshot, INVOCATIONS, "success") == 0,
        "the template path must not emit an invocation increment"
    );
    ensure!(
        render_count(&snapshot, "true", "success") == 1,
        "the template path should emit exactly one render increment"
    );
    Ok(())
}

/// The expression path emits exactly one invocation increment.
#[rstest]
fn spied_expression_path_emits_one_invocation_metric(
    observer: RecordingObserver,
    counting_probe: Probe,
) -> AnyResult<()> {
    let definitions = [definition("greet(name='World')", "Hello {{ name }}")];
    let installed = install_ok(&definitions, &[spy("greet")], &observer, &counting_probe)?;

    let (rendered, snapshot) = recorded(|| {
        installed
            .installed
            .compile_expression("greet('Ada')")
            .and_then(|expression| expression.eval(()))
    });
    ensure!(
        rendered? == Value::from("Hello Ada"),
        "the spied expression call should render"
    );
    ensure!(
        outcome_count(&snapshot, INVOCATIONS, "success") == 1,
        "the expression path should emit exactly one invocation increment"
    );
    Ok(())
}

/// Render counters are unchanged by the observer.
#[rstest]
fn render_counters_match_the_baseline(
    observer: RecordingObserver,
    counting_probe: Probe,
) -> AnyResult<()> {
    let definitions = [definition("greet(name='World')", "Hello {{ name }}")];
    let installed = install_ok(&definitions, &[spy("greet")], &observer, &counting_probe)?;

    let (baseline_rendered, baseline_snapshot) =
        recorded(|| render_template(&installed.baseline, "{{ greet('Ada') }}", &()));
    let (spied_rendered, spied_snapshot) =
        recorded(|| render_template(&installed.installed, "{{ greet('Ada') }}", &()));
    ensure!(
        baseline_rendered? == spied_rendered?,
        "the spy changed the rendered text"
    );
    for outcome in ["success", "error"] {
        ensure!(
            render_count(&baseline_snapshot, "true", outcome)
                == render_count(&spied_snapshot, "true", outcome),
            "render counters differ for outcome {outcome}"
        );
    }
    Ok(())
}

/// The observer adds no label and no manifest-controlled value.
#[rstest]
fn the_observer_adds_no_labels(
    observer: RecordingObserver,
    counting_probe: Probe,
) -> AnyResult<()> {
    let definitions = [definition("greet(name='World')", "Hello {{ name }}")];
    let installed = install_ok(&definitions, &[spy("greet")], &observer, &counting_probe)?;
    let (_rendered, snapshot) =
        recorded(|| render_template(&installed.installed, "{{ greet('secret_value') }}", &()));

    for (key, _unit, _description, _value) in &snapshot {
        let name = key.key().name();
        for label in key.key().labels() {
            let allowed = matches!(
                (name, label.key()),
                (INVOCATIONS | RENDERS, "outcome")
                    | (RENDERS, "has_macro_imports")
                    | (_, "stage" | "budget")
            );
            ensure!(allowed, "unexpected label {} on {name}", label.key());
            ensure!(
                !label.value().contains("secret_value") && !label.value().contains("greet"),
                "manifest data reached a label: {}={}",
                label.key(),
                label.value()
            );
        }
    }
    Ok(())
}
