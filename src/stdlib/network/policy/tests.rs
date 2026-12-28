//! Integration-style tests for the network policy, covering host allow/block
//! precedence and scheme validation behaviour.

use super::*;

use anyhow::{Result, ensure};
use proptest::prelude::*;
use rstest::rstest;
use std::net::Ipv4Addr;
use url::Url;

struct BlocklistPrecedenceCase<'a> {
    allow_patterns: &'a [&'a str],
    block_pattern: &'a str,
    test_url: &'a str,
    expected_blocked_host: &'a str,
    failure_message: &'a str,
}

#[rstest]
#[case("http!")]
#[case("123abc")]
fn allow_scheme_rejects_invalid_input(#[case] scheme: &str) {
    let err = NetworkPolicy::default()
        .allow_scheme(scheme)
        .expect_err("invalid schemes should be rejected");
    assert!(
        matches!(
            err,
            NetworkPolicyConfigError::InvalidScheme {
                scheme: ref rejected,
                ..
            }
                if rejected == scheme
        ),
        "expected InvalidScheme for '{scheme}', got {err:?}"
    );
}

#[rstest]
fn allow_hosts_appends_patterns() -> Result<()> {
    let policy = NetworkPolicy::default()
        .deny_all_hosts()
        .allow_hosts(["example.com"])?
        .allow_hosts(["*.example.org"])?;
    let exact = Url::parse("https://example.com")?;
    let wildcard = Url::parse("https://sub.example.org")?;
    policy
        .evaluate(&exact)
        .expect("exact host should remain allowed");
    policy
        .evaluate(&wildcard)
        .expect("wildcard host should be appended");
    Ok(())
}

#[rstest]
fn allow_hosts_activates_allowlist() -> Result<()> {
    let policy = NetworkPolicy::default().allow_hosts(["example.com"])?;
    let allowed = Url::parse("https://example.com")?;
    let denied = Url::parse("https://unauthorised.test")?;
    policy
        .evaluate(&allowed)
        .expect("allowlisted host should pass");
    let err = policy
        .evaluate(&denied)
        .expect_err("non-allowlisted host should be rejected");
    ensure!(
        matches!(
            err,
            NetworkPolicyViolation::HostNotAllowlisted { ref host, .. }
                if host.as_str() == "unauthorised.test"
        ),
        "expected host unauthorised.test but was {err:?}",
    );
    Ok(())
}

#[rstest]
fn evaluate_rejects_missing_host() {
    let policy = NetworkPolicy::default()
        .allow_scheme("data")
        .expect("add data scheme");
    let url = Url::parse("data:text/plain,hello").expect("parse url");
    assert!(
        url.host_str().is_none(),
        "data URLs must not expose a host: {url:?}"
    );
    let err = policy.evaluate(&url).expect_err("missing host should fail");
    assert!(matches!(err, NetworkPolicyViolation::MissingHost { .. }));
}

#[rstest]
fn evaluate_rejects_disallowed_scheme() {
    let policy = NetworkPolicy::default();
    let url = Url::parse("http://example.com").expect("parse url");
    let err = policy
        .evaluate(&url)
        .expect_err("http scheme should be denied by default");
    assert!(
        matches!(
            err,
            NetworkPolicyViolation::SchemeNotAllowed { ref scheme, .. }
                if scheme.as_str() == "http"
        ),
        "expected scheme http but was {err:?}",
    );
}

#[rstest]
fn evaluate_respects_allowlist() -> Result<()> {
    let policy = NetworkPolicy::default()
        .deny_all_hosts()
        .allow_hosts(["example.com", "*.example.org"])?;
    let allowed = Url::parse("https://example.com")?;
    let allowed_sub = Url::parse("https://www.example.org")?;
    let denied = Url::parse("https://unauthorised.test")?;
    policy.evaluate(&allowed).expect("allow exact host");
    policy.evaluate(&allowed_sub).expect("allow wildcard host");
    let err = policy
        .evaluate(&denied)
        .expect_err("non-allowlisted host should be blocked");
    ensure!(
        matches!(
            err,
            NetworkPolicyViolation::HostNotAllowlisted { ref host, .. }
                if host.as_str() == "unauthorised.test"
        ),
        "expected host to be unauthorised.test but was {err:?}",
    );
    Ok(())
}

