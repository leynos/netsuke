//! Property tests: production admission equals an independent scan oracle.
//!
//! The oracle reimplements the admission rules from ADR-0019 as a flat scan.
//! It shares no code with production, so a rule that production drops, adds, or
//! reorders disagrees here instead of passing unnoticed.

use crate::shell_selection::HostFamily;
use crate::trusted_shell::search_path::{SearchPath, SkipReason, TrustedEnvironment};
use proptest::prelude::*;
use proptest::strategy::ValueTree;
use proptest::test_runner::TestRunner;
use std::collections::BTreeSet;
use std::ffi::OsString;

/// Components that reach every rule either host family can apply.
const COMPONENTS: &[&str] = &[
    "/a",
    "/b",
    "//c",
    "",
    "rel",
    "~/.dotnet/tools",
    "C:\\x",
    "\\rooted",
    "\\\\server\\share",
    "/a b",
    "C:/a",
    "\\\\?\\C:\\a",
    "C:\\a\"b",
    "/a\0b",
];

/// Draw one host family.
fn host_strategy() -> impl Strategy<Value = HostFamily> {
    prop_oneof![Just(HostFamily::UnixLike), Just(HostFamily::Windows),]
}

/// Draw zero to five components.
fn components_strategy() -> impl Strategy<Value = Vec<&'static str>> {
    prop::collection::vec(prop::sample::select(COMPONENTS), 0..=5)
}

/// Report whether `component` is an absolute path, by the ADR's text alone.
fn is_absolute(component: &str, host: HostFamily) -> bool {
    match host {
        HostFamily::UnixLike => component.starts_with('/'),
        HostFamily::Windows => {
            let drive_rooted = matches!(
                component.as_bytes(),
                [drive, b':', b'/' | b'\\', ..] if drive.is_ascii_alphabetic()
            );
            drive_rooted || is_unc(component)
        }
    }
}

/// Report whether `component` names a complete UNC share.
fn is_unc(component: &str) -> bool {
    let Some(rest) = component
        .strip_prefix("\\\\")
        .or_else(|| component.strip_prefix("//"))
    else {
        return false;
    };
    let mut parts = rest.split(['/', '\\']);
    parts.next().is_some_and(|server| !server.is_empty())
        && parts.next().is_some_and(|share| !share.is_empty())
}

/// Report whether `component` names the device or verbatim namespace.
fn is_namespace(component: &str) -> bool {
    let mut characters = component.chars();
    matches!(
        (characters.next(), characters.next(), characters.next()),
        (Some(first), Some(second), Some(third))
            if opens_namespace(first, second, third)
    )
}

/// Report whether the leading characters open a Windows namespace.
const fn opens_namespace(first: char, second: char, third: char) -> bool {
    is_separator_pair(first, second) && matches!(third, '.' | '?')
}

/// Report whether both characters are Windows path separators.
const fn is_separator_pair(first: char, second: char) -> bool {
    is_windows_separator(first) && is_windows_separator(second)
}

/// Report whether `character` separates Windows path components.
const fn is_windows_separator(character: char) -> bool {
    matches!(character, '/' | '\\')
}

/// Classify one component independently of production.
fn classify(component: &str, host: HostFamily) -> Option<SkipReason> {
    if component.contains('\0') {
        Some(SkipReason::Nul)
    } else if component.is_empty() {
        Some(SkipReason::Empty)
    } else if host == HostFamily::Windows && component.contains('"') {
        Some(SkipReason::Quoted)
    } else if host == HostFamily::Windows && is_namespace(component) {
        Some(SkipReason::DeviceNamespace)
    } else if !is_absolute(component, host) {
        Some(SkipReason::NotAbsolute)
    } else {
        None
    }
}

/// The separator a host family uses in `PATH`.
const fn separator(host: HostFamily) -> &'static str {
    match host {
        HostFamily::UnixLike => ":",
        HostFamily::Windows => ";",
    }
}

/// The scan oracle: kept texts in order and skipped positions with reasons.
pub(super) fn oracle(
    host: HostFamily,
    raw: Option<&str>,
) -> (Vec<String>, Vec<(usize, SkipReason)>) {
    let Some(present) = raw else {
        return (Vec::new(), Vec::new());
    };
    let mut kept = Vec::new();
    let mut skipped = Vec::new();
    for (position, component) in present.split(separator(host)).enumerate() {
        match classify(component, host) {
            Some(reason) => skipped.push((position, reason)),
            None => kept.push(component.to_owned()),
        }
    }
    (kept, skipped)
}

/// Describe production's admissions for comparison.
pub(super) fn production(
    host: HostFamily,
    raw: Option<&str>,
) -> (Vec<String>, Vec<(usize, SkipReason)>) {
    let environment = TrustedEnvironment::new(host, raw.map(OsString::from), None);
    let path = SearchPath::admit(&environment);
    (
        path.kept()
            .iter()
            .map(|directory| directory.as_str().to_owned())
            .collect(),
        path.skipped()
            .iter()
            .map(|(index, reason)| (index.get(), *reason))
            .collect(),
    )
}

proptest! {
    /// Production admission partitions exactly as the oracle scans.
    #[test]
    fn production_admission_matches_the_oracle(
        host in host_strategy(),
        components in components_strategy(),
        present in any::<bool>(),
    ) {
        let raw = present.then(|| components.join(separator(host)));
        prop_assert_eq!(
            production(host, raw.as_deref()),
            oracle(host, raw.as_deref()),
            "host {:?}, raw {:?}",
            host,
            raw
        );
    }
}

/// Fail when a generated sample never reaches a class the property must cover.
#[test]
fn the_generator_reaches_every_reachable_class() {
    let mut runner = TestRunner::deterministic();
    let mut seen = BTreeSet::new();
    let mut saw_kept = false;
    for _ in 0..1_000 {
        let components = components_strategy()
            .new_tree(&mut runner)
            .expect("the component strategy is infallible")
            .current();
        for host in HostFamily::ALL {
            let raw = components.join(separator(host));
            let (kept, skipped) = oracle(host, Some(&raw));
            saw_kept |= !kept.is_empty();
            seen.extend(skipped.into_iter().map(|(_, reason)| reason));
        }
    }
    assert!(saw_kept, "1,000 samples should keep at least one component");
    for reason in [
        SkipReason::Nul,
        SkipReason::Empty,
        SkipReason::Quoted,
        SkipReason::DeviceNamespace,
        SkipReason::NotAbsolute,
    ] {
        assert!(
            seen.contains(&reason),
            "1,000 samples should reach {reason:?}; saw {seen:?}"
        );
    }
}
