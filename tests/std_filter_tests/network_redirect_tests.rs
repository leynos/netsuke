//! Integration tests for policy enforcement across fetch redirects.

use std::io;

use anyhow::{Context, Result, anyhow, bail, ensure};
use minijinja::context;
use netsuke::stdlib::{NetworkPolicy, StdlibConfig};
use rstest::rstest;
use test_support::http::{self, HttpResponse};
use url::Url;

use super::support::fallible;

/// Render a fetch template with `policy` and return its output and impurity state.
pub(super) fn render_fetch(policy: NetworkPolicy, url: &str) -> Result<(String, bool)> {
    render_fetch_with_cache(policy, url, false)
}

/// Render a fetch template with a chosen cache setting.
pub(super) fn render_fetch_with_cache(
    policy: NetworkPolicy,
    url: &str,
    use_cache: bool,
) -> Result<(String, bool)> {
    let (mut env, state) = fallible::stdlib_env_with_config(
        StdlibConfig::from_current_dir()?.with_network_policy(policy),
    )?;
    state.reset_impure();
    let source = if use_cache {
        "{{ fetch(url, cache=true) }}"
    } else {
        "{{ fetch(url) }}"
    };
    fallible::register_template(&mut env, "redirect_fetch", source)?;
    let template = env
        .get_template("redirect_fetch")
        .context("fetch redirect template")?;
    let rendered = template.render(context!(url => url))?;
    Ok((rendered, state.is_impure()))
}

/// Convert a loopback fixture URL into an equivalent `localhost` URL.
///
/// Fixtures bind `127.0.0.1`, so a case that must allow the origin it connects
/// to can allow `localhost` instead of allowlisting the loopback address.
pub(super) fn localhost_url(url: &str) -> Result<String> {
    let mut parsed = Url::parse(url).context("parse redirector URL")?;
    parsed
        .set_host(Some("localhost"))
        .map_err(|_| anyhow!("redirector URL must carry a host"))?;
    Ok(parsed.to_string())
}

/// Join a fixture server and report any thread panic.
pub(super) fn join_server(server: http::HttpServer, name: &str) -> Result<()> {
    server
        .join()
        .map_err(|err| anyhow!("{name} server thread panicked: {err:?}"))
}

/// Assert that an initial allowed origin cannot connect to its denied target.
///
/// This helper is intentionally limited to the direct policy-rejection cases
/// below. Cache-mode coverage composes a distinct helper because it must also
/// exercise cache initialisation and storage behaviour.
fn assert_redirect_rejected_before_connecting(
    policy: NetworkPolicy,
    expected_details: &[&str],
) -> Result<()> {
    let (target_url, target_log, target_server) =
        match http::spawn_http_server_expecting_no_requests(HttpResponse::new(200, "denied target"))
        {
            Ok(fixture) => fixture,
            Err(err) if err.kind() == io::ErrorKind::PermissionDenied => {
                tracing::warn!("Skipping redirect policy test: cannot bind HTTP listener ({err})");
                return Ok(());
            }
            Err(err) => return Err(err).context("spawn denied redirect target"),
        };
    let (redirector_loopback_url, _redirector_requests, redirector_server) =
        http::spawn_http_server_responses([
            HttpResponse::new(302, "").with_header("Location", target_url)
        ])
        .context("spawn redirector server")?;
    let redirector_url = localhost_url(&redirector_loopback_url)?;

    let err = match render_fetch(policy, &redirector_url) {
        Ok(rendered) => bail!("denied redirect unexpectedly rendered: {rendered:?}"),
        Err(err) => err,
    };
    let message = err.to_string();
    ensure!(
        expected_details
            .iter()
            .all(|detail| message.contains(detail)),
        "redirect should report {expected_details:?}: {err}"
    );
    join_server(redirector_server, "redirector")?;
    join_server(target_server, "denied redirect target")?;
    ensure!(
        target_log.is_empty(),
        "denied target must receive no request: {:?}",
        target_log.lines(),
    );
    Ok(())
}

