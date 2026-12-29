//! Check graph budgets at the command and public library boundaries.
//!
//! Compact manifests exercise distinct policies. The command borrows
//! metadata and bounds the rendered artefact. The checked library view
//! measures each owned copy before constructing its nodes.

use std::fmt::Write as _;

use anyhow::{Context, Result, ensure};
use netsuke::{
    graph_view::{GraphView, GraphViewError},
    ir::BuildGraph,
    manifest,
};
use rstest::rstest;
use test_support::fs as test_fs;

/// Write a manifest whose one target crosses `outputs` names with `2 * deps`
/// dependency entries.
///
/// The lists are independent, so the projection expands their product while
/// the manifest itself stays linear in `outputs + deps`. Both list shapes are
/// ordinary manifest syntax, which is what makes the cross product a compact
/// input rather than a large graph.
fn write_cross_product_manifest(
    manifest_path: &std::path::Path,
    outputs: usize,
    deps: usize,
) -> Result<()> {
    let mut manifest = String::from("netsuke_version: \"1.0.0\"\ntargets:\n  - name:\n");
    for index in 0..outputs {
        writeln!(manifest, "      - \"out/{index:04}\"")?;
    }
    manifest.push_str("    sources:\n");
    for index in 0..deps {
        writeln!(manifest, "      - \"src/{index:04}\"")?;
    }
    manifest.push_str("    order_only_deps:\n");
    for index in 0..deps {
        writeln!(manifest, "      - \"ord/{index:04}\"")?;
    }
    manifest.push_str("    command: \"true\"\n");
    test_fs::write(manifest_path, manifest).with_context(|| {
        format!(
            "write cross-product manifest to {}",
            manifest_path.display()
        )
    })
}

/// Write a manifest whose rule description is amplified across many outputs.
///
/// The command projection charges the description once per edge, so the modelled
/// projection stays small while the renderer repeats the description for
/// every node.
fn write_render_budget_manifest(
    manifest_path: &std::path::Path,
    description_len: usize,
    outputs: usize,
) -> Result<()> {
    let description = "a".repeat(description_len);
    let mut manifest =
        String::from("netsuke_version: \"1.0.0\"\nrules:\n  - name: big\n    description: \"");
    manifest.push_str(&description);
    manifest.push_str("\"\n    command: \"true\"\ntargets:\n  - name:\n");
    for index in 0..outputs {
        writeln!(manifest, "      - \"out/{index:04}\"")?;
    }
    manifest.push_str("    rule: big\n");
    test_fs::write(manifest_path, manifest).with_context(|| {
        format!(
            "write render-budget manifest to {}",
            manifest_path.display()
        )
    })
}

/// A publication-budget refusal must fail before any success payload reaches
/// stdout.
///
/// The shared rule description fits the projection's modelled byte ceiling,
/// but repeating it across 1,000 output nodes pushes the DOT artefact past the
/// 16 MiB publication ceiling.
#[rstest]
#[case::stdout_text(&[])]
#[case::json_document(&["--json"])]
fn graph_refuses_publication_above_the_render_budget(#[case] leading: &[&str]) -> Result<()> {
    let temp = tempfile::tempdir().context("create temporary graph project")?;
    let manifest_path = temp.path().join("Netsukefile");
    write_render_budget_manifest(&manifest_path, 131_072, 1_000)?;
    let output = assert_cmd::cargo::cargo_bin_cmd!("netsuke")
        .current_dir(temp.path())
        .args(leading)
        .args(["--locale", "en-US"])
        .arg("--file")
        .arg(&manifest_path)
        .arg("graph")
        .env("PATH", "")
        .output()
        .context("run netsuke graph for an oversized artefact")?;

    ensure!(
        !output.status.success(),
        "an oversized rendered artefact must be refused; stdout: {}",
        String::from_utf8_lossy(&output.stdout)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    ensure!(
        stdout.trim().is_empty(),
        "a publication refusal must emit no success payload: {stdout:.120}"
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    ensure!(
        stderr.contains("rendered graph artefact") && stderr.contains("16777216"),
        "the refusal should name the render ceiling: {stderr}"
    );
    Ok(())
}

/// A compact manifest must not expand an unbounded dependency-output cross
/// product just because both lists are independently small enough for the
/// manifest loader's budgets.
///
/// 320 outputs crossed with 640 dependency entries is 204,800 projected edges,
/// which exceeds the fixed 100,000-edge projection ceiling. The manifest is
/// under two thousand lines and well inside every loader budget, so only a
/// graph-projection bound can refuse it.
#[rstest]
fn graph_refuses_projection_above_the_edge_budget() -> Result<()> {
    let temp = tempfile::tempdir().context("create temporary graph project")?;
    let manifest_path = temp.path().join("Netsukefile");
    write_cross_product_manifest(&manifest_path, 320, 320)?;
    let output = assert_cmd::cargo::cargo_bin_cmd!("netsuke")
        .current_dir(temp.path())
        .args(["--locale", "en-US"])
        .arg("--file")
        .arg(&manifest_path)
        .args(["graph", "--output", "graph.dot"])
        .env("PATH", "")
        .output()
        .context("run netsuke graph for an oversized projection")?;

    ensure!(
        !output.status.success(),
        "an oversized graph projection must be refused; stdout: {}",
        String::from_utf8_lossy(&output.stdout)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    ensure!(
        stdout.trim().is_empty(),
        "a refused projection must emit no success payload: {stdout:.120}"
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    ensure!(
        stderr.contains("Graph projection")
            && stderr.contains("204800")
            && stderr.contains("100000"),
        "the refusal should name the projection ceiling and required size: {stderr}"
    );
    ensure!(
        !temp.path().join("graph.dot").exists(),
        "a refused projection must not publish an artefact"
    );
    Ok(())
}

#[rstest]
#[case::small(12, 3, true)]
#[case::amplified(32 * 1024, 1024, false)]
fn owned_projection_accounts_for_each_output(
    #[case] description_len: usize,
    #[case] outputs: usize,
    #[case] admitted: bool,
) -> Result<()> {
    let temp = tempfile::tempdir()?;
    let path = temp.path().join("Netsukefile");
    write_render_budget_manifest(&path, description_len, outputs)?;
    let manifest = manifest::from_path(path)?;
    let graph = BuildGraph::from_manifest(&manifest)?;
    let checked = GraphView::try_from_build_graph(&graph);

    // The unchecked constructor must still retain all metadata even when
    // repeated descriptions alone fill the checked constructor's 32 MiB.
    let unchecked = GraphView::from_build_graph(&graph);
    let description = "a".repeat(description_len);
    ensure!(
        unchecked.nodes.len() == outputs,
        "expected one node per output"
    );
    ensure!(
        unchecked.nodes.iter().all(|node| {
            node.description.as_deref() == Some(description.as_str()) && node.action_id.is_some()
        }),
        "every output should retain its description and action identifier"
    );
    if admitted {
        ensure!(
            checked? == unchecked,
            "both constructors should agree on small graphs"
        );
    } else {
        ensure!(
            matches!(
                checked,
                Err(GraphViewError::ProjectionTooLarge { required, limit, .. })
                    if limit == 32 * 1024 * 1024 && required > limit
            ),
            "the checked constructor must refuse the amplified metadata at the byte ceiling"
        );
    }
    Ok(())
}
