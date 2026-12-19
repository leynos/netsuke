//! Publication boundaries: refusal and admitted writes through the real sinks.

use anyhow::{Context, Result, ensure};
use metrics_util::debugging::{DebugValue, DebuggingRecorder};
use rstest::rstest;
use test_support::fs as test_fs;

use super::super::{ArtefactRequest, publish_graph_artefact};
use super::{cli_for, empty_view};

#[rstest]
#[case::absent(false)]
#[case::preexisting(true)]
fn publish_graph_artefact_leaves_the_destination_unchanged(#[case] seed: bool) -> Result<()> {
    let temp = tempfile::tempdir().context("create publication tempdir")?;
    let path = temp.path().join("graph.dot");
    if seed {
        test_fs::write(&path, "original").context("seed the destination")?;
    }
    let cli = cli_for(temp.path())?;
    let result = publish_graph_artefact(
        &cli,
        Some(path.as_path()),
        ArtefactRequest {
            view: &empty_view(),
            html: false,
            locale: None,
            limit: 8,
        },
    );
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
fn publish_graph_artefact_writes_an_admitted_file() -> Result<()> {
    let temp = tempfile::tempdir().context("create publication tempdir")?;
    let path = temp.path().join("graph.dot");
    let cli = cli_for(temp.path())?;
    publish_graph_artefact(
        &cli,
        Some(path.as_path()),
        ArtefactRequest {
            view: &empty_view(),
            html: false,
            locale: None,
            limit: 4096,
        },
    )?;
    let dot = test_fs::read_to_string(&path).context("read the published file")?;
    ensure!(
        dot.starts_with("digraph netsuke {"),
        "the published file must carry the DOT document"
    );
    Ok(())
}

/// A refused publication records one `dot_html` byte-budget refusal counter.
#[test]
fn publish_graph_artefact_refusal_records_dot_html_surface() -> Result<()> {
    let temp = tempfile::tempdir().context("create publication tempdir")?;
    let path = temp.path().join("graph.dot");
    let cli = cli_for(temp.path())?;
    let recorder = DebuggingRecorder::new();
    let snapshotter = recorder.snapshotter();
    let result = metrics::with_local_recorder(&recorder, || {
        publish_graph_artefact(
            &cli,
            Some(path.as_path()),
            ArtefactRequest {
                view: &empty_view(),
                html: false,
                locale: None,
                limit: 8,
            },
        )
    });
    let snapshot = snapshotter.snapshot().into_vec();
    ensure!(
        result.is_err(),
        "an eight-byte ceiling must refuse publication"
    );
    let matches = snapshot.iter().any(|(metric, _, _, value)| {
        let mut labels: Vec<(&str, &str)> = metric
            .key()
            .labels()
            .map(|label| (label.key(), label.value()))
            .collect();
        labels.sort_unstable();
        let mut wanted = [("reason", "artefact_byte_budget"), ("surface", "dot_html")];
        wanted.sort_unstable();
        metric.key().name() == "netsuke_runner_graph_refusals_total"
            && labels == wanted
            && matches!(value, DebugValue::Counter(count) if *count == 1)
    });
    ensure!(
        matches,
        "the refused artefact must record one dot_html refusal counter: {snapshot:?}"
    );
    Ok(())
}
