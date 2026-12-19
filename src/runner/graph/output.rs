//! Output routing for rendered graph artefacts.
//!
//! Publication policy stays in one module so renderers and refusal
//! classification change independently: a rendered DOT or HTML document goes
//! to stdout or a resolved file, while `--json` routes the document through
//! its separately bounded JSON result envelope.

use std::path::Path;

use anyhow::Result;

use super::super::path_helpers::resolve_output_path;
use super::super::process;
use super::{RenderFailure, refusal, render_json_result};
use crate::cli::Cli;
use crate::graph_view::budget::DEFAULT_MAX_JSON_RESULT_BYTES;

/// Write the rendered graph to stdout, an output file, or a JSON envelope.
///
/// # Errors
///
/// Returns an error when the output cannot be written.
pub(super) fn write_graph_artefact(cli: &Cli, output: Option<&Path>, content: &str) -> Result<()> {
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
/// A refused envelope records its refusal counter and diagnostic here.
///
/// # Errors
///
/// Returns an error when the envelope exceeds `limit`, JSON serialization
/// fails, or the stdout write fails.
pub(super) fn write_json_result(content: Option<&str>, limit: usize) -> Result<()> {
    let rendered = match render_json_result(content, limit) {
        Ok(rendered) => rendered,
        Err(failure) => {
            if let RenderFailure::Budget(error) = &failure {
                refusal::record_artefact_refusal(error, refusal::JSON_RESULT_SURFACE);
            }
            return Err(failure.into_command_error());
        }
    };
    process::write_text_stdout(&rendered)
}
