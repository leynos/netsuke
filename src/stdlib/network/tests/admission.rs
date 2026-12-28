//! Exercise cache admission on a capability-relative entry.

use anyhow::{Result, ensure};
use rstest::rstest;

use super::super::cache::read_cached;
use super::super::tests_support::{CacheWorkspace, cache_workspace};

#[rstest]
fn only_missing_entries_are_misses(cache_workspace: Result<CacheWorkspace>) -> Result<()> {
    let (_temp, root, _path) = cache_workspace?;
    ensure!(
        read_cached(&root, "absent", 1)?.is_none(),
        "missing entry must be a miss"
    );
    root.create_dir("directory")?;
    ensure!(
        read_cached(&root, "directory", 1).is_err(),
        "directory must fail admission"
    );
    root.write("regular", b"x")?;
    ensure!(
        read_cached(&root, "regular", 1)?.as_deref() == Some(b"x".as_slice()),
        "exact-limit hit changed"
    );
    Ok(())
}

#[cfg(target_os = "linux")]
#[rstest]
fn reject_fifo_before_reading(cache_workspace: Result<CacheWorkspace>) -> Result<()> {
    use crate::localization::{self, keys};
    use cap_std::fs_utf8::OpenOptions;
    use rustix::fs::{Dev, FileType, Mode, mknodat};
    use std::io::Write as _;

    let (_temp, root, _path) = cache_workspace?;
    mknodat(
        root.as_ref(),
        "pipe",
        FileType::Fifo,
        Mode::RUSR | Mode::WUSR,
        Dev::default(),
    )?;
    // A peer and two bytes let a regressed reader finish its limit-plus-one probe.
    let mut peer = root.open_with("pipe", OpenOptions::new().read(true).write(true))?;
    peer.write_all(b"xy")?;
    let error = read_cached(&root, "pipe", 1).expect_err("a pipe must fail before the probe");
    let reason = localization::message(keys::STDLIB_PATH_NOT_REGULAR_FILE)
        .with_arg("path", "pipe")
        .to_string();
    ensure!(
        error.to_string().contains(&reason),
        "wrong admission error: {error}"
    );
    Ok(())
}
