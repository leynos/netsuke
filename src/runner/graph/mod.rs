//! Dispatch and artefact-writing for the `graph` subcommand.
//!
//! The runner builds the in-process [`BuildGraph`], projects it through
//! [`CommandGraphView`], and hands the deterministic projection to one of two
//! adapters: [`DotRenderer`] by default, [`HtmlRenderer`] when `--html` is
//! set. The rendered artefact is then written via the shared
//! [`super::process`] sinks, honouring the `-` stdout sentinel and
//! `-C/--directory` resolution for relative `--output` paths.

pub(super) mod generation;
pub(crate) mod telemetry;
pub use telemetry::{
    GRAPH_REFUSALS_TOTAL, GRAPH_RENDERS_TOTAL, record_refusal as record_graph_refusal,
    record_render as record_graph_render,
};

use anyhow::{Context, Result};
use std::path::Path;
use tracing::{info, warn};

use crate::cli::{Cli, GraphArgs};
use crate::graph_view::budget::{DEFAULT_MAX_JSON_RESULT_BYTES, DEFAULT_MAX_RENDERED_BYTES};
use crate::graph_view::render::dot::render_dot;
use crate::graph_view::render::{ArtifactBudgetError, BoundedBuffer};
use crate::graph_view::render_html::HtmlRenderer;
use crate::graph_view::{CommandGraphView, GraphViewError};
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
/// [`CommandGraphView`] projection, renders DOT or HTML per the `--html` flag
/// under the artefact byte ceiling, and reports the rendering stage. The
/// `--json` envelope is buffered under its own ceiling before publication.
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
    let view = match CommandGraphView::try_from_build_graph(&graph) {
        Ok(view) => view,
        Err(error) => {
            record_projection_refusal(&error);
            return Err(error).context(localization::message(keys::RUNNER_CONTEXT_RENDER_GRAPH));
        }
    };

    let status_key: LocalizationKey = if args.html {
        keys::STATUS_TOOL_GRAPH_HTML.into()
    } else {
        keys::STATUS_TOOL_GRAPH.into()
    };
    report_pipeline_stage(reporter, PipelineStage::GraphRendering, Some(status_key));

    publish_graph_artefact(
        cli,
        args.output.as_deref(),
        ArtefactRequest {
            view: &view,
            html: args.html,
            locale: cli.locale.as_deref(),
            limit: DEFAULT_MAX_RENDERED_BYTES,
        },
    )?;
    telemetry::record_render("success", graph_format(args));
    reporter.report_complete(status_key);
    Ok(())
}

/// Return the fixed format label for the requested artefact.
const fn graph_format(args: &GraphArgs) -> &'static str {
    if args.html { "html" } else { "dot" }
}

/// Return the fixed refusal reason for a projection ceiling.
const fn projection_reason(error: &GraphViewError) -> &'static str {
    match error {
        GraphViewError::TooManyEdges { .. } => "projection_edge_budget",
        GraphViewError::ReferenceOverflow { .. } => "projection_reference_budget",
        GraphViewError::ProjectionTooLarge { .. } => "projection_byte_budget",
    }
}

/// One graph artefact render request.
#[derive(Clone, Copy)]
struct ArtefactRequest<'a> {
    /// Projection to render.
    view: &'a CommandGraphView<'a>,
    /// Select HTML instead of DOT.
    html: bool,
    /// Page language for the HTML renderer.
    locale: Option<&'a str>,
    /// Byte ceiling for the rendered artefact.
    limit: usize,
}

