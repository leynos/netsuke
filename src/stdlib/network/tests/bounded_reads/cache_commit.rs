//! Inject faults into the fetch-cache operation and check what it leaves behind.
//!
//! Every case fetches from a loopback server into a non-default,
//! capability-relative cache directory. Read and limit failures come from the
//! server itself; write, synchronization, removal and unwind failures replace
//! one effect of the [`CacheCommit`] the production wiring consumes.

use std::{
    cell::{Cell, RefCell},
    io::{self, Write as _},
    panic::{AssertUnwindSafe, catch_unwind},
    sync::{Arc, atomic::AtomicBool},
};

use camino::Utf8PathBuf;
use cap_std::{
    ambient_authority,
    fs_utf8::{Dir, File},
};
use minijinja::value::{Kwargs, Value};
use test_support::http::{self, HttpServer, RawHttpResponse};
use url::Url;

use super::super::super::cache::{cache_key, discard_partial_cache};
use super::super::super::commit::CacheCommit;
use super::super::super::{
    CacheEntry, FetchContext, NetworkConfig, NetworkPolicy, fetch, fetch_remote_with_cache,
};
use super::super::{CacheWorkspace, Result, anyhow, cache_workspace, ensure, rstest};
use crate::localization::{self, keys};

/// Cache directory, relative to the workspace capability, that no default names.
const CACHE_DIR: &str = "custom/fetch-store";

/// Response size limit; larger than one read chunk, so a prefix is accepted.
const LIMIT: u64 = 10_000;

/// The fault a case injects.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Fault {
    /// Nothing fails; the control case.
    None,
    /// The server closes before sending the length it declared.
    Read,
    /// The server sends more than [`LIMIT`] bytes.
    Limit,
    /// The entry accepts a prefix and then refuses further writes.
    Write,
    /// Synchronization fails after the whole body was written.
    Sync,
    /// Synchronization fails and so does removal.
    Removal,
    /// A panic unwinds after a prefix was written.
    Unwind,
}

/// What the removal effect saw each time it ran.
#[derive(Default)]
struct Removals {
    /// Number of removal attempts.
    attempts: Cell<usize>,
    /// Entry content found on disk at the last attempt.
    content: RefCell<Vec<u8>>,
    /// Whether a handle to the entry was still open at the last attempt.
    was_open: Cell<bool>,
}

/// Report whether this process holds a descriptor on the entry at `suffix`.
///
/// Elsewhere than Linux this reports `false`; Windows instead fails the
/// removal of an open file, which the entry-state assertion catches.
fn holds_open(suffix: &str) -> bool {
    if !cfg!(target_os = "linux") {
        return false;
    }
    Dir::open_ambient_dir("/proc/self/fd", ambient_authority())
        .and_then(|descriptors| {
            Ok(descriptors.entries()?.flatten().any(|descriptor| {
                descriptor
                    .file_name()
                    .and_then(|name| descriptors.read_link_contents(name))
                    .is_ok_and(|target| target.as_str().ends_with(suffix))
            }))
        })
        .unwrap_or(false)
}

/// Serve the response that provokes `fault`, returning the body it carries.
fn serve(fault: Fault) -> Result<(String, HttpServer, Vec<u8>)> {
    let body = match fault {
        Fault::Limit => vec![b'x'; usize::try_from(LIMIT)? * 2],
        _ => b"response body".to_vec(),
    };
    let text = String::from_utf8(body.clone())?;
    let (url, server) = if fault == Fault::Read {
        let declared = body.len() + 1;
        http::spawn_raw_http_server(RawHttpResponse::text(&format!(
            "HTTP/1.1 200 OK\r\nContent-Length: {declared}\r\n\r\n{text}"
        )))
        .map(|(url, _requests, server)| (url, server))?
    } else {
        http::spawn_http_server(text)?
    };
    Ok((url, server, body))
}

