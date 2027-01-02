//! Cases for tree capture and comparison.
//!
//! Each case makes one observable change and checks the delta names it: an
//! added file, a removed file, a modified file, and a symbolic link. A snapshot
//! that missed any of them would let a stray write through unnoticed.

use super::{TreeDelta, TreeEntry, TreeSnapshot};
use crate::fs as test_fs;
use anyhow::{Context, Result, bail, ensure};
use camino::{Utf8Path, Utf8PathBuf};
use proptest::prelude::*;
use proptest::test_runner::TestCaseError;
use rstest::{fixture, rstest};
use std::collections::{BTreeMap, BTreeSet};

/// A temporary root with its `Utf8Path` spelling.
struct Root {
    _temp: tempfile::TempDir,
    path: Utf8PathBuf,
}

/// Create a temporary root for a tree-snapshot case.
#[fixture]
fn root() -> Result<Root> {
    let temp = tempfile::tempdir().context("create snapshot root")?;
    let path = Utf8PathBuf::try_from(temp.path().to_path_buf())
        .context("snapshot root path should be UTF-8")?;
    Ok(Root { _temp: temp, path })
}

/// Which change a snapshot case applies to the staged tree.
#[derive(Debug, Clone, Copy)]
enum Change {
    /// A file not present before the change.
    Added,
    /// A file removed by the change.
    Removed,
    /// A file whose content changed.
    Modified,
}

#[rstest]
#[case::added(Change::Added)]
#[case::removed(Change::Removed)]
#[case::modified(Change::Modified)]
fn a_single_change_is_reported(root: Result<Root>, #[case] change: Change) -> Result<()> {
    let snapshot_root = root?;
    let path = snapshot_root.path.join("file.txt");
    if !matches!(change, Change::Added) {
        test_fs::write(&path, "before")?;
    }
    let before = TreeSnapshot::capture(&snapshot_root.path)?;
    match change {
        Change::Added => test_fs::write(&path, "content")?,
        Change::Removed => test_fs::remove_file(&path)?,
        Change::Modified => test_fs::write(&path, "after")?,
    }
    let after = TreeSnapshot::capture(&snapshot_root.path)?;
    let delta = before.delta(&after);
    let reported = match change {
        Change::Added => delta.added_paths(),
        Change::Removed => delta.removed_paths(),
        Change::Modified => delta.modified_paths(),
    };
    ensure!(
        reported == vec![Utf8PathBuf::from("file.txt")],
        "the {change:?} change should be reported for the changed path, got {reported:?}"
    );
    let unexpected = match change {
        Change::Added => (delta.removed_paths(), delta.modified_paths()),
        Change::Removed => (delta.added_paths(), delta.modified_paths()),
        Change::Modified => (delta.added_paths(), delta.removed_paths()),
    };
    ensure!(
        unexpected.0.is_empty() && unexpected.1.is_empty(),
        "a single {change:?} change should report no other kind of change, got {unexpected:?}"
    );
    Ok(())
}

#[rstest]
fn an_unchanged_tree_reports_an_empty_delta(root: Result<Root>) -> Result<()> {
    let snapshot_root = root?;
    test_fs::write(snapshot_root.path.join("stable.txt"), "content")?;
    test_fs::create_dir(snapshot_root.path.join("subdir"))?;
    test_fs::write(snapshot_root.path.join("subdir/nested.txt"), "nested")?;

    let before = TreeSnapshot::capture(&snapshot_root.path)?;
    let after = TreeSnapshot::capture(&snapshot_root.path)?;

    ensure!(
        before.delta(&after).is_empty(),
        "two captures of an unchanged tree should report no change"
    );
    Ok(())
}

#[cfg(unix)]
#[rstest]
fn a_symlink_is_recorded_not_followed(root: Result<Root>) -> Result<()> {
    let snapshot_root = root?;
    test_fs::write(snapshot_root.path.join("target.txt"), "target")?;
    test_fs::symlink("target.txt", snapshot_root.path.join("link"))?;

    let snapshot = TreeSnapshot::capture(&snapshot_root.path)?;

    ensure!(
        snapshot.get(Utf8Path::new("link")) == Some(&TreeEntry::Symlink("target.txt".to_owned())),
        "a symlink should be recorded as a link to its target, not as the target's file, got {:?}",
        snapshot.get(Utf8Path::new("link"))
    );
    Ok(())
}

