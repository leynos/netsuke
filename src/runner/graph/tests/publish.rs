//! Publication boundaries: refusal and admitted writes through the real sinks.

use anyhow::{Context, Result, ensure};
use rstest::rstest;
use test_support::fs as test_fs;

use super::super::{ArtefactRequest, publish_graph_artefact, render_and_publish};
use super::{cli_for, empty_view};

#[rstest]
#[case::absent(false)]
#[case::preexisting(true)]
fn render_and_publish_leaves_the_destination_unchanged(#[case] seed: bool) -> Result<()> {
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

#[test]
fn render_and_publish_does_not_touch_the_destination_on_refusal() {
    let published = std::cell::Cell::new(false);
    let result = render_and_publish(
        ArtefactRequest {
            view: &empty_view(),
            html: false,
            locale: None,
            limit: 8,
        },
        |_| {
            published.set(true);
            Ok(())
        },
    );
    assert!(
        result.is_err(),
        "an eight-byte ceiling must refuse publication"
    );
    assert!(
        !published.get(),
        "a refused artefact must not reach the destination"
    );
}

#[test]
fn render_and_publish_publishes_an_admitted_artefact() -> Result<()> {
    let published = std::cell::RefCell::new(String::new());
    render_and_publish(
        ArtefactRequest {
            view: &empty_view(),
            html: false,
            locale: None,
            limit: 4096,
        },
        |content| {
            *published.borrow_mut() = content.to_owned();
            Ok(())
        },
    )?;
    ensure!(
        published.borrow().starts_with("digraph netsuke {"),
        "the admitted artefact must reach the destination"
    );
    Ok(())
}
