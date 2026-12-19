//! Unit tests for the bounded graph publication helpers.
//!
//! The helpers and their request type stay in the parent module; these
//! tests pin the refusal and publication boundaries they own.

use std::path::Path;

use anyhow::Result;
use camino::{Utf8Path, Utf8PathBuf};

use super::RenderFailure;
use crate::cli::{Cli, Commands, GraphArgs};
use crate::graph_view::command::CommandNode;
use crate::graph_view::render::ArtifactBudgetError;
use crate::graph_view::{CommandGraphView, NodeKind};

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
fn assert_budget_refusal(result: std::result::Result<String, RenderFailure>, limit: usize) {
    let RenderFailure::Budget(budget) =
        result.expect_err("an undersized ceiling must refuse output")
    else {
        panic!("the refusal must carry a budget failure");
    };
    let ArtifactBudgetError::Exceeded {
        limit: refused,
        required,
        message,
    } = &budget
    else {
        panic!("the refusal must be a byte-budget overflow: {budget:?}");
    };
    assert_eq!(
        *refused, limit,
        "the refusal must carry the {limit}-byte ceiling: {budget:?}"
    );
    assert!(
        *required > *refused,
        "the lower bound must exceed the ceiling it crossed: {budget:?}"
    );
    let rendered = message.to_string();
    assert!(
        rendered.contains(&required.to_string()) && rendered.contains(&limit.to_string()),
        "the diagnostic must name the required lower bound and the ceiling: {rendered}"
    );
}

mod artefact;
mod json;
mod publish;
mod reason_tests;
mod telemetry_tests;
