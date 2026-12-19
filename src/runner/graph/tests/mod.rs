//! Unit tests for the bounded graph runner and its publication boundaries.
//!
//! Shared fixtures build minimal views and manifests, and drive the real
//! `graph` command under a local metrics recorder so each test observes the
//! counter and destination behaviour at the command boundary.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use camino::{Utf8Path, Utf8PathBuf};
use metrics_util::debugging::{DebugValue, DebuggingRecorder};
use test_support::fs as test_fs;

use super::RenderFailure;
use crate::cli::{Cli, Commands, GraphArgs};
use crate::display_plan::{TerminalFacts, resolve_display_plan};
use crate::graph_view::command::CommandNode;
use crate::graph_view::render::ArtifactBudgetError;
use crate::graph_view::{CommandGraphView, NodeKind};
use crate::runner::run;

/// One recorded metric: composite key, unit, description, and value.
type SnapshotEntry = (
    metrics_util::CompositeKey,
    Option<metrics::Unit>,
    Option<metrics::SharedString>,
    DebugValue,
);

/// Return an empty view whose DOT document is a fixed small size.
fn empty_view() -> CommandGraphView<'static> {
    CommandGraphView {
        default_targets: Vec::new(),
        nodes: Vec::new(),
        edges: Vec::new(),
    }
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

/// Write a minimal single-target manifest under `directory`.
fn write_manifest(directory: &Path) -> Result<PathBuf> {
    let manifest = directory.join("Netsukefile");
    test_fs::write(
        &manifest,
        concat!(
            "netsuke_version: \"1.0.0\"\r\n",
            "targets:\r\n",
            "  - name: \"out/app\"\r\n",
            "    command: \"true\"\r\n",
        ),
    )
    .context("write telemetry manifest")?;
    Ok(manifest)
}

/// Write a manifest whose rule description is amplified across many outputs.
///
/// The projection charges the description once per edge, so the modelled
/// projection stays small while the DOT artefact repeats the description for
/// every node and crosses the publication ceiling.
fn write_render_budget_manifest(path: &Path) -> Result<()> {
    let mut text =
        String::from("netsuke_version: \"1.0.0\"\nrules:\n  - name: big\n    description: \"");
    text.push_str(&"a".repeat(131_072));
    text.push_str("\"\n    command: \"true\"\ntargets:\n  - name:\n");
    for index in 0..1_000 {
        writeln!(text, "      - \"out/{index:04}\"")?;
    }
    text.push_str("    rule: big\n");
    test_fs::write(path, text).context("write render-budget manifest")
}

/// Convert a test path into the UTF-8 CLI boundary type.
fn utf8(path: &Path) -> Result<Utf8PathBuf> {
    Utf8PathBuf::from_path_buf(path.to_path_buf())
        .map_err(|raw| anyhow::anyhow!("non-UTF-8 test path: {}", raw.display()))
}

/// Build a `graph` CLI rooted in `directory`.
fn graph_cli(directory: &Path, manifest: &Path, args: GraphArgs) -> Result<Cli> {
    Ok(Cli {
        file: utf8(manifest)?,
        directory: Some(utf8(directory)?),
        command: Some(Commands::Graph(args)),
        ..Cli::default()
    })
}

/// Return the recorded counter value for `name` under exactly `labels`.
fn counter(snapshot: &[SnapshotEntry], name: &str, labels: &[(&str, &str)]) -> Option<u64> {
    let expected: std::collections::BTreeSet<(&str, &str)> = labels.iter().copied().collect();
    snapshot.iter().find_map(|(metric, _, _, value)| {
        let actual: std::collections::BTreeSet<(&str, &str)> = metric
            .key()
            .labels()
            .map(|label| (label.key(), label.value()))
            .collect();
        let is_match = metric.key().name() == name && actual == expected;
        match value {
            DebugValue::Counter(count) if is_match => Some(*count),
            _ => None,
        }
    })
}

/// Run `cli` under a local recorder and return its outcome and the snapshot.
fn run_recorded(cli: &Cli) -> (Result<()>, Vec<SnapshotEntry>) {
    let recorder = DebuggingRecorder::new();
    let snapshotter = recorder.snapshotter();
    metrics::with_local_recorder(&recorder, || {
        let plan = resolve_display_plan(cli.display_policies(), TerminalFacts::default());
        let result = run(cli, plan);
        (result, snapshotter.snapshot().into_vec())
    })
}

mod artefact;
mod json;
mod publish;
mod reason_tests;
mod telemetry_tests;
