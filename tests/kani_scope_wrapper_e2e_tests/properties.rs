//! Reading systemd unit properties, and knowing when a reading is not evidence.
//!
//! This is the layer that talks to `systemctl show`. It exists on its own
//! because the trap it guards is a *reading* trap rather than a policy one:
//! querying a unit that does not exist is not an error, and systemd answers
//! with the defaults for the requested properties — `Result=success` among
//! them. Every read here therefore either proves the manager really holds the
//! value or says it does not.
//!
//! # One query, one observation
//!
//! [`scope_snapshot`] asks for all three state properties in a single query.
//! Three separate queries can straddle an unload: the unit answers
//! `LoadState=loaded`, is collected, and then answers `ActiveState` and
//! `Result` with defaults, so the snapshot would report evidence the manager no
//! longer holds. One query is one observation, so the values always describe
//! the same instant.
//!
//! # Monotonic timestamps
//!
//! [`scope_lifetime`] reads the manager's own activation and inactivation
//! stamps rather than timing the call, because `systemd-run --scope` blocks
//! only until the launcher dies — which for a piped payload happens at the
//! runtime deadline, leaving the stop grace to run after the caller returns.

use std::{collections::HashMap, process::Command, time::Duration};

use anyhow::{Context, Result, ensure};

use super::unit::Unit;

/// A scope's manager-recorded state, read only while the unit is loaded.
///
/// Constructing one requires `LoadState=loaded`; an unloaded unit answers
/// every property query with a default, so a `Result` read from one is
/// fabricated rather than observed.
#[derive(Debug)]
pub(super) struct ScopeSnapshot {
    /// The scope's `ActiveState`.
    pub(super) active: String,
    /// The scope's `Result`, meaningful only because the unit is loaded.
    pub(super) result: String,
}

/// The three properties every state decision needs, in one query.
const SNAPSHOT_PROPERTIES: [&str; 3] = ["LoadState", "ActiveState", "Result"];

/// Read one systemd property for a scope.
///
/// The unit name is passed with its `.scope` suffix because a bare name is
/// resolved as a service and would never match.
pub(super) fn scope_property(unit: &Unit, property: &str) -> Result<String> {
    let output = Command::new("systemctl")
        .args(["--user", "show", "-P", property, &unit.scope_name()])
        .output()
        .with_context(|| format!("read {property} for {}", unit.scope_name()))?;
    ensure!(
        output.status.success(),
        "systemctl show {property} {} failed: {}",
        unit.scope_name(),
        String::from_utf8_lossy(&output.stderr)
    );
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned())
}

/// Read several properties in one query, keyed by property name.
///
/// The named form is used rather than `-P` because `-P` prints bare values
/// with no keys to attach them to.
pub(super) fn scope_properties(
    unit: &Unit,
    properties: &[&str],
) -> Result<HashMap<String, String>> {
    let mut command = Command::new("systemctl");
    command.args(["--user", "show", &unit.scope_name()]);
    for property in properties {
        command.arg("-p").arg(property);
    }
    let output = command
        .output()
        .with_context(|| format!("read {} for {}", properties.join(", "), unit.scope_name()))?;
    ensure!(
        output.status.success(),
        "systemctl show {} failed: {}",
        unit.scope_name(),
        String::from_utf8_lossy(&output.stderr)
    );
    Ok(parse_properties(&String::from_utf8_lossy(&output.stdout)))
}

/// Split `Name=value` lines into a map.
///
/// Only the first `=` separates a name from its value, because a value may
/// itself contain one.
fn parse_properties(text: &str) -> HashMap<String, String> {
    text.lines()
        .filter_map(|line| line.split_once('='))
        .map(|(name, value)| (name.to_owned(), value.trim().to_owned()))
        .collect()
}

/// Read the scope's state, or `None` when the manager says it is not loaded.
///
/// `None` is the honest answer for a unit that has been unloaded: its `Result`
/// is unavailable, not `success`. Only an explicit `LoadState` that is *not*
/// `loaded` earns that answer, and only from a complete response. A response
/// that omits `LoadState`, or that reports `loaded` while omitting a property a
/// loaded unit owes, is an unreadable answer: reporting it as absence would let
/// settlement and teardown call an unobserved unit clean.
pub(super) fn scope_snapshot(unit: &Unit) -> Result<Option<ScopeSnapshot>> {
    let properties = scope_properties(unit, &SNAPSHOT_PROPERTIES)?;
    snapshot_from(&properties, unit)
}

