//! Unit tests for the tree-walking helpers.
//!
//! Each case establishes the structural fact a snapshot depends on: entries
//! come back sorted, a symbolic link reports as a link rather than as its
//! target, and a dangling link is reported by kind rather than as absent.

use super::{EntryKind, read_dir};
#[cfg(unix)]
use super::{read_link, symlink_metadata, symlink_metadata_kind};
use anyhow::{Result, bail, ensure};
use rstest::{fixture, rstest};
use std::io;
#[cfg(unix)]
use std::path::Path;

/// Temporary workspace for the walk tests.
type TempDir = io::Result<tempfile::TempDir>;

/// Create a temporary directory for a walk case.
#[fixture]
fn temp_dir() -> TempDir {
    tempfile::tempdir()
}

#[rstest]
fn read_dir_returns_entries_sorted_by_name(temp_dir: TempDir) -> Result<()> {
    let directory = temp_dir?;
    crate::fs::write(directory.path().join("b.txt"), "b")?;
    crate::fs::write(directory.path().join("a.txt"), "a")?;
    crate::fs::create_dir(directory.path().join("m"))?;

    let names: Vec<String> = read_dir(directory.path())?
        .into_iter()
        .map(|entry| entry.name)
        .collect();

    ensure!(
        names == ["a.txt", "b.txt", "m"],
        "read_dir should return entries sorted by name, got {names:?}"
    );
    Ok(())
}

#[rstest]
fn read_dir_reports_each_entry_kind(temp_dir: TempDir) -> Result<()> {
    let directory = temp_dir?;
    crate::fs::write(directory.path().join("file"), "contents")?;
    crate::fs::create_dir(directory.path().join("subdir"))?;

    let entries = read_dir(directory.path())?;
    let kind_of = |name: &str| {
        entries
            .iter()
            .find(|entry| entry.name == name)
            .map(|entry| entry.kind)
    };

    ensure!(
        kind_of("file") == Some(EntryKind::File),
        "a regular file should report as a file, got {:?}",
        kind_of("file")
    );
    ensure!(
        kind_of("subdir") == Some(EntryKind::Directory),
        "a directory should report as a directory, got {:?}",
        kind_of("subdir")
    );
    Ok(())
}

#[rstest]
fn read_dir_reports_a_missing_directory_as_an_error(temp_dir: TempDir) -> Result<()> {
    let directory = temp_dir?;
    let missing = directory.path().join("absent");

    let Err(error) = read_dir(&missing) else {
        bail!("a missing directory should be an error");
    };
    ensure!(
        error.kind() == io::ErrorKind::NotFound,
        "a missing directory should surface as NotFound, got {error}"
    );
    Ok(())
}

#[cfg(unix)]
#[rstest]
fn symlink_metadata_kind_reports_a_link_not_its_target(temp_dir: TempDir) -> Result<()> {
    let directory = temp_dir?;
    let target = directory.path().join("target");
    crate::fs::write(&target, "contents")?;
    let link = directory.path().join("link");
    crate::fs::symlink(&target, &link)?;

    ensure!(
        symlink_metadata_kind(&link)? == EntryKind::Symlink,
        "a symbolic link should report as a link, not as the file it names"
    );
    ensure!(
        symlink_metadata_kind(&target)? == EntryKind::File,
        "the link's target should still report as a file"
    );
    Ok(())
}

#[cfg(unix)]
#[rstest]
fn symlink_metadata_kind_reports_a_dangling_link_by_kind(temp_dir: TempDir) -> Result<()> {
    let directory = temp_dir?;
    let link = directory.path().join("dangling");
    crate::fs::symlink(directory.path().join("absent"), &link)?;

    ensure!(
        symlink_metadata_kind(&link)? == EntryKind::Symlink,
        "a dangling link should report as a link rather than as absent"
    );
    Ok(())
}

#[cfg(unix)]
#[rstest]
fn read_link_returns_the_recorded_target(temp_dir: TempDir) -> Result<()> {
    let directory = temp_dir?;
    let link = directory.path().join("link");
    crate::fs::symlink("relative/target", &link)?;

    let target = read_link(&link)?;
    ensure!(
        target == Path::new("relative/target"),
        "read_link should return the target exactly as it was recorded, got {}",
        target.display()
    );
    Ok(())
}

#[cfg(unix)]
#[rstest]
fn read_dir_rejects_a_non_utf8_name(temp_dir: TempDir) -> Result<()> {
    use std::ffi::OsString;
    use std::os::unix::ffi::OsStringExt;

    let directory = temp_dir?;
    let name = OsString::from_vec(vec![b'a', 0xff]);
    crate::fs::write(directory.path().join(&name), "contents")?;

    let Err(error) = read_dir(directory.path()) else {
        bail!("a non-UTF-8 entry name should be rejected");
    };
    ensure!(
        error.kind() == io::ErrorKind::InvalidData,
        "a non-UTF-8 entry name should surface as InvalidData, got {error}"
    );
    ensure!(
        error.to_string().contains("not valid UTF-8"),
        "the error should explain the UTF-8 requirement, got {error}"
    );
    Ok(())
}

#[cfg(unix)]
#[rstest]
fn read_link_rejects_a_regular_file(temp_dir: TempDir) -> Result<()> {
    let directory = temp_dir?;
    let file = directory.path().join("file");
    crate::fs::write(&file, "contents")?;

    let Err(error) = read_link(&file) else {
        bail!("a regular file is not a link");
    };
    ensure!(
        error.kind() == io::ErrorKind::InvalidInput,
        "reading a non-link should surface as InvalidInput, got {error}"
    );
    Ok(())
}

#[cfg(unix)]
#[rstest]
fn symlink_metadata_does_not_follow_a_link(temp_dir: TempDir) -> Result<()> {
    let directory = temp_dir?;
    let target = directory.path().join("target");
    crate::fs::write(&target, "contents")?;
    let link = directory.path().join("link");
    crate::fs::symlink(&target, &link)?;

    ensure!(
        symlink_metadata(&link)?.file_type().is_symlink(),
        "symlink_metadata should report the link entry itself"
    );
    Ok(())
}
