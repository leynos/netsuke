//! Dispatch and artefact-writing for the `graph` subcommand.
//!
//! The runner builds the in-process [`BuildGraph`], projects it through
//! [`GraphView`], and hands the deterministic projection to one of two
//! adapters: [`DotRenderer`] by default, [`HtmlRenderer`] when `--html` is
//! set. The rendered artefact is then written via the shared
//! [`super::process`] sinks, honouring the `-` stdout sentinel and
//! `-C/--directory` resolution for relative `--output` paths.

pub(super) mod generation;

use anyhow::{Context, Result};
use std::path::Path;
use tracing::{info, warn};

use crate::cli::{Cli, GraphArgs};
use crate::graph_view::budget::{DEFAULT_MAX_JSON_RESULT_BYTES, DEFAULT_MAX_RENDERED_BYTES};
use crate::graph_view::render::{ArtifactBudgetError, BoundedBuffer, GraphRenderer};
use crate::graph_view::render_dot::DotRenderer;
use crate::graph_view::render_html::HtmlRenderer;
use crate::graph_view::{GraphView, GraphViewError};
use crate::localization::{self, keys};
use crate::result_json;
use crate::status::{LocalizationKey, PipelineStage, report_pipeline_stage};

use super::path_helpers::{
    ensure_manifest_exists_or_error, resolve_manifest_path, resolve_output_path,
};
use super::{
    ExecutionContext, generation as build_generation, load_manifest_with_stage_reporting, process,
};

/// Render the build graph in-process and write the selected artefact.
///
/// Loads and validates the manifest, projects it through the bounded
/// [`GraphView`] projection, renders DOT or HTML per the `--html` flag under
/// the artefact byte ceiling, and reports the rendering stage. The `--json`
/// envelope is buffered under its own ceiling before publication.
///
/// # Errors
///
/// Returns an error when the manifest cannot be resolved, loaded, or validated,
/// when the projection or rendered artefact exceeds its fixed budget, when
/// rendering fails, or when the artefact cannot be written.
pub(super) fn handle_graph(
    cli: &Cli,
    args: &GraphArgs,
    context: &ExecutionContext<'_>,
) -> Result<()> {
    let reporter = context.reporter;
    info!(
        target: "netsuke::subcommand",
        subcommand = "graph",
        html = args.html,
        "Rendering build graph in-process"
    );
    let manifest_path = resolve_manifest_path(cli)?;
    ensure_manifest_exists_or_error(cli, reporter, &manifest_path)?;
    let inputs =
        build_generation::ManifestLoadInputs::from_cli(cli, context.graph_generation.recipe_shell)?;
    let manifest = load_manifest_with_stage_reporting(&manifest_path, &inputs, reporter)?;
    report_pipeline_stage(reporter, PipelineStage::IrGenerationValidation, None);
    let graph = build_generation::build_graph(&manifest, &inputs.budget_limits)?;
    let view = match GraphView::try_from_build_graph(&graph) {
        Ok(view) => view,
        Err(error) => {
            log_projection_refusal(&error);
            return Err(error).context(localization::message(keys::RUNNER_CONTEXT_RENDER_GRAPH));
        }
    };

    let status_key: LocalizationKey = if args.html {
        keys::STATUS_TOOL_GRAPH_HTML.into()
    } else {
        keys::STATUS_TOOL_GRAPH.into()
    };
    report_pipeline_stage(reporter, PipelineStage::GraphRendering, Some(status_key));

    render_and_publish(
        ArtefactRequest {
            view: &view,
            html: args.html,
            locale: cli.locale.as_deref(),
            limit: DEFAULT_MAX_RENDERED_BYTES,
        },
        |rendered| write_graph_artefact(cli, args.output.as_deref(), rendered),
    )?;
    reporter.report_complete(status_key);
    Ok(())
}

/// One graph artefact render request.
#[derive(Clone, Copy)]
struct ArtefactRequest<'a> {
    /// Projection to render.
    view: &'a GraphView,
    /// Select HTML instead of DOT.
    html: bool,
    /// Page language for the HTML renderer.
    locale: Option<&'a str>,
    /// Byte ceiling for the rendered artefact.
    limit: usize,
}

/// Render a request into a bounded artefact buffer.
///
/// The ceiling is part of the request so a unit test can prove that an
/// undersized cap refuses the document instead of silently publishing it.
///
/// # Errors
///
/// Returns an error when rendering fails or the rendered artefact exceeds the
/// request's `limit`.
fn render_artefact(request: ArtefactRequest<'_>) -> Result<String> {
    let ArtefactRequest {
        view,
        html,
        locale,
        limit,
    } = request;
    let mut buffer = BoundedBuffer::new(limit);
    let render_result = if html {
        HtmlRenderer::new(locale).render(view, &mut buffer)
    } else {
        DotRenderer::new().render(view, &mut buffer)
    };
    let rendered = match buffer.into_string() {
        Ok(rendered) => rendered,
        Err(error) => {
            log_artefact_refusal(&error, "dot_html");
            return Err(error).context(localization::message(keys::RUNNER_CONTEXT_RENDER_GRAPH));
        }
    };
    render_result.context(localization::message(keys::RUNNER_CONTEXT_RENDER_GRAPH))?;
    Ok(rendered)
}

/// Serialize the graph JSON result under `limit`.
///
/// The ceiling is a parameter for the same reason as [`render_artefact`].
///
/// # Errors
///
/// Returns an error when serialization fails or the envelope exceeds `limit`.
fn render_json_result(content: Option<&str>, limit: usize) -> Result<String> {
    let mut buffer = BoundedBuffer::new(limit);
    let json_result = result_json::write_result_json("graph", content, &mut buffer);
    let rendered = match buffer.into_string() {
        Ok(rendered) => rendered,
        Err(error) => {
            log_artefact_refusal(&error, "json_result");
            return Err(error).context(localization::message(keys::RUNNER_CONTEXT_RENDER_GRAPH));
        }
    };
    json_result.context(localization::message(keys::RUNNER_CONTEXT_RENDER_GRAPH))?;
    Ok(rendered)
}

