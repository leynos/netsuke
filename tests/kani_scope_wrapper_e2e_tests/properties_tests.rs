//! Tests for the property-reading rules in [`super::properties`].
//!
//! These cover the pure decisions behind a manager reading: how a
//! `Name=value` block is split, which timestamp values are refusals rather
//! than instants, and what a `LoadState` answer means. They need no manager,
//! so they run on every host.

use std::collections::HashMap;

use anyhow::{Result, ensure};
use proptest::prelude::*;

use super::Unit;
use super::{monotonic_micros, parse_properties};

/// Only the first `=` separates a name from its value.
#[test]
fn a_value_may_contain_an_equals_sign() -> Result<()> {
    let parsed = parse_properties("ExecStart=/bin/bash -c a=b\nResult=timeout\n");
    ensure!(
        parsed.get("ExecStart").map(String::as_str) == Some("/bin/bash -c a=b"),
        "a value containing `=` must survive the split, got {:?}",
        parsed.get("ExecStart")
    );
    ensure!(
        parsed.get("Result").map(String::as_str) == Some("timeout"),
        "a plain value must be trimmed and kept, got {:?}",
        parsed.get("Result")
    );
    Ok(())
}

/// A line without `=` is not a property and is ignored.
#[test]
fn a_line_without_a_separator_is_ignored() -> Result<()> {
    let parsed = parse_properties("noise\nResult=success\n");
    ensure!(
        parsed.len() == 1 && parsed.contains_key("Result"),
        "only `Name=value` lines are properties, got {parsed:?}"
    );
    Ok(())
}

/// An unreached timestamp is refused rather than read as an instant.
#[test]
fn an_unset_timestamp_is_an_error() -> Result<()> {
    let unit = Unit::for_scenario("timestamp");
    for raw in ["", "0"] {
        let mut properties = HashMap::new();
        properties.insert("InactiveEnterTimestampMonotonic".to_owned(), raw.to_owned());
        ensure!(
            monotonic_micros(&properties, &unit, "InactiveEnterTimestampMonotonic").is_err(),
            "a {raw:?} timestamp must be refused, not read as micros since boot"
        );
    }
    Ok(())
}

/// A numeric timestamp is returned as its microsecond value.
#[test]
fn a_set_timestamp_is_read() -> Result<()> {
    let unit = Unit::for_scenario("timestamp-set");
    let mut properties = HashMap::new();
    properties.insert(
        "ActiveEnterTimestampMonotonic".to_owned(),
        "12345".to_owned(),
    );
    let micros = monotonic_micros(&properties, &unit, "ActiveEnterTimestampMonotonic")?;
    ensure!(
        micros == 12_345,
        "the timestamp must be read as micros, got {micros}"
    );
    Ok(())
}

proptest! {
    // The property is a total function of two short strings, so a small corpus
    // already spans the interesting shapes: separators inside values, blank
    // lines, and values with surrounding whitespace.
    //
    // The regressions file is named explicitly: the default
    // `SourceParallel` policy looks for a `lib.rs` or `main.rs` beside the
    // source, which an integration-test module does not have, so a shrunk
    // counterexample would be reported and then lost.
    #![proptest_config(proptest::prelude::ProptestConfig {
        cases: 64,
        failure_persistence: Some(Box::new(
            proptest::test_runner::FileFailurePersistence::Direct(
                "tests/kani_scope_wrapper_e2e_tests.proptest-regressions",
            ),
        )),
        ..proptest::prelude::ProptestConfig::default()
    })]

    /// Every `Name=value` line round-trips, and a key never gains a suffix.
    ///
    /// The last occurrence of a repeated key wins, which is what the map
    /// semantics decide; the property that matters is that the *first* `=`
    /// splits the line, so a value containing `=` keeps it.
    #[test]
    fn property_lines_round_trip(
        key in "[A-Za-z][A-Za-z0-9_.-]{0,15}",
        value in "[A-Za-z0-9_./=: -]{0,24}",
    ) {
        let text = format!("{key}={value}\n");
        let parsed = parse_properties(&text);
        let expected = value.trim().to_owned();
        prop_assert_eq!(
            parsed.get(&key).map(String::as_str),
            Some(expected.as_str()),
            "the first `=` must split {:?}",
            text
        );
    }

    /// A refused timestamp is never silently reported as an instant.
    ///
    /// Any value that is not a positive integer must be an error: reading it
    /// as zero micros would make a scope that never stopped look like one that
    /// lived no time at all.
    #[test]
    fn non_positive_timestamps_are_refused(raw in "[^0-9]{0,8}|0+") {
        let unit = Unit::for_scenario("proptest-timestamp");
        let mut properties = HashMap::new();
        properties.insert("ActiveEnterTimestampMonotonic".to_owned(), raw.clone());
        prop_assert!(
            monotonic_micros(&properties, &unit, "ActiveEnterTimestampMonotonic").is_err(),
            "a {:?} timestamp must be refused",
            raw
        );
    }
}

/// Build a `systemctl show` response from the properties that matter here.
fn response(
    load: Option<&str>,
    active: Option<&str>,
    result: Option<&str>,
) -> HashMap<String, String> {
    let mut properties = HashMap::new();
    for (name, reported) in [
        ("LoadState", load),
        ("ActiveState", active),
        ("Result", result),
    ] {
        if let Some(text) = reported {
            properties.insert(name.to_owned(), text.to_owned());
        }
    }
    properties
}

/// `LoadState` alone decides loaded, unloaded, or unreadable.
///
/// `loaded` yields the state, `not-found` is the manager's explicit "this
/// unit does not exist", and anything else — including an empty value or a
/// state this suite never creates — is an unreadable answer rather than
/// proof of absence.
#[test]
fn load_state_decides_loaded_unloaded_or_unreadable() -> Result<()> {
    let unit = Unit::for_scenario("snapshot-load-state");
    let loaded = super::snapshot_from(
        &response(Some("loaded"), Some("failed"), Some("timeout")),
        &unit,
    )?
    .ok_or_else(|| anyhow::anyhow!("a loaded unit must yield a snapshot"))?;
    ensure!(
        loaded.active == "failed" && loaded.result == "timeout",
        "the snapshot must carry the reported state, got {loaded:?}"
    );
    ensure!(
        super::snapshot_from(&response(Some("not-found"), None, None), &unit)?.is_none(),
        "an explicit not-found LoadState is the only absence"
    );
    for unexpected in [
        None,
        Some(""),
        Some("error"),
        Some("bad-setting"),
        Some("masked"),
    ] {
        ensure!(
            super::snapshot_from(
                &response(unexpected, Some("inactive"), Some("success")),
                &unit
            )
            .is_err(),
            "LoadState={unexpected:?} must be unreadable, not proof of absence"
        );
    }
    Ok(())
}

/// A loaded unit that omits a property it owes is unreadable.
#[test]
fn a_loaded_but_incomplete_response_is_an_error() -> Result<()> {
    let unit = Unit::for_scenario("snapshot-loaded-incomplete");
    ensure!(
        super::snapshot_from(&response(Some("loaded"), Some("active"), None), &unit).is_err(),
        "a loaded unit must report Result as well as ActiveState"
    );
    Ok(())
}