/// Verify a blocked redirect target receives no request.
#[rstest]
#[case("127.0.0.1")]
#[case("127.1")]
fn numeric_host_block_stops_a_redirect_before_connecting(#[case] host: &str) -> Result<()> {
    let policy = NetworkPolicy::default()
        .allow_scheme("http")?
        .deny_all_hosts()
        .allow_hosts(["localhost", "127.0.0.1"])?
        .block_host(host)?;
    assert_redirect_rejected_before_connecting(policy, &["Redirect URL", "is blocked by policy"])
}

/// Verify default-deny rejects a redirect target outside the allowlist.
#[rstest]
fn fetch_rejects_non_allowlisted_redirect_before_connecting() -> Result<()> {
    let policy = NetworkPolicy::default()
        .allow_scheme("http")?
        .deny_all_hosts()
        .allow_hosts(["localhost"])?;
    assert_redirect_rejected_before_connecting(policy, &["not on the allowlist"])
}

/// Verify allowed same-origin relative redirects preserve GET semantics.
#[rstest]
fn fetch_follows_relative_redirect_within_allowed_origin() -> Result<()> {
    let (url, requests, server) = match http::spawn_http_server_responses([
        HttpResponse::new(302, "").with_header("Location", "/next"),
        HttpResponse::new(200, "redirected body"),
    ]) {
        Ok(server) => server,
        Err(err) if err.kind() == io::ErrorKind::PermissionDenied => {
            tracing::warn!("Skipping relative redirect test: cannot bind HTTP listener ({err})");
            return Ok(());
        }
        Err(err) => bail!("spawn relative redirect server: {err}"),
    };
    let policy = NetworkPolicy::default().allow_scheme("http")?;

    let (rendered, impure) = render_fetch(policy, &url)?;
    join_server(server, "relative redirect")?;
    ensure!(
        rendered == "redirected body",
        "relative redirect should return its body"
    );
    ensure!(
        impure,
        "relative redirect fetch should mark the template impure"
    );
    ensure!(
        requests.load(std::sync::atomic::Ordering::Relaxed) == 2,
        "relative redirect should issue exactly two requests",
    );
    Ok(())
}

/// Assert that one cache mode rejects a blocked redirect before connecting to it.
fn assert_cache_mode_rejects_blocked_redirect(use_cache: bool) -> Result<()> {
    let (target_url, target_log, target_server) =
        match http::spawn_http_server_expecting_no_requests(HttpResponse::new(
            200,
            "blocked target",
        )) {
            Ok(fixture) => fixture,
            Err(err) if err.kind() == io::ErrorKind::PermissionDenied => return Ok(()),
            Err(err) => return Err(err).context("spawn cached redirect target"),
        };
    let (redirector_loopback_url, _redirector_requests, redirector_server) =
        http::spawn_http_server_responses([
            HttpResponse::new(302, "").with_header("Location", target_url)
        ])
        .context("spawn cached redirector")?;
    let policy = NetworkPolicy::default()
        .allow_scheme("http")?
        .deny_all_hosts()
        .allow_hosts(["localhost"])?;
    let redirector_url = localhost_url(&redirector_loopback_url)?;

    let result = render_fetch_with_cache(policy, &redirector_url, use_cache);
    ensure!(
        result.is_err(),
        "blocked redirect should fail in both cache modes",
    );
    join_server(redirector_server, "cached redirector")?;
    join_server(target_server, "cached redirect target")?;
    ensure!(
        target_log.is_empty(),
        "blocked target must receive no request when cache={use_cache}: {:?}",
        target_log.lines(),
    );
    Ok(())
}

/// Verify cached and uncached fetches share redirect-policy enforcement.
#[rstest]
#[case(false)]
#[case(true)]
fn fetch_cache_modes_reject_blocked_redirects_before_connecting(
    #[case] use_cache: bool,
) -> Result<()> {
    assert_cache_mode_rejects_blocked_redirect(use_cache)
}

/// Verify redirects to a previously visited URL fail deterministically.
#[rstest]
fn fetch_rejects_redirect_loops() -> Result<()> {
    let (url, requests, server) = match http::spawn_http_server_responses([
        HttpResponse::new(302, "").with_header("Location", "/loop"),
        HttpResponse::new(302, "").with_header("Location", "/loop"),
    ]) {
        Ok(server) => server,
        Err(err) if err.kind() == io::ErrorKind::PermissionDenied => return Ok(()),
        Err(err) => bail!("spawn loop redirector: {err}"),
    };

    let err = render_fetch(NetworkPolicy::default().allow_scheme("http")?, &url)
        .expect_err("redirect loop should fail");
    join_server(server, "loop redirector")?;
    ensure!(
        err.to_string().contains("Redirect loop"),
        "expected loop error: {err}"
    );
    ensure!(
        requests.load(std::sync::atomic::Ordering::Relaxed) == 2,
        "redirect loop should stop before a third request",
    );
    Ok(())
}