/// Render a request, then publish it through `write`.
///
/// The publish step runs only after rendering succeeds, so a refusal leaves an
/// absent or pre-existing destination untouched.
///
/// # Errors
///
/// Returns an error when rendering or publication fails.
fn render_and_publish(
    request: ArtefactRequest<'_>,
    write: impl FnOnce(&str) -> Result<()>,
) -> Result<()> {
    let rendered = render_artefact(request)?;
    write(&rendered)
}

/// Emit one bounded diagnostic when a projection budget refuses a graph.
fn log_projection_refusal(error: &GraphViewError) {
    match error {
        GraphViewError::EdgeBudgetExceeded {
            required, limit, ..
        } => warn!(
            target: "netsuke::graph",
            reason = "projection_edge_budget",
            required = *required,
            limit = *limit,
            "Graph projection exceeded its edge budget"
        ),
        GraphViewError::ByteBudgetExceeded {
            required, limit, ..
        } => warn!(
            target: "netsuke::graph",
            reason = "projection_byte_budget",
            required = *required,
            limit = *limit,
            "Graph projection exceeded its byte budget"
        ),
    }
}

/// Emit one bounded diagnostic when a publication ceiling refuses an artefact.
fn log_artefact_refusal(error: &ArtifactBudgetError, surface: &'static str) {
    match error {
        ArtifactBudgetError::Exceeded { limit, .. } => warn!(
            target: "netsuke::graph",
            reason = "artefact_budget",
            surface,
            limit = *limit,
            "Graph artefact exceeded its byte budget"
        ),
        ArtifactBudgetError::NotUtf8 { .. } => warn!(
            target: "netsuke::graph",
            reason = "artefact_encoding",
            surface,
            "Graph artefact was not valid UTF-8"
        ),
    }
}

/// Write the rendered graph to stdout, an output file, or a JSON envelope.
///
/// # Errors
///
/// Returns an error when the output cannot be written.
fn write_graph_artefact(cli: &Cli, output: Option<&Path>, content: &str) -> Result<()> {
    if cli.json {
        return write_json_graph_artefact(cli, output, content);
    }
    match output {
        None => process::write_text_stdout(content),
        Some(path) if process::is_stdout_path(path) => process::write_text_stdout(content),
        Some(path) => {
            let resolved = resolve_output_path(cli, path);
            process::write_text_file(resolved.as_ref(), content)
        }
    }
}

/// Write the rendered graph and its JSON result document under `--json`.
///
/// A real output path receives the rendered graph while the JSON client
/// document goes to stdout; a stdout path embeds the graph in the result.
///
/// # Errors
///
/// Returns an error when the output cannot be written.
fn write_json_graph_artefact(cli: &Cli, output: Option<&Path>, content: &str) -> Result<()> {
    match output.filter(|path| !process::is_stdout_path(path)) {
        Some(path) => {
            let resolved = resolve_output_path(cli, path);
            process::write_text_file(resolved.as_ref(), content)?;
            write_json_result(None)
        }
        None => write_json_result(Some(content)),
    }
}

/// Render the `graph` JSON result envelope and write it to stdout.
///
/// # Errors
///
/// Returns an error when JSON serialization or the stdout write fails.
fn write_json_result(content: Option<&str>) -> Result<()> {
    let rendered = render_json_result(content, DEFAULT_MAX_JSON_RESULT_BYTES)?;
    process::write_text_stdout(&rendered)
}

#[cfg(test)]
mod tests {
    //! Unit tests for the bounded graph publication helpers.

    use std::cell::{Cell, RefCell};

    use std::path::Path;

    use anyhow::{Context, Result, ensure};
    use camino::Utf8PathBuf;
    use rstest::rstest;
    use test_support::fs as test_fs;

    use super::{ArtefactRequest, render_and_publish, render_artefact, render_json_result};
    use crate::graph_view::render::ArtifactBudgetError;
    use crate::graph_view::{GraphView, NodeKind, NodeView};

    /// Return an empty view whose DOT document is a fixed small size.
    fn empty_view() -> GraphView {
        GraphView {
            default_targets: Vec::new(),
            nodes: Vec::new(),
            edges: Vec::new(),
            limit: None,
        }
    }

    /// Return a view whose path needs both DOT and HTML escaping.
    fn escaped_view() -> GraphView {
        GraphView {
            default_targets: Vec::new(),
            nodes: vec![NodeView {
                path: Utf8PathBuf::from("src/a<b>&c.c"),
                kind: NodeKind::Source,
                action_id: None,
                description: None,
            }],
            edges: Vec::new(),
            limit: None,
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

    /// Render an empty DOT view under `limit` and write it to `path`.
    fn publish_to(path: &Path, limit: usize) -> Result<()> {
        render_and_publish(
            ArtefactRequest {
                view: &empty_view(),
                html: false,
                locale: None,
                limit,
            },
            |content| {
                test_fs::write(path, content)?;
                Ok(())
            },
        )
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

    #[rstest]
    #[case::absent(false)]
    #[case::preexisting(true)]
    fn render_and_publish_leaves_the_destination_unchanged(#[case] seed: bool) -> Result<()> {
        let temp = tempfile::tempdir().context("create publication tempdir")?;
        let path = temp.path().join("graph.dot");
        if seed {
            test_fs::write(&path, "original").context("seed the destination")?;
        }
        let result = publish_to(&path, 8);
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
}