#[rstest]
#[case(BlocklistPrecedenceCase {
    allow_patterns: &["example.com"],
    block_pattern: "example.com",
    test_url: "https://example.com",
    expected_blocked_host: "example.com",
    failure_message: "blocklist should win when host appears in both lists",
})]
#[case(BlocklistPrecedenceCase {
    allow_patterns: &["*.example.com"],
    block_pattern: "blocked.example.com",
    test_url: "https://blocked.example.com",
    expected_blocked_host: "blocked.example.com",
    failure_message: "blocklist should win when host matches allowlist wildcard",
})]
#[case(BlocklistPrecedenceCase {
    allow_patterns: &["sub.example.com"],
    block_pattern: "*.example.com",
    test_url: "https://sub.example.com",
    expected_blocked_host: "sub.example.com",
    failure_message: "blocklist should win when wildcard matches allowlisted host",
})]
#[case(BlocklistPrecedenceCase {
    allow_patterns: &["127.0.0.1"],
    block_pattern: "127.1",
    test_url: "https://127.0.0.1",
    expected_blocked_host: "127.0.0.1",
    failure_message: "a numeric block must take precedence over the canonical allow entry",
})]
fn evaluate_blocklist_precedence(#[case] case: BlocklistPrecedenceCase<'_>) -> Result<()> {
    let BlocklistPrecedenceCase {
        allow_patterns,
        block_pattern,
        test_url,
        expected_blocked_host,
        failure_message,
    } = case;
    let policy = NetworkPolicy::default()
        .allow_hosts(allow_patterns.iter().copied())?
        .block_host(block_pattern)?;
    let url = Url::parse(test_url)?;
    let err = policy.evaluate(&url).expect_err(failure_message);
    ensure!(
        matches!(
            err,
            NetworkPolicyViolation::HostBlocked { ref host, .. }
                if host.as_str() == expected_blocked_host
        ),
        "expected blocklist to reject {expected_blocked_host} but was {err:?}",
    );
    Ok(())
}

#[rstest]
#[case("127.1")]
#[case("2130706433")]
#[case("0x7f000001")]
#[case("0177.0.0.1")]
fn numeric_host_entries_follow_url_parsing(#[case] name: &str) -> Result<()> {
    let pattern = crate::host_pattern::HostPattern::parse(name)?;
    let target = Url::parse("https://127.0.0.1")?;
    let policy = NetworkPolicy::default().allow_host_patterns([pattern.clone()])?;
    policy.evaluate(&target)?;
    let blocked = policy.block_host_pattern(pattern);
    ensure!(
        matches!(
            blocked.evaluate(&target),
            Err(NetworkPolicyViolation::HostBlocked { .. })
        ),
        "the pre-parsed block must take precedence for {name}"
    );
    Ok(())
}

/// Rules compare numerically only where the URL parser yields an IPv4 host.
///
/// Special schemes normalize every IPv4 spelling. Other schemes keep an opaque
/// host, so a rule there matches the URL text alone. Wildcard suffixes are
/// literal text for both, even when the suffix alone would read as the URL's
/// address. No rule covers an IPv6 host, including one that embeds an IPv4
/// address the rule names. Each row is checked as a block and as an allow rule.
#[rstest]
#[case::http_short_rule("127.1", "http://127.0.0.1/", true)]
#[case::https_integer_rule("2130706433", "https://127.0.0.1/", true)]
#[case::http_short_url("127.0.0.1", "http://127.1/", true)]
#[case::http_other_address("127.2", "http://127.0.0.1/", false)]
#[case::opaque_same_spelling("127.1", "custom://127.1/", true)]
#[case::opaque_canonical_url("127.1", "custom://127.0.0.1/", false)]
#[case::opaque_canonical_rule("127.0.0.1", "custom://127.1/", false)]
#[case::wildcard_canonical_suffix("*.0.1", "http://127.1/", true)]
#[case::wildcard_numeric_spelling("*.0.01", "http://127.0.0.1/", false)]
#[case::wildcard_opaque_suffix("*.1", "custom://127.1/", true)]
#[case::wildcard_suffix_spelling_the_address("*.0.01", "http://0.0.0.1/", false)]
#[case::ipv6_mapped_ipv4("127.0.0.1", "http://[::ffff:127.0.0.1]/", false)]
#[case::ipv6_mapped_wildcard("*.0.0.1", "http://[::ffff:127.0.0.1]/", false)]
#[case::ipv6_compatible_ipv4("0.0.0.1", "http://[::1]/", false)]
#[case::ipv6_opaque_scheme("127.0.0.1", "custom://[::ffff:127.0.0.1]/", false)]
fn numeric_rules_follow_the_parsed_host_kind(
    #[case] rule: &str,
    #[case] target: &str,
    #[case] matches: bool,
) -> Result<()> {
    let url = Url::parse(target)?;
    let open = NetworkPolicy::default()
        .allow_scheme("http")?
        .allow_scheme("custom")?;

    let blocked = matches!(
        open.clone().block_host(rule)?.evaluate(&url),
        Err(NetworkPolicyViolation::HostBlocked { .. })
    );
    ensure!(
        blocked == matches,
        "block rule {rule} on {target}: expected match={matches}"
    );

    let allowed = open.allow_hosts([rule])?.evaluate(&url);
    ensure!(
        if matches {
            allowed.is_ok()
        } else {
            matches!(
                allowed,
                Err(NetworkPolicyViolation::HostNotAllowlisted { .. })
            )
        },
        "allow rule {rule} on {target}: expected match={matches}, got {allowed:?}"
    );
    Ok(())
}

