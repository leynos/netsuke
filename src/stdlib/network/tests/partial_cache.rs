//! Cleanup of a cache entry that already holds an accepted response prefix.
//!
//! The limit equals the response chunk size and the body is one byte longer.
//! No single read can then exceed the limit, so the first chunk is always
//! accepted and written to the cache, and a later one is refused however the
//! loopback socket splits the body.

use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

use anyhow::{Context, Result, anyhow, ensure};
use minijinja::{
    ErrorKind,
    value::{Kwargs, Value},
};
use test_support::http;
use url::Url;

use super::super::{NetworkPolicy, RESPONSE_CHUNK_BYTES, fetch};
use super::support::{CacheWorkspace, cache_workspace, limit_with_offset, make_context_with};
use crate::localization::{self, keys};

#[rstest::rstest]
fn limit_refusal_after_an_accepted_prefix_leaves_no_cache_file(
    cache_workspace: Result<CacheWorkspace>,
) -> Result<()> {
    let (_temp, root, _path) = cache_workspace?;
    let limit = u64::try_from(RESPONSE_CHUNK_BYTES)?;
    let (url, _server) = http::spawn_http_server("y".repeat(limit_with_offset(limit, 1)?))
        .context("spawn HTTP server for the partial cache test")?;
    let policy = NetworkPolicy::default()
        .allow_scheme("http")
        .context("allow http scheme for the partial cache test")?;
    let context = make_context_with(root, policy, limit);
    let kwargs = [(String::from("cache"), Value::from(true))]
        .into_iter()
        .collect::<Kwargs>();
    let impure = Arc::new(AtomicBool::new(false));

    let Err(err) = fetch(&url, &kwargs, &impure, &context) else {
        return Err(anyhow!("expected the over-limit response to be refused"));
    };

    ensure!(
        err.kind() == ErrorKind::InvalidOperation,
        "an over-limit response must report InvalidOperation but was {:?}",
        err.kind()
    );
    let parsed = Url::parse(&url).context("parse the fixture URL")?;
    let expected = localization::message(keys::STDLIB_FETCH_RESPONSE_LIMIT_EXCEEDED)
        .with_arg("url", parsed.as_str())
        .with_arg("limit", limit)
        .to_string();
    ensure!(
        err.to_string().contains(&expected),
        "the refusal must quote the limit: {err}"
    );
    ensure!(
        impure.load(Ordering::Relaxed),
        "the refused response must have come from the network"
    );
    // Listing the whole directory also catches a temporary file.
    let mut left_behind = Vec::new();
    for entry in context.open_cache_dir()?.entries()? {
        let file = entry?;
        left_behind.push((file.file_name()?, file.metadata()?.len()));
    }
    ensure!(
        left_behind.is_empty(),
        "no cache or temporary file may remain, found (name, bytes): {left_behind:?}"
    );
    Ok(())
}
