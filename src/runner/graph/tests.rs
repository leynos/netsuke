//! Unit tests for the bounded graph publication helpers.
//!
//! The helpers and their request type stay in the parent module; these
//! tests pin the refusal and publication boundaries they own.

use std::cell::{Cell, RefCell};
use std::path::Path;

use anyhow::{Context, Result, ensure};
use camino::{Utf8Path, Utf8PathBuf};
use rstest::rstest;
use test_support::fs as test_fs;

use super::{
    ArtefactRequest, publish_graph_artefact, render_and_publish, render_artefact,
    render_json_result,
};
use crate::cli::{Cli, Commands, GraphArgs};
use crate::graph_view::command::CommandNode;
use crate::graph_view::render::ArtifactBudgetError;
use crate::graph_view::{CommandGraphView, NodeKind};
use crate::result_json;

/// Return an empty view whose DOT document is a fixed small size.
fn empty_view() -> CommandGraphView<'static> {
    CommandGraphView {
        default_targets: Vec::new(),
        nodes: Vec::new(),
        edges: Vec::new(),
    }
}

/// Build a CLI that resolves graph output inside `directory`.
fn cli_for(directory: &Path) -> Result<Cli> {
    let utf8_directory = Utf8PathBuf::from_path_buf(directory.to_path_buf())
        .map_err(|path| anyhow::anyhow!("temp directory is not UTF-8: {}", path.display()))?;
    Ok(Cli {
        directory: Some(utf8_directory),
        command: Some(Commands::Graph(GraphArgs::default())),
        ..Cli::default()
    })
}

/// Return a view whose path needs both DOT and HTML escaping.
fn escaped_view() -> CommandGraphView<'static> {
    CommandGraphView {
        default_targets: Vec::new(),
        nodes: vec![CommandNode {
            path: Utf8Path::new("src/a<b>&c.c"),
            kind: NodeKind::Source,
            action_id: None,
            description: None,
        }],
        edges: Vec::new(),
    }
}

/// Assert that `result` is the budget refusal at `limit`.
fn assert_budget_refusal(result: Result<String>, limit: usize) {
    let error = result.expect_err("an undersized ceiling must refuse output");
    let budget = error
        .downcast_ref::<ArtifactBudgetError>()
        .expect("the refusal must retain its budget error");
    assert!(
        matches!(
            budget,
            ArtifactBudgetError::Exceeded { limit: refused, .. } if *refused == limit
        ),
        "the refusal must carry the {limit}-byte ceiling: {budget:?}"
    );
}

/// Which renderer a refusal case drives.
#[derive(Clone, Copy)]
enum RefusalTarget {
    /// Plain DOT output.
    Dot,
    /// HTML output whose embedded DOT needs escaping.
    EscapedHtml,
}

#[rstest]
#[case::dot(RefusalTarget::Dot, 8)]
#[case::escaped_html(RefusalTarget::EscapedHtml, 32)]
fn render_artefact_refuses_an_undersized_ceiling(
    #[case] target: RefusalTarget,
    #[case] limit: usize,
) {
    let empty = empty_view();
    let escaped = escaped_view();
    let request = match target {
        RefusalTarget::Dot => ArtefactRequest {
            view: &empty,
            html: false,
            locale: None,
            limit,
        },
        RefusalTarget::EscapedHtml => ArtefactRequest {
            view: &escaped,
            html: true,
            locale: None,
            limit,
        },
    };
    assert_budget_refusal(render_artefact(request), limit);
}

#[test]
fn render_artefact_escapes_embedded_dot_content() -> Result<()> {
    let html = render_artefact(ArtefactRequest {
        view: &escaped_view(),
        html: true,
        locale: None,
        limit: 1_048_576,
    })?;
    ensure!(
        html.contains("src/a&lt;b&gt;&amp;c.c"),
        "the embedded DOT must be HTML-escaped in the page: {html:.120}"
    );
    Ok(())
}

#[test]
fn render_artefact_admits_exactly_its_rendered_length() -> Result<()> {
    let full = render_artefact(ArtefactRequest {
        view: &escaped_view(),
        html: true,
        locale: None,
        limit: 1_048_576,
    })?;
    let exact = render_artefact(ArtefactRequest {
        view: &escaped_view(),
        html: true,
        locale: None,
        limit: full.len(),
    })?;
    ensure!(
        exact == full,
        "the exact rendered length must be admitted unchanged"
    );
    let below = full.len() - 1;
    assert_budget_refusal(
        render_artefact(ArtefactRequest {
            view: &escaped_view(),
            html: true,
            locale: None,
            limit: below,
        }),
        below,
    );
    Ok(())
}

