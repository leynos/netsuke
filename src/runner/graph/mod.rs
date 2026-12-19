//! Dispatch, projection, and rendering for the `graph` subcommand.
//!
//! The runner builds the in-process [`BuildGraph`], projects it through
//! [`CommandGraphView`], and renders the deterministic projection to DOT or
//! HTML inside a bounded buffer. Refusal classification and telemetry live in
//! `refusal.rs`, and output routing lives in `output.rs`, so this module only
//! coordinates the command.

pub(super) mod generation;
mod output;
mod refusal;
pub(crate) mod telemetry;
pub use telemetry::{
    GRAPH_REFUSALS_TOTAL, GRAPH_RENDERS_TOTAL, record_refusal as record_graph_refusal,
    record_render as record_graph_render,
};

use anyhow::{Context, Result};
use tracing::info;

use crate::cli::{Cli, GraphArgs};
use crate::graph_view::CommandGraphView;
use crate::graph_view::budget::DEFAULT_MAX_RENDERED_BYTES;
use crate::graph_view::render::dot::render_dot;
use crate::graph_view::render::{ArtifactBudgetError, BoundedBuffer};
use crate::graph_view::render_html::HtmlRenderer;
use crate::localization::{self, keys};
use crate::result_json;
use crate::status::{LocalizationKey, PipelineStage, report_pipeline_stage};

use super::path_helpers::{ensure_manifest_exists_or_error, resolve_manifest_path};
use super::{ExecutionContext, generation as build_generation, load_manifest_with_stage_reporting};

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
            refusal::record_projection_refusal(&error);
            return Err(error).context(localization::message(keys::RUNNER_CONTEXT_RENDER_GRAPH));
        }
    };

    let status_key: LocalizationKey = if args.html {
        keys::STATUS_TOOL_GRAPH_HTML.into()
    } else {
        keys::STATUS_TOOL_GRAPH.into()
    };
    report_pipeline_stage(reporter, PipelineStage::GraphRendering, Some(status_key));

    let rendered = match render_artefact(ArtefactRequest {
        view: &view,
        html: args.html,
        locale: cli.locale.as_deref(),
        limit: DEFAULT_MAX_RENDERED_BYTES,
    }) {
        Ok(rendered) => rendered,
        Err(failure) => {
            if let RenderFailure::Budget(error) = &failure {
                refusal::record_artefact_refusal(error, refusal::DOT_HTML_SURFACE);
            }
            return Err(failure.into_command_error());
        }
    };
    output::write_graph_artefact(cli, args.output.as_deref(), &rendered)?;
    telemetry::record_render("success", graph_format(args));
    reporter.report_complete(status_key);
    Ok(())
}

/// Return the fixed format label for the requested artefact.
const fn graph_format(args: &GraphArgs) -> &'static str {
    if args.html { "html" } else { "dot" }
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

impl RenderFailure {
    /// Convert into the contextual command error without recording telemetry.
    fn into_command_error(self) -> anyhow::Error {
        let context = localization::message(keys::RUNNER_CONTEXT_RENDER_GRAPH);
        match self {
            Self::Budget(error) => anyhow::Error::new(error).context(context),
            Self::Render(error) => error.context(context),
        }
    }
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

#[cfg(test)]
mod tests;
