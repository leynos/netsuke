//! Disclosure regressions for response-processing failures seen by templates.
//!
//! Each case renders the registered `fetch` function against a loopback
//! server, using a URL that carries a username, password, query, and fragment,
//! so the diagnostic asserted here is the one a manifest author would receive.

use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

use anyhow::{Context, Result, anyhow, ensure};
use minijinja::{Environment, ErrorKind, context};
use rstest::rstest;
use test_support::http::{self, RawHttpResponse};
use url::Url;

use super::super::tests_support::{
    CacheWorkspace, REDIRECT_SECRET, REDIRECT_USER, cache_workspace, credentialed_loopback_url,
};
use super::super::{NetworkConfig, NetworkPolicy, register_functions};
use crate::localization::{self, keys};
use crate::stdlib::DEFAULT_FETCH_CACHE_DIR;

/// Response size limit the cases configure.
const LIMIT: u64 = 16;
/// Query string a diagnostic must not repeat.
const QUERY: &str = "private-query";
/// Fragment a diagnostic must not repeat.
const FRAGMENT: &str = "private-fragment";

/// Which response-processing failure the loopback server provokes.
#[derive(Clone, Copy, Debug)]
enum Failure {
    /// A complete body one byte over [`LIMIT`].
    Oversized,
    /// A body that closes short of its declared `Content-Length`.
    Truncated,
}

impl Failure {
    /// The bytes the loopback server sends.
    fn response(self) -> RawHttpResponse {
        match self {
            Self::Oversized => RawHttpResponse::text(concat!(
                "HTTP/1.1 200 OK\r\nContent-Length: 17\r\nConnection: close\r\n\r\n",
                "xxxxxxxxxxxxxxxxx",
            )),
            Self::Truncated => RawHttpResponse::text(concat!(
                "HTTP/1.1 200 OK\r\nContent-Length: 16\r\nConnection: close\r\n\r\n",
                "partial",
            )),
        }
    }

    /// The localized diagnostic naming `url`, which must already be redacted.
    ///
    /// The truncated case pins the `details` text that the locked `ureq`
    /// release reports for a short body. It names no URL; an upgrade that
    /// changes it must be checked for disclosure before this is updated.
    fn expected_message(self, url: &str) -> String {
        match self {
            Self::Oversized => localization::message(keys::STDLIB_FETCH_RESPONSE_LIMIT_EXCEEDED)
                .with_arg("url", url)
                .with_arg("limit", LIMIT)
                .to_string(),
            Self::Truncated => localization::message(keys::STDLIB_FETCH_RESPONSE_READ_FAILED)
                .with_arg("url", url)
                .with_arg("details", "Peer disconnected")
                .to_string(),
        }
    }
}

#[rstest]
#[case::oversized(Failure::Oversized)]
#[case::truncated(Failure::Truncated)]
fn registered_fetch_response_errors_disclose_no_url_secrets(
    cache_workspace: Result<CacheWorkspace>,
    #[case] failure: Failure,
) -> Result<()> {
    let (_temp, root, _path) = cache_workspace?;
    let (fixture_url, requests, _server) = http::spawn_raw_http_server(failure.response())
        .context("spawn HTTP server for response disclosure test")?;
    let mut url: Url = credentialed_loopback_url(&fixture_url)?;
    url.set_query(Some(QUERY));
    url.set_fragment(Some(FRAGMENT));

    let impure = Arc::new(AtomicBool::new(false));
    let mut env = Environment::new();
    register_functions(
        &mut env,
        Arc::clone(&impure),
        NetworkConfig {
            cache_root: root,
            cache_relative: DEFAULT_FETCH_CACHE_DIR.into(),
            policy: NetworkPolicy::default()
                .allow_scheme("http")
                .context("allow http scheme for response disclosure test")?,
            max_response_bytes: LIMIT,
        },
    );
    let Err(err) = env.render_str("{{ fetch(url) }}", context! { url => url.as_str() }) else {
        return Err(anyhow!("expected the {failure:?} response to fail"));
    };

    let rendered = err.to_string();
    ensure!(
        err.kind() == ErrorKind::InvalidOperation,
        "{failure:?} should report InvalidOperation but was {:?}: {rendered}",
        err.kind(),
    );
    let expected = failure.expected_message(&format!("{fixture_url}/start"));
    ensure!(
        rendered.contains(&expected),
        "{failure:?} should report {expected:?} with the path retained, got {rendered}",
    );
    for secret in [REDIRECT_USER, REDIRECT_SECRET, QUERY, FRAGMENT] {
        ensure!(
            !rendered.contains(secret),
            "{failure:?} must not disclose {secret}: {rendered}",
        );
    }
    ensure!(
        requests.load(Ordering::SeqCst) == 1,
        "{failure:?} must come from the loopback response",
    );
    ensure!(
        impure.load(Ordering::Relaxed),
        "a failed network fetch should mark the template impure",
    );
    Ok(())
}