/// A redirect fixture whose `Location` the adapter cannot follow.
///
/// The adapter owns the header parse, so these responses fail before the chain
/// receives a target. Each variant carries both the response to serve and the
/// diagnostic its failure must report, which keeps the expected text out of the
/// call sites and names the failure instead of describing it.
#[derive(Clone, Copy, Debug)]
enum UnusableLocation {
    /// A `302` that carries no `Location` header at all.
    Headerless,
    /// A `302` whose `Location` cannot be resolved against the current URL.
    Unparsable,
}

impl UnusableLocation {
    /// The fixture response that provokes this failure.
    fn response(self) -> HttpResponse {
        match self {
            Self::Headerless => HttpResponse::new(302, ""),
            Self::Unparsable => HttpResponse::new(302, "").with_header("Location", "http://[::1"),
        }
    }

    /// The diagnostic fragment the failing fetch must report.
    const fn diagnostic(self) -> &'static str {
        match self {
            Self::Headerless => "did not include a Location header",
            Self::Unparsable => "Invalid redirect location",
        }
    }
}

/// Assert a fetch fails for `case` after exactly one fixture request.
///
/// Both header failures stop at the first response, which is what the request
/// count proves: the fixture answers once, so a second request would find no
/// queued response. A denied bind skips the case.
fn assert_single_response_failure(case: UnusableLocation) -> Result<()> {
    let (url, requests, server) = match http::spawn_http_server_responses([case.response()]) {
        Ok(server) => server,
        Err(err) if err.kind() == io::ErrorKind::PermissionDenied => return Ok(()),
        Err(err) => bail!("spawn redirect fixture: {err}"),
    };

    let err = match render_fetch(NetworkPolicy::default().allow_scheme("http")?, &url) {
        Ok(rendered) => bail!("an unusable Location unexpectedly rendered: {rendered:?}"),
        Err(err) => err,
    };
    join_server(server, "redirect fixture")?;
    let expected = case.diagnostic();
    ensure!(
        err.to_string().contains(expected),
        "expected '{expected}' for {case:?}, got: {err}",
    );
    ensure!(
        requests.load(std::sync::atomic::Ordering::Relaxed) == 1,
        "an unusable Location should stop after the first request",
    );
    Ok(())
}

/// Verify a redirect response with no `Location` header fails without a retry.
#[rstest]
fn fetch_rejects_redirect_without_a_location_header() -> Result<()> {
    assert_single_response_failure(UnusableLocation::Headerless)
}

/// Verify a redirect response with an unparsable `Location` fails the same way.
#[rstest]
fn fetch_rejects_redirect_with_an_invalid_location_header() -> Result<()> {
    assert_single_response_failure(UnusableLocation::Unparsable)
}

/// Verify a redirect chain exceeding the limit fails before opening another hop.
#[rstest]
fn fetch_rejects_redirect_chains_beyond_the_limit() -> Result<()> {
    let responses = (1..=6)
        .map(|hop| HttpResponse::new(302, "").with_header("Location", format!("/hop/{hop}")));
    let (url, requests, server) = match http::spawn_http_server_responses(responses) {
        Ok(server) => server,
        Err(err) if err.kind() == io::ErrorKind::PermissionDenied => return Ok(()),
        Err(err) => bail!("spawn redirect chain server: {err}"),
    };

    let err = render_fetch(NetworkPolicy::default().allow_scheme("http")?, &url)
        .expect_err("over-limit redirect chain should fail");
    join_server(server, "redirect chain")?;
    ensure!(
        err.to_string().contains("Redirect limit"),
        "expected limit error: {err}"
    );
    ensure!(
        requests.load(std::sync::atomic::Ordering::Relaxed) == 6,
        "redirect limit should stop before a seventh request",
    );
    Ok(())
}
