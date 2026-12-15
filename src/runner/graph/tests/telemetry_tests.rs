//! Command-level tests that `handle_graph` records its graph telemetry.
//!
//! These drive the real `graph` runner through the shared `run` entry point
//! under a local metrics recorder, so they prove the counters are emitted on
//! the success and refusal paths of the command itself, not merely by the
//! emission helpers.

use std::fmt::Write as _;

use anyhow::{Context, Result, ensure};
use camino::Utf8PathBuf;
use metrics_util::debugging::{DebugValue, DebuggingRecorder};
use test_support::fs as test_fs;

use crate::cli::{Cli, Commands, GraphArgs};
use crate::display_plan::{TerminalFacts, resolve_display_plan};
use crate::runner::run;

/// One recorded metric: composite key, unit, description, and value.
type SnapshotEntry = (
    metrics_util::CompositeKey,
    Option<metrics::Unit>,
    Option<metrics::SharedString>,
    DebugValue,
);

/// Write a minimal single-target manifest under `directory`.
fn write_manifest(directory: &std::path::Path) -> Result<std::path::PathBuf> {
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

/// Convert a test path into the UTF-8 CLI boundary type.
fn utf8(path: &std::path::Path) -> Result<Utf8PathBuf> {
    Utf8PathBuf::from_path_buf(path.to_path_buf())
        .map_err(|raw| anyhow::anyhow!("non-UTF-8 test path: {}", raw.display()))
}

/// Build a `graph` CLI rooted in `directory`.
fn graph_cli(
    directory: &std::path::Path,
    manifest: &std::path::Path,
    args: GraphArgs,
) -> Result<Cli> {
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

/// Write a 320-output × 640-dependency cross-product manifest.
fn write_cross_product_manifest(path: &std::path::Path) -> Result<()> {
    let mut text = String::from("netsuke_version: \"1.0.0\"\ntargets:\n  - name:\n");
    for index in 0..320 {
        writeln!(text, "      - \"out/{index:04}\"")?;
    }
    text.push_str("    sources:\n");
    for index in 0..640 {
        writeln!(text, "      - \"src/{index:04}\"")?;
    }
    text.push_str("    command: \"true\"\n");
    test_fs::write(path, text).context("write cross-product manifest")
}

/// A successful DOT render records exactly one success render counter.
#[test]
fn handle_graph_records_a_success_render_counter() -> Result<()> {
    let temp = tempfile::tempdir().context("create telemetry tempdir")?;
    let manifest = write_manifest(temp.path())?;
    let cli = graph_cli(temp.path(), &manifest, GraphArgs::default())?;

    let (result, snapshot) = run_recorded(&cli);
    result.context("a minimal graph must render")?;
    ensure!(
        counter(
            &snapshot,
            "netsuke_runner_graph_renders_total",
            &[("outcome", "success"), ("format", "dot")],
        ) == Some(1),
        "a successful render must record one success counter: {snapshot:?}"
    );
    ensure!(
        counter(
            &snapshot,
            "netsuke_runner_graph_refusals_total",
            &[("reason", "artefact_byte_budget"), ("surface", "dot_html")],
        )
        .is_none(),
        "a successful render must record no refusal counter: {snapshot:?}"
    );
    Ok(())
}

/// A projection refusal records a refusal counter and no render counter.
#[test]
fn handle_graph_records_a_projection_refusal_without_a_render() -> Result<()> {
    let temp = tempfile::tempdir().context("create telemetry tempdir")?;
    let manifest = temp.path().join("Netsukefile");
    write_cross_product_manifest(&manifest)?;
    let cli = graph_cli(temp.path(), &manifest, GraphArgs::default())?;

    let (result, snapshot) = run_recorded(&cli);
    ensure!(
        result.is_err(),
        "the cross product must be refused by the projection ceiling"
    );
    ensure!(
        counter(
            &snapshot,
            "netsuke_runner_graph_refusals_total",
            &[
                ("reason", "projection_edge_budget"),
                ("surface", "projection"),
            ],
        ) == Some(1),
        "a projection refusal must record one refusal counter: {snapshot:?}"
    );
    ensure!(
        counter(
            &snapshot,
            "netsuke_runner_graph_renders_total",
            &[("outcome", "success"), ("format", "dot")],
        )
        .is_none(),
        "a refused projection must record no success render counter: {snapshot:?}"
    );
    Ok(())
}

/// Write a manifest whose rule description is amplified across many outputs.
///
/// The projection charges the description once per edge, so the modelled
/// projection stays small while the DOT artefact repeats the description for
/// every node and crosses the publication ceiling.
fn write_render_budget_manifest(path: &std::path::Path) -> Result<()> {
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

/// An oversized DOT artefact records one refusal counter and no render counter.
#[test]
fn handle_graph_records_an_artefact_refusal_without_a_render() -> Result<()> {
    let temp = tempfile::tempdir().context("create telemetry tempdir")?;
    let manifest = temp.path().join("Netsukefile");
    write_render_budget_manifest(&manifest)?;
    let cli = graph_cli(temp.path(), &manifest, GraphArgs::default())?;

    let (result, snapshot) = run_recorded(&cli);
    ensure!(
        result.is_err(),
        "the oversized artefact must be refused by the publication ceiling"
    );
    ensure!(
        counter(
            &snapshot,
            "netsuke_runner_graph_refusals_total",
            &[("reason", "artefact_byte_budget"), ("surface", "dot_html")],
        ) == Some(1),
        "an artefact refusal must record one refusal counter: {snapshot:?}"
    );
    ensure!(
        counter(
            &snapshot,
            "netsuke_runner_graph_renders_total",
            &[("outcome", "success"), ("format", "dot")],
        )
        .is_none(),
        "a refused artefact must record no success render counter: {snapshot:?}"
    );
    Ok(())
}
