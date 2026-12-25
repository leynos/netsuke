//! Property tests for the URL redaction every fetch diagnostic shares.
//!
//! Expected values come from the input URL's own components or from literals,
//! never from the function under test. The output is compared whole and by
//! parsed component, so a generated secret that also occurs in the host or the
//! path cannot fail a case falsely.

use proptest::prelude::*;
use url::Url;

use super::redacted_url;

/// Text for userinfo, path, query, and fragment, before URL encoding.
///
/// Covers arbitrary printable text, including non-ASCII, and text that already
/// looks percent-encoded or carries URL delimiters.
fn component() -> impl Strategy<Value = String> {
    prop_oneof!["\\PC{1,12}", "(%[0-9A-F]{2}|[a-z@:/?#&= é雪]){1,8}",]
}

/// Scheme and authority of a URL that has a host.
fn origin() -> impl Strategy<Value = String> {
    let schemes = prop::sample::select(vec!["http", "https", "ftp", "ws", "custom"]);
    let hosts = prop::sample::select(vec!["example.com", "bücher.example", "127.0.0.1", "[::1]"]);
    (schemes, hosts, prop::option::of(any::<u16>())).prop_map(|(scheme, host, port)| {
        let port_text = port.map_or_else(String::new, |number| format!(":{number}"));
        format!("{scheme}://{host}{port_text}")
    })
}

proptest! {
    /// Verify redaction drops userinfo, query, and fragment and keeps the rest.
    #[test]
    fn generated_urls_keep_only_the_location(
        origin_text in origin(),
        username in prop::option::of(component()),
        password in prop::option::of(component()),
        segments in prop::collection::vec(component(), 0..4),
        query in prop::option::of(component()),
        fragment in prop::option::of(component()),
    ) {
        let mut url = Url::parse(&origin_text).expect("generated origin should parse");
        url.set_path(&segments.join("/"));
        url.set_username(username.as_deref().unwrap_or(""))
            .expect("a URL with a host should accept a username");
        url.set_password(password.as_deref())
            .expect("a URL with a host should accept a password");
        url.set_query(query.as_deref());
        url.set_fragment(fragment.as_deref());

        let redacted = redacted_url(&url);

        let host = url.host_str().expect("generated URL should have a host");
        let port = url.port().map_or_else(String::new, |number| format!(":{number}"));
        let expected = format!("{}://{host}{port}{}", url.scheme(), url.path());
        prop_assert_eq!(&redacted, &expected, "redacting {}", url);

        let parsed = Url::parse(&redacted).expect("redacted URL should parse");
        prop_assert_eq!(parsed.username(), "");
        prop_assert_eq!(parsed.password(), None);
        prop_assert_eq!(parsed.query(), None);
        prop_assert_eq!(parsed.fragment(), None);
        prop_assert_eq!(parsed.scheme(), url.scheme());
        prop_assert_eq!(parsed.host_str(), url.host_str());
        prop_assert_eq!(parsed.port(), url.port());
        prop_assert_eq!(parsed.path(), url.path());
    }

    /// Verify a URL that cannot be a base is withheld entirely.
    #[test]
    fn generated_cannot_be_a_base_urls_are_withheld(
        scheme in prop::sample::select(vec!["mailto", "data", "custom"]),
        opaque in "[a-z0-9:@.%é雪]{0,16}",
        query in prop::option::of(component()),
        fragment in prop::option::of(component()),
    ) {
        let mut url = Url::parse(&format!("{scheme}:{opaque}"))
            .expect("generated opaque URL should parse");
        url.set_query(query.as_deref());
        url.set_fragment(fragment.as_deref());
        prop_assert!(url.cannot_be_a_base(), "{} should be opaque", url);

        prop_assert_eq!(redacted_url(&url), "<redacted URL>", "redacting {}", url);
    }
}
