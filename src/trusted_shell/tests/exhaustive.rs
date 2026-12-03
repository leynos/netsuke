//! Enumerate every admission sequence up to length five over a small alphabet.
//!
//! The property suite samples generated sequences; this suite runs the shipped
//! traversal over every sequence of length zero to five drawn from an alphabet
//! that includes two admissible forms and the inadmissible forms both host
//! families can distinguish. The oracle is the independent scan the property
//! suite uses, so a rule that production drops, adds, or reorders fails a named
//! sequence.

use super::admission_property_tests::{oracle, production};
use crate::shell_selection::HostFamily;
use crate::trusted_shell::search_path::SkipReason;

/// Components that reach every admission rule on both host families.
const ALPHABET: [&str; 10] = [
    "/a",
    "/b",
    "",
    "rel",
    "~/.dotnet/tools",
    "C:\\x",
    "\\rooted",
    "\\\\server\\share",
    "C:/a",
    "\\\\?\\C:\\a",
];

/// The longest sequence enumerated.
const MAX_LENGTH: usize = 5;

/// Visit every sequence over `ALPHABET` of length up to `MAX_LENGTH`.
fn for_each_sequence(mut visit: impl FnMut(&[&'static str])) {
    let base = ALPHABET.len();
    for length in 0..=MAX_LENGTH {
        let exponent = u32::try_from(length).expect("the enumeration length fits in u32");
        for mut code in 0..base.pow(exponent) {
            let mut sequence = Vec::with_capacity(length);
            for _ in 0..length {
                let index = code.rem_euclid(base);
                let component = ALPHABET
                    .get(index)
                    .copied()
                    .expect("the index is below the alphabet length");
                sequence.push(component);
                code = code.div_euclid(base);
            }
            visit(&sequence);
        }
    }
}

/// Production admission partitions exactly as the oracle scans, for both hosts.
#[test]
fn every_sequence_matches_the_oracle() {
    let mut checked = 0_u64;
    for_each_sequence(|sequence| {
        for host in HostFamily::ALL {
            let separator = match host {
                HostFamily::UnixLike => ":",
                HostFamily::Windows => ";",
            };
            let raw = sequence.join(separator);
            assert_eq!(
                production(host, Some(&raw)),
                oracle(host, Some(&raw)),
                "host {host:?}, sequence {sequence:?}"
            );
            checked += 1;
        }
    });
    assert!(
        checked > 200_000,
        "the enumeration should cover over 200,000 cases, covered {checked}"
    );
}

/// The alphabet reaches the skip kinds the enumeration can exercise directly.
#[test]
fn the_alphabet_reaches_the_inadmissible_kinds() {
    let reachable = |reason: SkipReason| {
        ALPHABET.iter().any(|component| {
            oracle(HostFamily::Windows, Some(component))
                .1
                .iter()
                .any(|(_, found)| *found == reason)
        })
    };
    for reason in [
        SkipReason::Empty,
        SkipReason::NotAbsolute,
        SkipReason::DeviceNamespace,
    ] {
        assert!(reachable(reason), "the alphabet should reach {reason:?}");
    }
}
