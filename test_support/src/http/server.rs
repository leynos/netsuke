//! Request-serving implementation for the local HTTP fixture.

use std::{
    net::{TcpListener, TcpStream},
    sync::atomic::{AtomicBool, AtomicUsize, Ordering},
};

use super::{
    HttpServerConfig, RequestLog, accept::accept_connection, request::read_request_line,
    response::FixtureResponse,
};

/// What one fixture run records about the requests it answers, and the state it
/// shares with the test that owns it.
///
/// The counter, the log, and the shutdown flag are grouped so the server thread
/// takes one argument for all three, keeping every fixture helper within the
/// argument-count limit.
#[derive(Debug, Clone, Copy)]
pub(super) struct FixtureLedger<'run> {
    /// Number of requests the fixture has answered.
    requests: &'run AtomicUsize,
    /// Request lines the fixture has answered, in arrival order.
    log: &'run RequestLog,
    /// Set by the owning handle to stop the fixture accepting connections.
    shutdown: &'run AtomicBool,
}

impl<'run> FixtureLedger<'run> {
    /// Group the request counter, request log, and shutdown flag for one run.
    #[must_use]
    pub(super) const fn new(
        requests: &'run AtomicUsize,
        log: &'run RequestLog,
        shutdown: &'run AtomicBool,
    ) -> Self {
        Self {
            requests,
            log,
            shutdown,
        }
    }
}

/// Report how one fixture connection affected the run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FixtureProgress {
    /// The client sent a request and the next response may be served.
    Continue,
    /// The connection closed without sending request bytes.
    Empty,
    /// No further connection is accepted, because the test asked the fixture
    /// to shut down.
    Shutdown,
}

/// Serve the configured responses in request order until one is not requested.
///
/// A persistent configuration repeats its first response for every request
/// until shutdown, so a tripwire keeps recording every request a run makes.
/// One-shot configurations stop after their response sequence ends or on an
/// abandoned connection.
pub(super) fn run_http_server(
    listener: &TcpListener,
    responses: &[Box<dyn FixtureResponse + Send>],
    config: &HttpServerConfig,
    ledger: &FixtureLedger<'_>,
) {
    if config.serve_until_shutdown {
        run_persistent_http_server(listener, responses, config, ledger);
        return;
    }
    for response in responses {
        if serve_fixture_response(listener, response.as_ref(), config, ledger)
            != FixtureProgress::Continue
        {
            return;
        }
    }
}

/// Repeat the configured response until explicit shutdown.
fn run_persistent_http_server(
    listener: &TcpListener,
    responses: &[Box<dyn FixtureResponse + Send>],
    config: &HttpServerConfig,
    ledger: &FixtureLedger<'_>,
) {
    let Some(response) = responses.first() else {
        return;
    };
    loop {
        if serve_fixture_response(listener, response.as_ref(), config, ledger)
            == FixtureProgress::Shutdown
        {
            return;
        }
    }
}

/// Serve one fixture response after a client sends a non-empty request.
///
/// Returns [`FixtureProgress::Empty`] when the client connects and closes (or
/// times out) without sending bytes, so a persistent listener can ignore an
/// abandoned connection instead of stopping before a later request. Returns
/// [`FixtureProgress::Shutdown`] once the test shuts the fixture down.
///
/// This helper belongs only to the local HTTP fixture: `run_http_server`
/// composes it once for every configured response, and no production call site
/// may depend on its panic-oriented test failure contract.
#[must_use]
fn serve_fixture_response(
    listener: &TcpListener,
    response: &dyn FixtureResponse,
    config: &HttpServerConfig,
    ledger: &FixtureLedger<'_>,
) -> FixtureProgress {
    let Some(mut stream) = accept_fixture_connection(listener, config, ledger.shutdown) else {
        return FixtureProgress::Shutdown;
    };
    configure_fixture_stream(&stream);
    let Some(line) = read_request_line(&mut stream, config.read_deadline(), config.poll_interval)
    else {
        return FixtureProgress::Empty;
    };
    ledger.log.record(line);
    ledger.requests.fetch_add(1, Ordering::Relaxed);
    write_fixture_response(&mut stream, response);
    FixtureProgress::Continue
}

/// Accept one client connection using the fixture configuration.
///
/// Returns `None` once `shutdown` is set, which ends the run on the signal
/// alone rather than on the wake-up connection a join sends.
fn accept_fixture_connection(
    listener: &TcpListener,
    config: &HttpServerConfig,
    shutdown: &AtomicBool,
) -> Option<TcpStream> {
    accept_connection(
        listener,
        config.accept_wait(shutdown),
        config.poll_interval,
        config.accept_timeout,
    )
}

/// Configure a fixture client stream for deadline-polled request reads.
#[expect(
    clippy::panic,
    reason = "test HTTP helper should fail fast when stream setup fails"
)]
fn configure_fixture_stream(stream: &TcpStream) {
    if let Err(err) = stream.set_nonblocking(true) {
        panic!("failed to configure stream non-blocking: {err}");
    }
}

/// Write one configured response to a fixture client stream.
///
/// Both the checked and the raw payload complete through the same contract, so
/// the response is followed by a write-side shutdown whichever was configured.
#[expect(
    clippy::panic,
    reason = "test HTTP helper should fail fast when response writing fails"
)]
fn write_fixture_response(stream: &mut TcpStream, response: &dyn FixtureResponse) {
    if let Err(err) = response.write_to(stream) {
        panic!("failed to write fixture response: {err}");
    }
}