/// Failure from one bounded rendering step before publication.
#[derive(Debug, thiserror::Error)]
enum RenderFailure {
    /// The bounded buffer refused output at its ceiling or encoding.
    #[error("{0}")]
    Budget(#[from] ArtifactBudgetError),
    /// The renderer or serializer failed for another reason.
    #[error("{0}")]
    Render(anyhow::Error),
}

/// Render a request into a bounded artefact buffer.
///
/// The ceiling is part of the request so a unit test can prove that an
/// undersized cap refuses the document instead of silently publishing it. This
/// function has no side effects: the command boundary records refusals.
///
/// # Errors
///
/// Returns [`RenderFailure::Budget`] when the rendered artefact exceeds the
/// request's `limit` or is not valid UTF-8, and [`RenderFailure::Render`] when
/// rendering fails.
fn render_artefact(request: ArtefactRequest<'_>) -> Result<String, RenderFailure> {
    let ArtefactRequest {
        view,
        html,
        locale,
        limit,
    } = request;
    let mut buffer = BoundedBuffer::new(limit);
    let render_result = if html {
        HtmlRenderer::new(locale).render_graph(view, &mut buffer)
    } else {
        render_dot(view, &mut buffer)
    };
    let rendered = buffer.into_string()?;
    render_result.map_err(|error| RenderFailure::Render(error.into()))?;
    Ok(rendered)
}

/// Serialize the graph JSON result under `limit`.
///
/// The ceiling is a parameter for the same reason as [`render_artefact`]. This
/// function has no side effects: the command boundary records refusals.
///
/// # Errors
///
/// Returns [`RenderFailure::Budget`] when the envelope exceeds `limit` or is
/// not valid UTF-8, and [`RenderFailure::Render`] when serialization fails.
fn render_json_result(content: Option<&str>, limit: usize) -> Result<String, RenderFailure> {
    let mut buffer = BoundedBuffer::new(limit);
    let json_result = result_json::write_result_json("graph", content, &mut buffer);
    let rendered = buffer.into_string()?;
    json_result.map_err(|error| RenderFailure::Render(error.into()))?;
    Ok(rendered)
}

/// Render a projection and publish it through the production graph sinks.
///
/// # Errors
///
/// Returns an error when rendering or publication fails.
fn publish_graph_artefact(
    cli: &Cli,
    output: Option<&Path>,
    request: ArtefactRequest<'_>,
) -> Result<()> {
    let rendered =
        render_artefact(request).map_err(|failure| artefact_failure(failure, "dot_html"))?;
    write_graph_artefact(cli, output, &rendered)
}

/// Convert a render failure into a command error, recording a budget refusal
/// under `surface` first so every refusal surfaces in the orchestration layer.
fn artefact_failure(failure: RenderFailure, surface: &'static str) -> anyhow::Error {
    let context = localization::message(keys::RUNNER_CONTEXT_RENDER_GRAPH);
    match failure {
        RenderFailure::Budget(error) => {
            record_artefact_refusal(&error, surface);
            anyhow::Error::new(error).context(context)
        }
        RenderFailure::Render(error) => error.context(context),
    }
}

/// Record and log one artefact refusal for its publication surface.
fn record_artefact_refusal(error: &ArtifactBudgetError, surface: &'static str) {
    telemetry::record_refusal(artefact_reason(error), surface);
    log_artefact_refusal(error, surface);
}

/// Record and log one projection refusal at the command boundary.
fn record_projection_refusal(error: &GraphViewError) {
    telemetry::record_refusal(projection_reason(error), "projection");
    log_projection_refusal(error);
}

/// Emit one bounded diagnostic when a projection budget refuses a graph.
fn log_projection_refusal(error: &GraphViewError) {
    match error {
        GraphViewError::TooManyEdges {
            required, limit, ..
        } => warn!(
            target: "netsuke::graph",
            reason = "projection_edge_budget",
            required = *required,
            limit = *limit,
            "Graph projection exceeded its edge budget"
        ),
        GraphViewError::ReferenceOverflow {
            required, limit, ..
        } => warn!(
            target: "netsuke::graph",
            reason = "projection_reference_budget",
            required = *required,
            limit = *limit,
            "Graph projection exceeded its reference budget"
        ),
        GraphViewError::ProjectionTooLarge {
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

/// Return the fixed refusal reason for a publication ceiling.
const fn artefact_reason(error: &ArtifactBudgetError) -> &'static str {
    match error {
        ArtifactBudgetError::Exceeded { .. } => "artefact_byte_budget",
        ArtifactBudgetError::NotUtf8 { .. } => "artefact_encoding",
    }
}

/// Emit one bounded diagnostic when a publication ceiling refuses an artefact.
fn log_artefact_refusal(error: &ArtifactBudgetError, surface: &'static str) {
    match error {
        ArtifactBudgetError::Exceeded {
            limit, required, ..
        } => warn!(
            target: "netsuke::graph",
            reason = "artefact_budget",
            surface,
            limit = *limit,
            required_at_least = *required,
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
            write_json_result(None, DEFAULT_MAX_JSON_RESULT_BYTES)
        }
        None => write_json_result(Some(content), DEFAULT_MAX_JSON_RESULT_BYTES),
    }
}

/// Render the `graph` JSON result envelope under `limit` and write it to stdout.
///
/// Production passes [`DEFAULT_MAX_JSON_RESULT_BYTES`]; the limit is a
/// parameter so tests can drive a refusal through the real command boundary.
///
/// # Errors
///
/// Returns an error when the envelope exceeds `limit`, JSON serialization
/// fails, or the stdout write fails.
fn write_json_result(content: Option<&str>, limit: usize) -> Result<()> {
    let rendered = render_json_result(content, limit)
        .map_err(|failure| artefact_failure(failure, "json_result"))?;
    process::write_text_stdout(&rendered)
}

#[cfg(test)]
mod tests;
