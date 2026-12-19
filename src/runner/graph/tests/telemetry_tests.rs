//! Command-level tests that `handle_graph` records its graph telemetry.
//!
//! These drive the real `graph` runner through the shared `run` entry point
//! under a local metrics recorder, so they prove the counters are emitted on
//! the success and refusal paths of the command itself, not merely by the
//! emission helpers.

use std::fmt::Write as _;
use std::path::Path;

use anyhow::{Context, Result, ensure};
use rstest::rstest;
use test_support::fs as test_fs;

use super::{counter, graph_cli, run_recorded, write_manifest, write_render_budget_manifest};
use crate::cli::GraphArgs;

/// Write a 320-output × 640-dependency cross-product manifest.
fn write_cross_product_manifest(path: &Path) -> Result<()> {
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

/// A successful DOT or HTML render records exactly one success render counter.
#[rstest]
#[case::dot(false, "dot")]
#[case::html(true, "html")]
fn handle_graph_records_a_success_render_counter(
    #[case] html: bool,
    #[case] format: &str,
) -> Result<()> {
    let temp = tempfile::tempdir().context("create telemetry tempdir")?;
    let manifest = write_manifest(temp.path())?;
    let args = GraphArgs {
        html,
        ..GraphArgs::default()
    };
    let cli = graph_cli(temp.path(), &manifest, args)?;

    let (result, snapshot) = run_recorded(&cli);
    result.context("a minimal graph must render")?;
    let render_series = snapshot
        .iter()
        .filter(|(metric, _, _, _)| metric.key().name() == "netsuke_runner_graph_renders_total")
        .count();
    ensure!(
        render_series == 1,
        "a successful {format} render must record exactly one render series: {snapshot:?}"
    );
    ensure!(
        counter(
            &snapshot,
            "netsuke_runner_graph_renders_total",
            &[("outcome", "success"), ("format", format)],
        ) == Some(1),
        "a successful {format} render must record one success counter: {snapshot:?}"
    );
    ensure!(
        snapshot
            .iter()
            .all(|(metric, _, _, _)| metric.key().name() != "netsuke_runner_graph_refusals_total"),
        "a successful render must record no refusal series regardless of labels: {snapshot:?}"
    );
    Ok(())
}

/// Which over-budget manifest a refusal case drives.
#[derive(Clone, Copy)]
enum RefusalCase {
    /// A 320 × 640 cross product, refused by the projection edge ceiling.
    Projection,
    /// An amplified description, refused by the publication byte ceiling.
    Artefact,
}

/// Write the manifest for `case` and return the refusal labels it must record.
fn write_refusal_manifest(
    case: RefusalCase,
    path: &Path,
) -> Result<&'static [(&'static str, &'static str)]> {
    match case {
        RefusalCase::Projection => {
            write_cross_product_manifest(path)?;
            Ok(&[
                ("reason", "projection_edge_budget"),
                ("surface", "projection"),
            ])
        }
        RefusalCase::Artefact => {
            write_render_budget_manifest(path)?;
            Ok(&[("reason", "artefact_byte_budget"), ("surface", "dot_html")])
        }
    }
}

/// A refused run records one refusal counter and no success render counter.
#[rstest]
#[case::projection(RefusalCase::Projection)]
#[case::artefact(RefusalCase::Artefact)]
fn handle_graph_records_a_refusal_without_a_render(#[case] case: RefusalCase) -> Result<()> {
    let temp = tempfile::tempdir().context("create telemetry tempdir")?;
    let manifest = temp.path().join("Netsukefile");
    let labels = write_refusal_manifest(case, &manifest)?;
    let cli = graph_cli(temp.path(), &manifest, GraphArgs::default())?;

    let (result, snapshot) = run_recorded(&cli);
    ensure!(result.is_err(), "the over-budget graph must be refused");
    ensure!(
        counter(&snapshot, "netsuke_runner_graph_refusals_total", labels) == Some(1),
        "the refusal must record one refusal counter: {snapshot:?}"
    );
    ensure!(
        counter(
            &snapshot,
            "netsuke_runner_graph_renders_total",
            &[("outcome", "success"), ("format", "dot")],
        )
        .is_none(),
        "a refused run must record no success render counter: {snapshot:?}"
    );
    Ok(())
}
