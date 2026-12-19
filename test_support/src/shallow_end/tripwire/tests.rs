//! Cases for the proxy tripwire.
//!
//! The positive case sends a real request so the count is known to rise; a
//! tripwire that always reported zero would prove nothing about a run.

use super::ProxyTripwire;
use anyhow::{Result, ensure};
use rstest::rstest;
use std::io::{Read as _, Write as _};

#[test]
fn a_fresh_tripwire_has_recorded_no_request() -> Result<()> {
    let tripwire = ProxyTripwire::start()?;

    ensure!(
        tripwire.requests().is_empty(),
        "a freshly started tripwire should have recorded no request"
    );
    tripwire.shutdown()
}

#[test]
fn a_real_request_is_recorded() -> Result<()> {
    let tripwire = ProxyTripwire::start()?;

    // A bare TCP connection sends no request bytes, so it must not count. A full
    // HTTP request does. The response is read before the stream closes, because
    // the fixture writes its `403` after reading the request; closing first would
    // make that write fail with a broken pipe on the fixture's side.
    let address = tripwire.url().trim_start_matches("http://").to_owned();
    let mut stream = std::net::TcpStream::connect(&address)?;
    stream.write_all(b"CONNECT shallow-end-tripwire.invalid:443 HTTP/1.1\r\n\r\n")?;
    let mut response = Vec::new();
    let _bytes_read = stream.read_to_end(&mut response);
    drop(stream);

    let recorded = await_request(&tripwire);
    ensure!(
        recorded == 1,
        "the tripwire should record the one request it received, got {recorded}"
    );
    let lines = tripwire.requests();
    ensure!(
        lines
            .first()
            .is_some_and(|line| line.starts_with("CONNECT shallow-end-tripwire.invalid:443")),
        "the tripwire should record the request line, got {lines:?}"
    );
    tripwire.shutdown()
}

#[rstest]
fn proxy_env_sets_every_proxy_variable() -> Result<()> {
    let tripwire = ProxyTripwire::start()?;

    let names: Vec<&str> = tripwire
        .proxy_env()
        .into_iter()
        .map(|(name, _)| name)
        .collect();
    ensure!(
        names
            == [
                "HTTP_PROXY",
                "HTTPS_PROXY",
                "ALL_PROXY",
                "http_proxy",
                "https_proxy",
                "all_proxy"
            ],
        "the environment should set every proxy variable a client might read, got {names:?}"
    );
    tripwire.shutdown()
}

/// Poll the tripwire until it records a request, with a short deadline.
///
/// The request is written by this thread, but the fixture answers it on its own
/// thread, so the count becomes visible a moment later. A bounded wait keeps the
/// test from hanging if the fixture never sees it.
fn await_request(tripwire: &ProxyTripwire) -> usize {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
    loop {
        let count = tripwire.request_count();
        if count > 0 || std::time::Instant::now() >= deadline {
            return count;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
}
