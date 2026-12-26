//! Read network connection attempts from a trace, with their address.
//!
//! A Unix-domain socket is local and accepted: only `AF_INET` and `AF_INET6`
//! leave the host. The family is read from the address selectors the call
//! carries, not from a quoted path, so a socket at `/run/AF_INET` is still a
//! local socket. This mirrors the attempt reader's rule but keeps the address
//! so a caller can report the targeted host rather than only the fact of a
//! connection.

use super::calls;
use super::strings::unquoted;

/// One network address a traced run tried to reach.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NetworkAttempt {
    /// The process id that issued the call.
    pub pid: u32,
    /// The syscall name, such as `connect` or `sendto`.
    pub syscall: String,
    /// The address family the call named, such as `AF_INET`.
    pub family: String,
    /// The address text exactly as `strace` rendered it.
    pub address: String,
}

/// Read every Internet-family connection attempt in a trace, in trace order.
///
/// Calls split across `<unfinished ...>` and resumed lines are paired before
/// this reader sees them, so a connection attempt issued while another process
/// was logging is still reported.
///
/// # Examples
///
/// ```
/// use test_support::syscall_trace::network::attempts;
///
/// let line = concat!(
///     "7 connect(3, {sa_family=AF_INET, sin_port=htons(443), ",
///     "sin_addr=inet_addr(\"93.184.216.34\")}, 16) = -1 ENETUNREACH",
/// );
/// let found = attempts(line);
/// assert_eq!(found.len(), 1);
/// assert_eq!(found[0].family, "AF_INET");
/// ```
#[must_use]
pub fn attempts(log: &str) -> Vec<NetworkAttempt> {
    calls::resolve(log)
        .into_iter()
        .filter_map(|call| {
            if !NETWORK_SYSCALLS.contains(&call.name.as_str()) {
                return None;
            }
            let family = address_family(&call.arguments)?;
            Some(NetworkAttempt {
                pid: call.pid,
                syscall: call.name,
                family,
                address: call.arguments.trim_end().to_owned(),
            })
        })
        .collect()
}

/// Return the Internet address family the call names, if any.
///
/// Both selectors are searched so a `sendmsg` carrying several messages is
/// reported when any one of them leaves the host, and the family is matched as
/// a whole token so a path is never mistaken for one.
fn address_family(arguments: &str) -> Option<String> {
    let selectors = unquoted(arguments);
    INTERNET_FAMILIES
        .into_iter()
        .find(|family| selectors.contains(family))
        .map(str::to_owned)
}

/// The address families that reach another host.
///
/// `AF_INET6` is listed before `AF_INET` because it contains the latter as a
/// substring; a search that tried `AF_INET` first would misclassify every IPv6
/// connection as IPv4.
const INTERNET_FAMILIES: [&str; 2] = ["AF_INET6", "AF_INET"];

/// Syscalls that can carry a socket address.
const NETWORK_SYSCALLS: [&str; 4] = ["connect", "sendto", "sendmsg", "sendmmsg"];

#[cfg(test)]
mod tests;
