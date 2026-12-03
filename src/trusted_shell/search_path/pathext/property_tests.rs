//! Property tests: the parser equals an independent regular-expression oracle.
//!
//! The oracle reimplements the contract from ADR-0019 with a regular
//! expression and a quadratic first-occurrence scan. It shares no code with
//! production, so a rule that production drops, adds, or reorders disagrees
//! here instead of passing unnoticed. A second property checks the accepted
//! output against the contract's own invariants.

use super::{DEFAULT_PATHEXT, parse_pathext};
use crate::trusted_shell::error::PathExtFault;
use crate::trusted_shell::search_path::EntryIndex;
use proptest::prelude::*;
use proptest::strategy::ValueTree;
use proptest::test_runner::TestRunner;
use regex::Regex;
use std::sync::OnceLock;

/// The raw extension grammar from ADR-0019.
fn grammar() -> &'static Regex {
    static GRAMMAR: OnceLock<Regex> = OnceLock::new();
    GRAMMAR.get_or_init(|| Regex::new(r"^\.?[A-Za-z0-9]+$").expect("the grammar compiles"))
}

/// Report the fault one entry would produce, independently of production.
fn entry_fault(entry: &str, index: usize) -> Option<PathExtFault> {
    let trimmed = entry.trim_matches([' ', '\t']);
    let position = EntryIndex::new(index);
    if trimmed.is_empty() {
        return Some(PathExtFault::EntryBlank { index: position });
    }
    if !grammar().is_match(trimmed) {
        return Some(PathExtFault::EntryMalformed { index: position });
    }
    None
}

/// The contract's result for one raw value, from the text alone.
fn oracle(value: Option<&str>) -> Result<Vec<String>, PathExtFault> {
    let Some(present) = value else {
        return Ok(DEFAULT_PATHEXT.into_iter().map(str::to_owned).collect());
    };
    if present.contains('\0') {
        return Err(PathExtFault::ValueNul);
    }
    if present.is_empty() {
        return Err(PathExtFault::ValueEmpty);
    }
    let mut extensions: Vec<String> = Vec::new();
    for (index, entry) in present.split(';').enumerate() {
        if let Some(fault) = entry_fault(entry, index) {
            return Err(fault);
        }
        let trimmed = entry.trim_matches([' ', '\t']);
        let digits = trimmed.strip_prefix('.').unwrap_or(trimmed);
        let normalized = format!(".{}", digits.to_ascii_lowercase());
        if !extensions.contains(&normalized) {
            extensions.push(normalized);
        }
    }
    Ok(extensions)
}

/// Entries that reach every grammar rule.
const ENTRIES: &[&str] = &[
    ".exe",
    "EXE",
    ".COM",
    " .bat ",
    "\t.cmd\t",
    "",
    "   ",
    ".",
    "..exe",
    ".e.xe",
    "bad entry",
    ".c$m",
    ".é",
    ".a1",
];

/// Draw one raw value: unset, or entries joined by `;` with optional edges.
fn value_strategy() -> impl Strategy<Value = Option<String>> {
    prop::option::of(
        (
            prop::collection::vec(prop::sample::select(ENTRIES), 0..=6),
            any::<bool>(),
            any::<bool>(),
        )
            .prop_map(|(entries, leading, trailing)| {
                let mut value = entries.join(";");
                if leading {
                    value.insert(0, ';');
                }
                if trailing {
                    value.push(';');
                }
                value
            }),
    )
}

proptest! {
    /// Production parses exactly as the oracle does.
    #[test]
    fn production_matches_the_oracle(value in value_strategy()) {
        let parsed = parse_pathext(value.as_deref().map(std::ffi::OsStr::new));
        prop_assert_eq!(parsed, oracle(value.as_deref()), "value {:?}", value);
    }

    /// An accepted list satisfies the contract's own invariants.
    #[test]
    fn accepted_lists_satisfy_the_contract(value in value_strategy()) {
        let Ok(extensions) = parse_pathext(value.as_deref().map(std::ffi::OsStr::new)) else {
            return Ok(());
        };
        prop_assert!(!extensions.is_empty(), "columns are never empty");
        let mut seen: Vec<&String> = Vec::new();
        for extension in &extensions {
            prop_assert!(
                grammar().is_match(extension),
                "{extension:?} should match the grammar"
            );
            prop_assert_eq!(
                extension.to_ascii_lowercase(),
                extension.clone(),
                "entries are lower case"
            );
            prop_assert!(
                !seen.contains(&extension),
                "{extension:?} should appear once"
            );
            seen.push(extension);
        }
    }
}

/// Every ASCII character on its own is classified exactly as the oracle says.
#[test]
fn every_ascii_character_is_classified() {
    for byte in 0u8..=127 {
        let character = char::from(byte);
        let value = character.to_string();
        assert_eq!(
            parse_pathext(Some(std::ffi::OsStr::new(&value))),
            oracle(Some(&value)),
            "the value {value:?} should parse as the oracle says"
        );
    }
}

/// The generator reaches every fault class and an accepted value.
#[test]
fn the_generator_reaches_every_class() {
    let mut runner = TestRunner::deterministic();
    let mut faults = std::collections::BTreeSet::new();
    let mut accepted = false;
    for _ in 0..1_000 {
        let value = value_strategy()
            .new_tree(&mut runner)
            .expect("the value strategy is infallible")
            .current();
        match parse_pathext(value.as_deref().map(std::ffi::OsStr::new)) {
            Ok(_) => accepted = true,
            Err(fault) => {
                faults.insert(match fault {
                    PathExtFault::ValueNotUnicode => "not_unicode",
                    PathExtFault::ValueNul => "nul",
                    PathExtFault::ValueEmpty => "empty",
                    PathExtFault::EntryBlank { .. } => "blank",
                    PathExtFault::EntryMalformed { .. } => "malformed",
                });
            }
        }
    }
    assert!(accepted, "1,000 samples should accept a value");
    for class in ["empty", "blank", "malformed"] {
        assert!(
            faults.contains(class),
            "1,000 samples should reach {class}; reached {faults:?}"
        );
    }
}