/// Decide what a property response means, without querying the manager.
///
/// Split out so the loaded / unloaded / unreadable decisions can be tested
/// without a live unit. Only the two settled `LoadState` answers are read:
/// `loaded` describes a unit the manager holds, and `not-found` is its explicit
/// "this unit does not exist". Any other value — an empty string, `error`,
/// `bad-setting`, `masked`, or a property the response omitted — is an
/// unreadable answer, not proof of absence. Treating those as absence would let
/// settlement and teardown report success for a unit nobody observed.
fn snapshot_from(
    properties: &HashMap<String, String>,
    unit: &Unit,
) -> Result<Option<ScopeSnapshot>> {
    match required_property(properties, unit, "LoadState")?.as_str() {
        "loaded" => Ok(Some(ScopeSnapshot {
            active: required_property(properties, unit, "ActiveState")?,
            result: required_property(properties, unit, "Result")?,
        })),
        "not-found" => Ok(None),
        other => anyhow::bail!(
            "{} reports LoadState={other:?}, which is neither `loaded` nor `not-found`; \
             the manager's answer is unreadable rather than proof of absence",
            unit.scope_name()
        ),
    }
}

/// Take one property a loaded unit owes, failing when it is missing.
///
/// A loaded unit always reports all three, so an absent one means the output
/// was not understood. Defaulting it would fabricate evidence, which is the
/// failure mode [`scope_snapshot`] exists to prevent.
pub(super) fn required_property(
    properties: &HashMap<String, String>,
    unit: &Unit,
    name: &str,
) -> Result<String> {
    properties.get(name).cloned().with_context(|| {
        format!(
            "systemctl show {} reported LoadState=loaded but no {name}; \
             the properties read were {properties:?}",
            unit.scope_name()
        )
    })
}

/// The scope's own lifetime, from the manager's activation timestamps.
///
/// This is not the time spent waiting. `systemd-run --scope` blocks until the
/// *launcher* dies, which for the piped payload happens at the runtime
/// deadline; the grace period then runs with the caller already returned. A
/// clock started after the caller returns would therefore measure the grace
/// alone — about 3s of a 5s life — and could not tell an additive grace from a
/// nested one, which is the property the timeout scenarios exist to prove.
///
/// The manager records both instants itself, so the interval is the scope's
/// real lifetime. `InactiveEnterTimestampMonotonic` is only set once the unit
/// reaches a terminal state, which is why the caller waits for one first.
pub(super) fn scope_lifetime(unit: &Unit) -> Result<Duration> {
    let properties = scope_properties(
        unit,
        &[
            "ActiveEnterTimestampMonotonic",
            "InactiveEnterTimestampMonotonic",
        ],
    )?;
    let activated = monotonic_micros(&properties, unit, "ActiveEnterTimestampMonotonic")?;
    let deactivated = monotonic_micros(&properties, unit, "InactiveEnterTimestampMonotonic")?;
    Ok(Duration::from_micros(deactivated.saturating_sub(activated)))
}

/// Read one monotonic timestamp property, in microseconds since boot.
///
/// systemd reports these in microseconds and writes `0` (or an empty value)
/// when the instant has not happened, which for the inactivation stamp means
/// the unit has not stopped. Both cases fail here rather than yielding a
/// lifetime of zero.
///
/// The zero check is on the *parsed* value rather than on the text: a stem of
/// `00` or `000` parses to zero just as `0` does, and accepting it would report
/// an instant that never happened as the moment the unit stopped.
fn monotonic_micros(properties: &HashMap<String, String>, unit: &Unit, name: &str) -> Result<u64> {
    let raw = required_property(properties, unit, name)?;
    let micros = raw.parse::<u64>().with_context(|| {
        format!(
            "{} reports a non-numeric {name}: {raw:?}",
            unit.scope_name()
        )
    })?;
    ensure!(
        micros != 0,
        "{} reports {name}={raw:?}, so its lifetime is not yet known",
        unit.scope_name()
    );
    Ok(micros)
}

#[cfg(test)]
mod tests {
    //! Parsing rules that decide what a property read means.
    //!
    //! These are the pure decisions behind a manager reading, exercised
    //! without a manager: how a `Name=value` block is split, and which
    //! timestamp values are refusals rather than instants.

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
}