/// Spell one numeric part in decimal, hexadecimal, or octal.
fn spelled_part(value: u32, radix: u8, zeros: usize) -> String {
    let pad = "0".repeat(zeros);
    match radix {
        // A leading zero would turn a decimal part into an octal one.
        0 => value.to_string(),
        1 => format!("0x{pad}{value:x}"),
        2 => format!("0X{pad}{value:X}"),
        _ => format!("0{pad}{value:o}"),
    }
}

/// Spell `address` in one of the forms the URL standard reads as that address.
///
/// One to four parts: each leading part is one byte, and the last part carries
/// all the remaining bytes as one number.
fn ipv4_spelling(address: Ipv4Addr) -> impl Strategy<Value = String> {
    (1_usize..=4, prop::array::uniform4((0_u8..4, 0_usize..3))).prop_map(move |(count, styles)| {
        let bytes = address.octets();
        let tail = u32::from(address) & (u32::MAX >> (8 * (count - 1)));
        bytes
            .into_iter()
            .take(count - 1)
            .map(u32::from)
            .chain([tail])
            .zip(styles)
            .map(|(value, (radix, zeros))| spelled_part(value, radix, zeros))
            .collect::<Vec<_>>()
            .join(".")
    })
}

/// Draw an address together with one spelling of it.
fn spelled_address() -> impl Strategy<Value = (Ipv4Addr, String)> {
    any::<u32>()
        .prop_map(Ipv4Addr::from)
        .prop_flat_map(|address| (Just(address), ipv4_spelling(address)))
}

proptest! {
    /// An exact rule in any spelling names one address, to block and to allow.
    #[test]
    fn any_numeric_spelling_names_exactly_its_address(
        (address, spelling) in spelled_address(),
        other in any::<u32>().prop_map(Ipv4Addr::from),
    ) {
        prop_assume!(other != address);
        let fail = |error: &dyn std::fmt::Display| TestCaseError::fail(error.to_string());
        let target = Url::parse(&format!("http://{address}/")).map_err(|e| fail(&e))?;
        let bystander = Url::parse(&format!("http://{other}/")).map_err(|e| fail(&e))?;
        let open = NetworkPolicy::default()
            .allow_scheme("http")
            .map_err(|e| fail(&e))?;

        let blocking = open.clone().block_host(&spelling).map_err(|e| fail(&e))?;
        prop_assert!(
            matches!(
                blocking.evaluate(&target),
                Err(NetworkPolicyViolation::HostBlocked { .. })
            ),
            "block {spelling} should cover {address}"
        );
        prop_assert!(
            blocking.evaluate(&bystander).is_ok(),
            "block {spelling} should not cover {other}"
        );

        let allowing = open.allow_hosts([&spelling]).map_err(|e| fail(&e))?;
        prop_assert!(
            allowing.evaluate(&target).is_ok(),
            "allow {spelling} should cover {address}"
        );
        prop_assert!(
            matches!(
                allowing.evaluate(&bystander),
                Err(NetworkPolicyViolation::HostNotAllowlisted { .. })
            ),
            "allow {spelling} should not cover {other}"
        );
    }
}
