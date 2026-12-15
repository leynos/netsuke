//! JSON result envelope boundaries: escaping, exact limits, and refusal.

use anyhow::{Context, Result, ensure};
use rstest::rstest;

use super::super::render_json_result;
use super::assert_budget_refusal;
use crate::result_json;
use metrics_util::debugging::DebuggingRecorder;

#[rstest]
#[case::plain(Some("graph"))]
#[case::escaped(Some("line\n\"quoted\""))]
fn render_json_result_refuses_an_undersized_ceiling(#[case] content: Option<&str>) {
    assert_budget_refusal(render_json_result(content, 8), 8);
}

#[test]
fn render_json_result_matches_the_unbounded_serializer() -> Result<()> {
    for content in [Some("graph"), Some("line\n\"quoted\"")] {
        let bounded = render_json_result(content, 1_048_576)?;
        let unbounded =
            result_json::render_result_json("graph", content).context("unbounded JSON")?;
        ensure!(
            bounded == unbounded,
            "the bounded envelope must match the unbounded serializer"
        );
        let below = bounded.len() - 1;
        assert_budget_refusal(render_json_result(content, below), below);
        ensure!(
            render_json_result(content, bounded.len())? == bounded,
            "the exact envelope length must be admitted unchanged"
        );
    }
    Ok(())
}

#[test]
fn render_json_result_refuses_inside_escaped_content() -> Result<()> {
    let content = "line\n\"quoted\"";
    let full = render_json_result(Some(content), 1_048_576)?;
    let marker = "line\\n\\\"quoted\\\"";
    let position = full.find(marker).context("locate the escaped content")?;
    let limit = position + 1;
    assert_budget_refusal(render_json_result(Some(content), limit), limit);
    Ok(())
}

#[test]
fn render_json_result_admits_an_envelope_within_the_limit() -> Result<()> {
    let json = render_json_result(Some("graph"), 1_048_576)?;
    ensure!(
        json.contains("\"command\": \"graph\""),
        "the admitted envelope must carry the graph command: {json:.80}"
    );
    Ok(())
}

#[test]
fn render_json_result_escapes_control_and_quote_content() -> Result<()> {
    let json = render_json_result(Some("line\n\"quoted\""), 1_048_576)?;
    ensure!(
        json.contains("line\\n\\\"quoted\\\""),
        "the envelope must JSON-escape content: {json:.120}"
    );
    Ok(())
}

/// A refused JSON envelope records the `json_result` refusal counter.
#[test]
fn render_json_result_refusal_records_json_result_surface() -> Result<()> {
    let recorder = DebuggingRecorder::new();
    let snapshotter = recorder.snapshotter();
    let refused = metrics::with_local_recorder(&recorder, || {
        let result = render_json_result(Some("graph"), 8);
        (result, snapshotter.snapshot().into_vec())
    });
    let (result, snapshot) = refused;
    let error = result.expect_err("an eight-byte ceiling must refuse the envelope");
    ensure!(
        error
            .downcast_ref::<crate::graph_view::render::ArtifactBudgetError>()
            .is_some(),
        "the envelope refusal must be the typed budget error: {error}"
    );
    let refusal = snapshot.iter().find_map(|(metric, _, _, value)| {
        let labels: Vec<(&str, &str)> = metric
            .key()
            .labels()
            .map(|label| (label.key(), label.value()))
            .collect();
        (metric.key().name() == "netsuke_runner_graph_refusals_total"
            && labels.contains(&("reason", "artefact_byte_budget"))
            && labels.contains(&("surface", "json_result")))
        .then_some(match value {
            metrics_util::debugging::DebugValue::Counter(count) => *count,
            _ => 0,
        })
    });
    ensure!(
        refusal == Some(1),
        "the JSON refusal must record one json_result counter: {snapshot:?}"
    );
    Ok(())
}
