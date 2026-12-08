//! A real cache entry that grows between metadata inspection and reading.
//!
//! The cache writer truncates and rewrites the same inode, so an entry can be
//! exactly at the limit when its metadata is inspected and one byte over when
//! its contents are read. The split steps let the unit case perform that
//! interleaving directly; the fetch-level case installs a one-shot hook in the
//! same seam and asserts that the refusal leaves the template pure and the
//! entry unchanged.

use std::{
    io::Write as _,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

use anyhow::{Context, Result, anyhow, ensure};
use camino::{Utf8Path, Utf8PathBuf};
use cap_std::{
    ambient_authority,
    fs_utf8::{Dir, OpenOptions},
};
use minijinja::{
    ErrorKind,
    value::{Kwargs, Value},
};
use url::Url;

use super::super::cache::{
    cache_key, clear_after_metadata_hook, inspect_cached_metadata, read_cached_contents,
    set_after_metadata_hook,
};
use super::super::{NetworkPolicy, fetch};
use super::support::{cache_workspace, make_context_with};
use crate::localization::{self, keys};
use crate::stdlib::DEFAULT_FETCH_CACHE_DIR;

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
    let contents = dir
        .read(Utf8Path::new(ENTRY))
        .context("read the entry contents after refusal")?;
    let mut expected_contents = exact;
    expected_contents.push(b'!');
    ensure!(
        contents == expected_contents,
        "a refused read must leave the grown entry contents unchanged"
    );
    Ok(())
}

#[test]
fn fetch_refuses_growth_and_leaves_the_template_pure() -> Result<()> {
    let (_temp, root, _workspace) = cache_workspace()?;
    let policy = NetworkPolicy::default()
        .allow_scheme("http")
        .context("allow http for the cache growth fetch test")?;
    let url = "http://127.0.0.1:9/";
    let context = make_context_with(Arc::clone(&root), policy, LIMIT);
    let cache_dir = context.open_cache_dir()?;
    let parsed = Url::parse(url).context("parse the cache growth URL")?;
    let key = cache_key(parsed.as_str());
    let exact = vec![b'z'; usize::try_from(LIMIT)?];
    cache_dir
        .write(Utf8Path::new(&key), &exact)
        .context("seed the exact-limit cache entry")?;

    let hook_root = Arc::clone(&root);
    let hook_relative = Utf8PathBuf::from(DEFAULT_FETCH_CACHE_DIR);
    let hook_key = key.clone();
    set_after_metadata_hook(move || {
        let mut options = OpenOptions::new();
        options.append(true);
        let path = hook_relative.join(&hook_key);
        let mut file = hook_root
            .open_with(&path, &options)
            .expect("the growth hook must open the cache entry");
        file.write_all(b"!")
            .expect("the growth hook must append to the cache entry");
    });

    let kwargs = [(String::from("cache"), Value::from(true))]
        .into_iter()
        .collect::<Kwargs>();
    let impure = Arc::new(AtomicBool::new(false));
    let result = fetch(url, &kwargs, &impure, &context);
    clear_after_metadata_hook();
    let err = result.expect_err("a growing cache entry must be refused");

    let expected = localization::message(keys::STDLIB_FETCH_CACHE_LIMIT_EXCEEDED)
        .with_arg("name", key.as_str())
        .with_arg("limit", LIMIT)
        .to_string();
    ensure!(
        err.to_string().contains(&expected),
        "the refusal must quote the cache limit: {err}"
    );
    ensure!(
        !impure.load(Ordering::Relaxed),
        "a cache-read refusal must not mark the template impure"
    );

    let contents = cache_dir
        .read(Utf8Path::new(&key))
        .context("read the cache entry contents after refusal")?;
    let mut expected_contents = exact;
    expected_contents.push(b'!');
    ensure!(
        contents == expected_contents,
        "the refused fetch must leave the cache entry contents unchanged"
    );
    Ok(())
}
