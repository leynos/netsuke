//! Exercise workspace event fields independently of the filesystem path.

use super::{
    AnyResult, LevelFilter, ensure, open_manifest_workspace, rstest, tempdir, test_fs,
    with_test_subscriber,
};

#[rstest]
#[case(true, 1)]
#[case(false, 2)]
fn workspace_events_escape_both_paths(#[case] exists: bool, #[case] count: usize) -> AnyResult<()> {
    let temp = tempdir()?;
    let root = temp.path().join("project\nname");
    if exists {
        test_fs::create_dir(&root)?;
    }
    let file = "manifest\rname";
    let (result, events) = with_test_subscriber(LevelFilter::DEBUG, |captured| {
        let result = open_manifest_workspace(&root.join(file), None);
        (result, captured.snapshot())
    });
    if exists {
        let workspace = result?;
        ensure!(
            workspace.manifest_file == file,
            "the file name must stay literal"
        );
        ensure!(
            workspace.root.as_std_path() == root,
            "the workspace must stay literal"
        );
    } else {
        ensure!(result.is_err(), "a missing workspace should fail to open");
    }
    let mut seen = 0;
    for event in events
        .iter()
        .filter(|line| line.contains("manifest workspace directory"))
    {
        ensure!(
            event.contains(r"project\nname"),
            "missing escaped workspace in {event:?}"
        );
        ensure!(
            event.contains(r"manifest\rname"),
            "missing escaped manifest in {event:?}"
        );
        seen += 1;
    }
    ensure!(
        seen == count,
        "expected {count} workspace events in {events:?}"
    );
    Ok(())
}