/// Build a context that caches under [`CACHE_DIR`] and may fetch from loopback.
fn context(root: Arc<Dir>) -> Result<FetchContext> {
    Ok(FetchContext::new(NetworkConfig {
        cache_root: root,
        cache_relative: Utf8PathBuf::from(CACHE_DIR),
        policy: NetworkPolicy::default().allow_scheme("http")?,
        max_response_bytes: LIMIT,
    }))
}

/// Return the localized text of `key` that precedes its `details` argument.
fn before_details(key: &'static str, url: &Url) -> Result<String> {
    let marker = "DETAILS";
    let message = localization::message(key)
        .with_arg("url", url.as_str())
        .with_arg("details", marker)
        .to_string();
    message
        .split_once(marker)
        .map(|(prefix, _)| prefix.to_owned())
        .ok_or_else(|| anyhow!("message should carry its details: {message}"))
}

/// Check that `error` is the failure `fault` injected, not a later one.
fn assert_primary_error(fault: Fault, url: &Url, error: &str) -> Result<()> {
    let expected = match fault {
        Fault::Read => vec![before_details(
            keys::STDLIB_FETCH_RESPONSE_READ_FAILED,
            url,
        )?],
        Fault::Limit => vec![
            localization::message(keys::STDLIB_FETCH_RESPONSE_LIMIT_EXCEEDED)
                .with_arg("url", url.as_str())
                .with_arg("limit", LIMIT)
                .to_string(),
        ],
        Fault::Write => vec![
            before_details(keys::STDLIB_FETCH_CACHE_WRITE_FAILED, url)?,
            "injected write failure".to_owned(),
        ],
        Fault::Sync | Fault::Removal => vec![
            localization::message(keys::STDLIB_FETCH_ACTION_SYNC_CACHE).to_string(),
            "injected sync failure".to_owned(),
        ],
        Fault::None | Fault::Unwind => return Err(anyhow!("{fault:?} returns no error")),
    };
    ensure!(
        expected.iter().all(|fragment| error.contains(fragment)),
        "{fault:?} must report {expected:?}, got {error}"
    );
    Ok(())
}

/// Everything one faulted fetch did to its entry.
struct Observation {
    /// What the fetch returned, or the panic it unwound with.
    outcome: std::thread::Result<std::result::Result<Vec<u8>, minijinja::Error>>,
    /// Number of write effects made on the open entry.
    writes: usize,
    /// Whether the handle probe saw the writer while it was open.
    was_open_while_writing: bool,
    /// What the removal effect saw.
    removals: Removals,
}

/// Fetch `url` into `dir` with the effects `fault` replaces.
fn fetch_with_fault(fault: Fault, url: &Url, context: &FetchContext, dir: &Dir) -> Observation {
    let key = cache_key(url.as_str());
    let suffix = format!("{CACHE_DIR}/{key}");
    let writes = Cell::new(0_usize);
    let was_open_while_writing = Cell::new(false);
    let write = |file: &mut File, bytes: &[u8]| {
        writes.set(writes.get() + 1);
        was_open_while_writing.set(holds_open(&suffix));
        match (fault, writes.get()) {
            (Fault::Write | Fault::Unwind, 1) => file.write(bytes.get(..4).unwrap_or(bytes)),
            (Fault::Write, _) => Err(io::Error::other("injected write failure")),
            (Fault::Unwind, _) => std::panic::resume_unwind(Box::new("injected unwind")),
            _ => file.write(bytes),
        }
    };
    let sync = |file: &File| match fault {
        Fault::Sync | Fault::Removal => Err(io::Error::other("injected sync failure")),
        _ => file.sync_all(),
    };
    let removals = Removals::default();
    let discard = |entry: &CacheEntry<'_>| {
        removals.attempts.set(removals.attempts.get() + 1);
        removals.was_open.set(holds_open(&suffix));
        *removals.content.borrow_mut() = dir.read(entry.path()).unwrap_or_default();
        if fault == Fault::Removal {
            // A directory in the entry's place makes the real removal fail.
            drop(dir.remove_file(entry.path()));
            drop(dir.create_dir(entry.path()));
        }
        discard_partial_cache(entry);
    };
    let commit = CacheCommit {
        write: &write,
        sync: &sync,
        discard: &discard,
        ..CacheCommit::new(CacheEntry::new(dir, &key))
    };

    let impure = Arc::new(AtomicBool::new(false));
    let outcome = catch_unwind(AssertUnwindSafe(|| {
        fetch_remote_with_cache(url, context, &impure, &commit)
    }));

    Observation {
        outcome,
        writes: writes.get(),
        was_open_while_writing: was_open_while_writing.get(),
        removals,
    }
}