#[test]
fn render_artefact_refuses_inside_escaped_embedded_dot() -> Result<()> {
    let full = render_artefact(ArtefactRequest {
        view: &escaped_view(),
        html: true,
        locale: None,
        limit: 1_048_576,
    })?;
    let dot_start = full
        .find("<pre><code>\n")
        .context("locate the noscript DOT block")?
        + "<pre><code>\n".len();
    let dot_end = full
        .find("</code></pre>")
        .context("locate the noscript DOT terminator")?;
    let dot = full
        .get(dot_start..dot_end)
        .context("slice the DOT block")?;
    ensure!(
        dot.contains("src/a&lt;b&gt;&amp;c.c"),
        "the DOT block must carry the escaped path: {dot:.120}"
    );
    let mid = dot_start.midpoint(dot_end);
    assert_budget_refusal(
        render_artefact(ArtefactRequest {
            view: &escaped_view(),
            html: true,
            locale: None,
            limit: mid,
        }),
        mid,
    );
    Ok(())
}

#[test]
fn render_artefact_admits_a_document_within_the_limit() -> Result<()> {
    let dot = render_artefact(ArtefactRequest {
        view: &empty_view(),
        html: false,
        locale: None,
        limit: 4096,
    })?;
    ensure!(
        dot.starts_with("digraph netsuke {"),
        "the admitted artefact must be the DOT document: {dot:.40}"
    );
    Ok(())
}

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

#[rstest]
#[case::absent(false)]
#[case::preexisting(true)]
fn render_and_publish_leaves_the_destination_unchanged(#[case] seed: bool) -> Result<()> {
    let temp = tempfile::tempdir().context("create publication tempdir")?;
    let path = temp.path().join("graph.dot");
    if seed {
        test_fs::write(&path, "original").context("seed the destination")?;
    }
    let cli = cli_for(temp.path())?;
    let result = publish_graph_artefact(
        &cli,
        Some(path.as_path()),
        ArtefactRequest {
            view: &empty_view(),
            html: false,
            locale: None,
            limit: 8,
        },
    );
    ensure!(
        result.is_err(),
        "an eight-byte ceiling must refuse publication"
    );
    if seed {
        ensure!(
            test_fs::read_to_string(&path).context("read the destination")? == "original",
            "a refused artefact must not overwrite the destination"
        );
    } else {
        ensure!(
            !test_fs::exists(&path),
            "a refused artefact must not create the destination"
        );
    }
    Ok(())
}

#[test]
fn publish_graph_artefact_writes_an_admitted_file() -> Result<()> {
    let temp = tempfile::tempdir().context("create publication tempdir")?;
    let path = temp.path().join("graph.dot");
    let cli = cli_for(temp.path())?;
    publish_graph_artefact(
        &cli,
        Some(path.as_path()),
        ArtefactRequest {
            view: &empty_view(),
            html: false,
            locale: None,
            limit: 4096,
        },
    )?;
    let dot = test_fs::read_to_string(&path).context("read the published file")?;
    ensure!(
        dot.starts_with("digraph netsuke {"),
        "the published file must carry the DOT document"
    );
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
fn render_and_publish_does_not_touch_the_destination_on_refusal() {
    let published = Cell::new(false);
    let result = render_and_publish(
        ArtefactRequest {
            view: &empty_view(),
            html: false,
            locale: None,
            limit: 8,
        },
        |_| {
            published.set(true);
            Ok(())
        },
    );
    assert!(
        result.is_err(),
        "an eight-byte ceiling must refuse publication"
    );
    assert!(
        !published.get(),
        "a refused artefact must not reach the destination"
    );
}

#[test]
fn render_and_publish_publishes_an_admitted_artefact() -> Result<()> {
    let published = RefCell::new(String::new());
    render_and_publish(
        ArtefactRequest {
            view: &empty_view(),
            html: false,
            locale: None,
            limit: 4096,
        },
        |content| {
            *published.borrow_mut() = content.to_owned();
            Ok(())
        },
    )?;
    ensure!(
        published.borrow().starts_with("digraph netsuke {"),
        "the admitted artefact must reach the destination"
    );
    Ok(())
}

#[test]
fn render_artefact_is_byte_identical_across_runs() -> Result<()> {
    let first = render_artefact(ArtefactRequest {
        view: &empty_view(),
        html: false,
        locale: None,
        limit: 4096,
    })?;
    let second = render_artefact(ArtefactRequest {
        view: &empty_view(),
        html: false,
        locale: None,
        limit: 4096,
    })?;
    ensure!(
        first == second,
        "repeated renders must produce byte-identical artefacts"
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
