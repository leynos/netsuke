//! Publication boundaries: refused and admitted writes through the command.

use anyhow::{Context, Result, ensure};
use rstest::rstest;
use test_support::fs as test_fs;

use super::{counter, graph_cli, run_recorded, write_manifest, write_render_budget_manifest};
use crate::cli::GraphArgs;

#[rstest]
#[case::absent(false)]
#[case::preexisting(true)]
fn refused_publication_leaves_the_destination_unchanged(#[case] seed: bool) -> Result<()> {
    let temp = tempfile::tempdir().context("create publication tempdir")?;
    let manifest = temp.path().join("Netsukefile");
    write_render_budget_manifest(&manifest)?;
    let path = temp.path().join("graph.dot");
    if seed {
        test_fs::write(&path, "original").context("seed the destination")?;
    }
    let args = GraphArgs {
        output: Some(path.clone()),
        ..GraphArgs::default()
    };
    let cli = graph_cli(temp.path(), &manifest, args)?;
    let (result, snapshot) = run_recorded(&cli);
    ensure!(
        result.is_err(),
        "the amplified artefact must be refused before publication"
    );
    ensure!(
        counter(
            &snapshot,
            "netsuke_runner_graph_refusals_total",
            &[("reason", "artefact_byte_budget"), ("surface", "dot_html")],
        ) == Some(1),
        "the refused publication must record one dot_html refusal counter: {snapshot:?}"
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
fn admitted_publication_writes_the_dot_artefact() -> Result<()> {
    let temp = tempfile::tempdir().context("create publication tempdir")?;
    let manifest = write_manifest(temp.path())?;
    let path = temp.path().join("graph.dot");
    let args = GraphArgs {
        output: Some(path.clone()),
        ..GraphArgs::default()
    };
    let cli = graph_cli(temp.path(), &manifest, args)?;
    let (result, snapshot) = run_recorded(&cli);
    result.context("a minimal graph must publish")?;
    let dot = test_fs::read_to_string(&path).context("read the published file")?;
    ensure!(
        dot.starts_with("digraph netsuke {"),
        "the published file must carry the DOT document"
    );
    ensure!(
        dot.contains("out/app"),
        "the published file must carry the manifest target: {dot:.120}"
    );
    ensure!(
        counter(
            &snapshot,
            "netsuke_runner_graph_renders_total",
            &[("outcome", "success"), ("format", "dot")],
        ) == Some(1),
        "an admitted publication must record one success counter: {snapshot:?}"
    );
    Ok(())
}
