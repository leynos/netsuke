//! A local listener that records any proxy request a run makes.
//!
//! A build that never touches the network is claimed as much as observed. The
//! proxy variables are the standard seam a client honours before it connects,
//! so pointing them at a local listener turns "no request arrived here" into
//! evidence for any client that reads them. The listener answers `403`, which a
//! TLS-capable client treats as a refusal rather than an invitation to begin a
//! handshake, so the tripwire observes the attempt without itself performing
//! one.
//!
//! Scope and reuse policy: test-only, reached through [`super`]. It reports
//! request lines; the caller decides what an empty log means.

use crate::http::{HttpResponse, RequestLog, spawn_http_server_expecting_no_requests};
use anyhow::{Context, Result};

/// A proxy tripwire: a local listener plus the environment that points at it.
#[derive(Debug)]
pub struct ProxyTripwire {
    /// The listener URL supplied through the proxy variables.
    url: String,
    /// Request lines the listener has recorded.
    log: RequestLog,
    /// The listener thread, joined on shutdown.
    server: crate::http::HttpServer,
}

impl ProxyTripwire {
    /// Start a listener that records any request and answers `403`.
    ///
    /// # Errors
    ///
    /// Returns an error when the listener cannot be bound or its thread cannot
    /// be started.
    ///
    /// # Examples
    ///
    /// ```rust,no_run
    /// use test_support::shallow_end::tripwire::ProxyTripwire;
    ///
    /// let tripwire = ProxyTripwire::start()?;
    /// assert!(tripwire.requests().is_empty());
    /// # Ok::<(), anyhow::Error>(())
    /// ```
    pub fn start() -> Result<Self> {
        let (url, log, server) =
            spawn_http_server_expecting_no_requests(HttpResponse::new(403, "shallow-end tripwire"))
                .context("start the proxy tripwire")?;
        Ok(Self { url, log, server })
    }

    /// Return the tripwire's URL, as the proxy variables carry it.
    #[must_use]
    pub fn url(&self) -> &str {
        &self.url
    }

    /// Return the local port the tripwire is listening on.
    ///
    /// # Errors
    ///
    /// Returns an error when the listener URL does not end with a numeric port.
    pub fn port(&self) -> Result<u16> {
        self.url
            .rsplit_once(':')
            .and_then(|(_, port)| port.parse().ok())
            .context("the tripwire URL should end with its numeric port")
    }

    /// Return the request lines the tripwire has received, in arrival order.
    #[must_use]
    pub fn requests(&self) -> Vec<String> {
        self.log.lines()
    }

    /// Return how many requests the tripwire has received.
    #[must_use]
    pub fn request_count(&self) -> usize {
        self.log.len()
    }

    /// Return the environment that points a client at the tripwire.
    ///
    /// All six proxy variables are set, in upper and lower case, because clients
    /// disagree about which they read. `NO_PROXY` is cleared so nothing exempts
    /// a request from being sent here.
    #[must_use]
    pub fn proxy_env(&self) -> Vec<(&'static str, String)> {
        PROXY_VARIABLES
            .into_iter()
            .map(|name| (name, self.url.clone()))
            .collect()
    }

    /// Stop the listener and join its thread.
    ///
    /// # Errors
    ///
    /// Returns an error carrying the listener thread's panic payload if it
    /// panicked, so a caller surfaces a fixture failure rather than dropping it.
    pub fn shutdown(self) -> Result<()> {
        self.server
            .join()
            .map_err(|payload| anyhow::anyhow!("proxy tripwire thread panicked: {payload:?}"))
    }
}

/// The proxy variables a client may read before it connects.
const PROXY_VARIABLES: [&str; 6] = [
    "HTTP_PROXY",
    "HTTPS_PROXY",
    "ALL_PROXY",
    "http_proxy",
    "https_proxy",
    "all_proxy",
];

#[cfg(test)]
mod tests;
