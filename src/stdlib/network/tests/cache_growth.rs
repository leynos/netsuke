//! A real cache entry that grows between metadata inspection and reading.
//!
//! The cache writer truncates and rewrites the same inode, so an entry can be
//! exactly at the limit when its metadata is inspected and one byte over when
//! its contents are read. The split steps let the case perform exactly that
//! interleaving against a temporary directory; the fetch-level counterpart
//! `fetch_rejects_cached_entries_exceeding_limit` establishes that this same
//! limit refusal leaves the template's impurity flag unset.

use std::io::Write as _;

use anyhow::{Context, Result, anyhow, ensure};
use camino::{Utf8Path, Utf8PathBuf};
use cap_std::{
    ambient_authority,
    fs_utf8::{Dir, OpenOptions},
};
use minijinja::ErrorKind;

use super::super::cache::{inspect_cached_metadata, read_cached_contents};
use crate::localization::{self, keys};

/// Name of the cache entry the growth case stages.
const ENTRY: &str = "entry";

/// The limit the staged entry exactly fills before it is grown.
const LIMIT: u64 = 24;

#[test]
fn growth_after_metadata_inspection_is_refused_without_modifying_the_entry() -> Result<()> {
    let temp = tempfile::tempdir().context("create cache growth tempdir")?;
    let root = Utf8PathBuf::from_path_buf(temp.path().to_path_buf())
        .map_err(|path| anyhow!("temporary path is not valid UTF-8: {path:?}"))?;
    let dir = Dir::open_ambient_dir(&root, ambient_authority()).context("open cache root")?;
    let exact = vec![b'z'; usize::try_from(LIMIT)?];
    dir.write(Utf8Path::new(ENTRY), &exact)
        .context("seed the exact-limit entry")?;

    let mut read_options = OpenOptions::new();
    read_options.read(true);
    let file = dir
        .open_with(Utf8Path::new(ENTRY), &read_options)
        .context("open the entry for reading")?;
    inspect_cached_metadata(ENTRY, &file, LIMIT).context("inspect exact-limit metadata")?;

    let mut append_options = OpenOptions::new();
    append_options.append(true);
    let mut appender = dir
        .open_with(Utf8Path::new(ENTRY), &append_options)
        .context("open the entry through a second handle")?;
    appender
        .write_all(b"!")
        .context("grow the entry through the second handle")?;
    appender.sync_all().context("sync the grown entry")?;
    drop(appender);

    let err = read_cached_contents(ENTRY, file, LIMIT)
        .expect_err("growth after metadata inspection must be refused");
    ensure!(
        err.kind() == ErrorKind::InvalidOperation,
        "a grown entry must report InvalidOperation but was {:?}",
        err.kind()
    );
    let expected = localization::message(keys::STDLIB_FETCH_CACHE_LIMIT_EXCEEDED)
        .with_arg("name", ENTRY)
        .with_arg("limit", LIMIT)
        .to_string();
    ensure!(
        err.to_string().contains(&expected),
        "the refusal must quote the cache limit: {err}"
    );

    let metadata = dir
        .metadata(Utf8Path::new(ENTRY))
        .context("read the entry metadata after refusal")?;
    let grown_len = LIMIT
        .checked_add(1)
        .context("the grown entry length must fit in u64")?;
    ensure!(
        metadata.len() == grown_len,
        "a refused read must leave the grown entry unchanged: expected {grown_len} bytes, got {}",
        metadata.len()
    );
    Ok(())
}
