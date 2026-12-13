//! JSON result envelope boundaries: escaping, exact limits, and refusal.

use anyhow::{Context, Result, ensure};
use rstest::rstest;

use super::super::render_json_result;
use super::assert_budget_refusal;
use crate::result_json;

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