/// Check the one removal a failed fetch must attempt, and what it leaves.
fn assert_discarded(
    fault: Fault,
    removals: &Removals,
    body: &[u8],
    (dir, key): (&Dir, &str),
) -> Result<()> {
    ensure!(
        removals.attempts.get() == 1,
        "{fault:?} must attempt one removal, saw {}",
        removals.attempts.get()
    );
    ensure!(!removals.was_open.get(), "{fault:?} removed an open entry");
    let written = removals.content.borrow();
    ensure!(
        !written.is_empty() && body.starts_with(&written),
        "{fault:?} must leave a real prefix to remove, found {} bytes",
        written.len()
    );
    if fault == Fault::Removal {
        ensure!(
            dir.metadata(key)?.is_dir(),
            "failed removal leaves the node"
        );
    } else {
        ensure!(!dir.try_exists(key)?, "{fault:?} must remove the entry");
    }
    Ok(())
}

#[rstest]
#[case::success(Fault::None)]
#[case::read(Fault::Read)]
#[case::limit(Fault::Limit)]
#[case::write(Fault::Write)]
#[case::sync(Fault::Sync)]
#[case::removal(Fault::Removal)]
#[cfg_attr(panic = "unwind", case::unwind(Fault::Unwind))]
fn fetch_commits_or_discards_the_entry(
    cache_workspace: Result<CacheWorkspace>,
    #[case] fault: Fault,
) -> Result<()> {
    let (_temp, root, _) = cache_workspace?;
    let (address, _server, body) = serve(fault)?;
    let url = Url::parse(&address)?;
    let context = context(root)?;
    let dir = context.open_cache_dir()?;
    let key = cache_key(url.as_str());

    let seen = fetch_with_fault(fault, &url, &context, &dir);

    ensure!(seen.writes > 0, "{fault:?} must write to the real entry");
    ensure!(
        seen.was_open_while_writing == cfg!(target_os = "linux"),
        "the open-handle probe must see the writer while it is open"
    );
    match seen.outcome {
        Err(_) => ensure!(fault == Fault::Unwind, "{fault:?} must not unwind"),
        Ok(Ok(bytes)) => {
            ensure!(fault == Fault::None, "{fault:?} must prevent the commit");
            ensure!(bytes == body, "the committed fetch must return the body");
        }
        Ok(Err(error)) => assert_primary_error(fault, &url, &error.to_string())?,
    }
    if fault == Fault::None {
        ensure!(
            seen.removals.attempts.get() == 0,
            "a committed entry must stay"
        );
        ensure!(dir.read(&key)? == body, "expected a complete cache entry");
        return Ok(());
    }
    assert_discarded(fault, &seen.removals, &body, (&dir, &key))
}

/// Cover the production removal effect, which the cases above wrap.
#[rstest]
fn truncated_response_leaves_no_entry(cache_workspace: Result<CacheWorkspace>) -> Result<()> {
    let (_temp, root, _) = cache_workspace?;
    let (url, _server, _body) = serve(Fault::Read)?;
    let context = context(root)?;
    let kwargs = [("cache", Value::from(true))]
        .into_iter()
        .collect::<Kwargs>();

    let error = fetch(&url, &kwargs, &Arc::new(AtomicBool::new(false)), &context)
        .err()
        .ok_or_else(|| anyhow!("a truncated response must fail"))?;

    assert_primary_error(Fault::Read, &Url::parse(&url)?, &error.to_string())?;
    let key = cache_key(Url::parse(&url)?.as_str());
    ensure!(
        !context.open_cache_dir()?.try_exists(&key)?,
        "the partial entry must be removed"
    );
    Ok(())
}