#[cfg(unix)]
#[rstest]
fn replacing_a_file_with_a_link_is_a_modification(root: Result<Root>) -> Result<()> {
    let snapshot_root = root?;
    test_fs::write(snapshot_root.path.join("entry"), "contents")?;
    let before = TreeSnapshot::capture(&snapshot_root.path)?;
    test_fs::remove_file(snapshot_root.path.join("entry"))?;
    test_fs::symlink("elsewhere", snapshot_root.path.join("entry"))?;
    let after = TreeSnapshot::capture(&snapshot_root.path)?;

    let delta = before.delta(&after);
    ensure!(
        delta.modified_paths() == vec![Utf8PathBuf::from("entry")],
        "replacing a file with a link should be a modification, not a non-event, got {:?}",
        delta.modified_paths()
    );
    Ok(())
}

/// A fixture whose name or target is not valid UTF-8.
#[cfg(unix)]
#[derive(Debug, Clone, Copy)]
enum NonUtf8Fixture {
    /// A symbolic link whose target bytes are not UTF-8.
    SymlinkTarget,
    /// A directory entry whose name bytes are not UTF-8.
    EntryName,
}

#[cfg(unix)]
#[rstest]
#[case::symlink_target(NonUtf8Fixture::SymlinkTarget)]
#[case::entry_name(NonUtf8Fixture::EntryName)]
fn non_utf8_fixtures_are_rejected(
    root: Result<Root>,
    #[case] fixture: NonUtf8Fixture,
) -> Result<()> {
    use std::ffi::OsString;
    use std::os::unix::ffi::OsStringExt;

    let snapshot_root = root?;
    match fixture {
        NonUtf8Fixture::SymlinkTarget => {
            let target = OsString::from_vec(vec![b'a', 0xff]);
            test_fs::symlink(target, snapshot_root.path.join("link"))?;
        }
        NonUtf8Fixture::EntryName => {
            let name = OsString::from_vec(vec![b'a', 0xfe]);
            test_fs::write(snapshot_root.path.as_std_path().join(name), "contents")?;
        }
    }

    let Err(error) = TreeSnapshot::capture(&snapshot_root.path) else {
        bail!("a non-UTF-8 {fixture:?} fixture should be rejected");
    };
    ensure!(
        format!("{error:#}").contains("not valid UTF-8"),
        "the error should explain the UTF-8 requirement, got {error:#}"
    );
    Ok(())
}

#[rstest]
fn a_missing_root_is_an_error(root: Result<Root>) -> Result<()> {
    let snapshot_root = root?;
    let missing = snapshot_root.path.join("absent");

    let Err(error) = TreeSnapshot::capture(&missing) else {
        bail!("a missing root should fail");
    };
    ensure!(
        error.to_string().contains("list tree directory"),
        "the error should name the failed listing, got {error}"
    );
    Ok(())
}

/// Generate one tree entry value.
fn entry_strategy() -> impl Strategy<Value = TreeEntry> {
    prop_oneof![
        "[0-9a-f]{1,8}".prop_map(TreeEntry::File),
        Just(TreeEntry::Directory),
        "[A-Za-z0-9_./-]{0,8}".prop_map(TreeEntry::Symlink),
        Just(TreeEntry::Other),
    ]
}

/// Generate a snapshot's path-to-entry map.
fn generated_entries() -> impl Strategy<Value = BTreeMap<Utf8PathBuf, TreeEntry>> {
    prop::collection::btree_map("[a-z][a-z0-9_]{0,7}", entry_strategy(), 0..=8).prop_map(
        |entries| {
            entries
                .into_iter()
                .map(|(path, entry)| (Utf8PathBuf::from(path), entry))
                .collect()
        },
    )
}

/// Build a snapshot directly from its generated entries.
fn generated_snapshot(entries: BTreeMap<Utf8PathBuf, TreeEntry>) -> TreeSnapshot {
    TreeSnapshot {
        root: Utf8PathBuf::from("/root"),
        entries,
    }
}

