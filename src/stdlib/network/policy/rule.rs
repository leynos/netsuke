//! Policy-side host rules: a pattern plus what it means as an address.
//!
//! This module is the only translator from [`url::Host`] into the crate's own
//! [`HostCandidate`], which keeps the URL library out of host matching.

use std::net::Ipv4Addr;

use url::Host;

use crate::host_matching::HostCandidate;
use crate::host_pattern::HostPattern;

/// A configured host pattern, read once when the policy takes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct HostRule {
    /// The pattern as written.
    pattern: HostPattern,
    /// The IPv4 address an exact pattern spells. `None` is the ordinary case of
    /// a pattern that is not an address: a name, or a wildcard suffix, which is
    /// always literal text.
    address: Option<Ipv4Addr>,
}

impl HostRule {
    /// Build a rule, reading an exact pattern as the URL parser reads a host.
    pub(super) fn new(pattern: HostPattern) -> Self {
        let address = match Host::parse(&pattern.pattern) {
            Ok(Host::Ipv4(address)) if !pattern.wildcard => Some(address),
            _ => None,
        };
        Self { pattern, address }
    }

    /// Return whether this rule covers `candidate`, by address or by text.
    fn matches(&self, candidate: HostCandidate<'_>) -> bool {
        matches!(candidate, HostCandidate::Address(address) if self.address == Some(address))
            || self.pattern.matches(candidate)
    }
}

/// Return whether any of `rules` covers the parsed URL host.
pub(super) fn any_match(rules: &[HostRule], host: &Host<&str>) -> bool {
    let candidate = match *host {
        Host::Ipv4(address) => HostCandidate::Address(address),
        Host::Domain(name) => HostCandidate::Name(name),
        Host::Ipv6(_) => HostCandidate::Unmatchable,
    };
    rules.iter().any(|rule| rule.matches(candidate))
}