/// The path sets a diff between two generated entries should report.
struct ExpectedDelta {
    /// Paths present only in the later snapshot.
    added: BTreeSet<Utf8PathBuf>,
    /// Shared paths whose entry changed.
    modified: BTreeSet<Utf8PathBuf>,
    /// Paths present only in the earlier snapshot.
    removed: BTreeSet<Utf8PathBuf>,
    /// Every path whose entry differs between the snapshots.
    changed: BTreeSet<Utf8PathBuf>,
}

/// Compute the expected delta sets from `before` and `after`.
fn expected_delta(
    before: &BTreeMap<Utf8PathBuf, TreeEntry>,
    after: &BTreeMap<Utf8PathBuf, TreeEntry>,
) -> ExpectedDelta {
    let added: BTreeSet<_> = after
        .keys()
        .filter(|path| !before.contains_key(*path))
        .cloned()
        .collect();
    let modified: BTreeSet<_> = after
        .iter()
        .filter_map(|(path, entry)| {
            let previous = before.get(path)?;
            (previous != entry).then(|| path.clone())
        })
        .collect();
    let removed: BTreeSet<_> = before
        .keys()
        .filter(|path| !after.contains_key(*path))
        .cloned()
        .collect();
    let changed = added
        .union(&modified)
        .chain(removed.iter())
        .cloned()
        .collect();
    ExpectedDelta {
        added,
        modified,
        removed,
        changed,
    }
}

/// Assert every reported delta entry carries the matching snapshot payload.
fn assert_delta_payloads(
    delta: &TreeDelta,
    before: &BTreeMap<Utf8PathBuf, TreeEntry>,
    after: &BTreeMap<Utf8PathBuf, TreeEntry>,
) -> Result<(), TestCaseError> {
    for (path, expected_entry) in &delta.added {
        prop_assert_eq!(
            after.get(path),
            Some(expected_entry),
            "an added path should carry its later entry"
        );
    }
    for (path, (previous, current)) in &delta.modified {
        prop_assert_eq!(
            before.get(path),
            Some(previous),
            "a modified path should carry its earlier entry"
        );
        prop_assert_eq!(
            after.get(path),
            Some(current),
            "a modified path should carry its later entry"
        );
    }
    Ok(())
}

proptest! {
    /// Check that comparing a generated tree with itself reports no change.
    #[test]
    fn identical_generated_trees_have_no_delta(entries in generated_entries()) {
        let snapshot = generated_snapshot(entries);
        let delta = snapshot.delta(&snapshot);
        prop_assert!(
            delta.is_empty(),
            "an identical generated tree should report no delta, got {delta:?}"
        );
        prop_assert_eq!(
            delta.root.as_str(),
            "/root",
            "the delta should keep the snapshot root"
        );
    }

    /// Check that the delta sets partition every differing path.
    #[test]
    fn delta_sets_partition_changed_paths(
        before in generated_entries(),
        after in generated_entries(),
    ) {
        let before_snapshot = generated_snapshot(before.clone());
        let after_snapshot = generated_snapshot(after.clone());
        let delta = before_snapshot.delta(&after_snapshot);
        let expected = expected_delta(&before, &after);
        let added: BTreeSet<_> = delta.added.keys().cloned().collect();
        let modified: BTreeSet<_> = delta.modified.keys().cloned().collect();
        let removed: BTreeSet<_> = delta.removed.iter().cloned().collect();
        let reported: BTreeSet<_> = added
            .union(&modified)
            .chain(removed.iter())
            .cloned()
            .collect();
        prop_assert!(
            added.is_disjoint(&modified),
            "added and modified sets must be disjoint"
        );
        prop_assert!(
            added.is_disjoint(&removed),
            "added and removed sets must be disjoint"
        );
        prop_assert!(
            modified.is_disjoint(&removed),
            "modified and removed sets must be disjoint"
        );
        prop_assert_eq!(
            reported,
            expected.changed,
            "the three delta sets should cover every differing path"
        );
        prop_assert_eq!(
            added,
            expected.added,
            "added paths should be the paths present only in the later snapshot"
        );
        prop_assert_eq!(
            modified,
            expected.modified,
            "modified paths should be the shared paths whose entry changed"
        );
        prop_assert_eq!(
            removed,
            expected.removed,
            "removed paths should be the paths present only in the earlier snapshot"
        );
        assert_delta_payloads(&delta, &before, &after)?;
    }
}
