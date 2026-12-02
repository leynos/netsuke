//! What the user manager recorded, read without disturbing it.
//!
//! This module decides *what a reading means*: whether a unit is busy, whether
//! it has settled, and when to stop waiting. The readings themselves, and the
//! rules that keep an unloaded unit's defaults from being mistaken for
//! evidence, live in [`super::properties`] and are re-exported here so a
//! caller has one path to the manager's state.
//!
//! Nothing here stops, resets or reconfigures a unit: teardown lives in
//! [`super::guard`] and always names the one unit it owns. Reading the durable
//! evidence that outlives a unit has its own modules — [`super::capture`] for
//! the `/tmp` output and [`super::journal`] for the journal — so this module
//! holds only the state decisions.
//!
//! # Why a snapshot is an `Option`
//!
//! Querying a unit that does not exist is not an error. systemd answers with
//! the defaults for the requested properties, `Result=success` among them, and
//! `LoadState=not-found` is the only tell. [`scope_snapshot`] therefore
//! requires `LoadState=loaded` before it reports a `Result` at all, so a
//! collected unit yields `None` rather than fabricated evidence.

use std::{
    thread,
    time::{Duration, Instant},
};

use anyhow::{Result, ensure};

use super::{properties::ScopeSnapshot, unit::Unit};

pub(super) use super::properties::{scope_lifetime, scope_property, scope_snapshot};

/// How long to wait for a scope to leave its active states.
///
/// A generous ceiling: it only ever elapses when the wrapper is broken, and
/// the scenarios it guards are bounded by `RUNTIME_CAP + STOP_GRACE`.
pub(super) const TERMINAL_CEILING: Duration = Duration::from_secs(45);

/// The interval between property reads while polling.
const POLL_INTERVAL: Duration = Duration::from_millis(100);

/// Whether an `ActiveState` means the unit has not finished yet.
///
/// `deactivating` is the one that matters: the stop job is still running and
/// the grace period has not yet elapsed, so treating it as terminal would
/// measure the deadline and call it the bound.
pub(super) fn is_busy(active: &str) -> bool {
    matches!(
        active,
        "active" | "activating" | "deactivating" | "reloading" | "refreshing"
    )
}

/// Poll a scope until it is no longer active, returning its lifetime.
///
/// Only `failed` and `inactive` end the wait. A unit that unloads while still
/// busy is an error rather than a terminal state: the scenarios that call this
/// retain their unit precisely so its `Result` can be read, so an unloaded
/// unit means the evidence the caller needs is gone.
pub(super) fn wait_for_terminal(unit: &Unit) -> Result<Duration> {
    let started = Instant::now();
    loop {
        // The snapshot is atomic and already requires `LoadState=loaded`. An
        // `ActiveState` read on its own would answer `inactive` for an unloaded
        // unit, so an unexpected collection would be reported as a clean stop
        // instead of as the lost evidence it is.
        let Some(snapshot) = scope_snapshot(unit)? else {
            anyhow::bail!(
                "{unit}.scope was unloaded before reaching a terminal state, so the \
                 timeout evidence this scenario retains is no longer readable"
            );
        };
        if matches!(snapshot.active.as_str(), "failed" | "inactive") {
            return scope_lifetime(unit);
        }
        ensure!(
            started.elapsed() < TERMINAL_CEILING,
            "{unit}.scope was still {} after {TERMINAL_CEILING:?}",
            snapshot.active
        );
        thread::sleep(POLL_INTERVAL);
    }
}

/// Poll one property of a scope until `settled` accepts its value.
///
/// The callers differ only in the property and the state they wait for, so
/// they share one loop: the ceiling, the poll interval and the failure shape
/// are the same, and a second copy would be a second place for them to drift.
fn poll_until(
    unit: &Unit,
    property: &str,
    settled: impl Fn(&str) -> bool,
    expected: &str,
) -> Result<()> {
    let started = Instant::now();
    loop {
        let value = scope_property(unit, property)?;
        if settled(&value) {
            return Ok(());
        }
        ensure!(
            started.elapsed() < TERMINAL_CEILING,
            "{} reported {property}={value:?} after {TERMINAL_CEILING:?}, waiting for {expected}",
            unit.scope_name()
        );
        thread::sleep(POLL_INTERVAL);
    }
}

/// Poll until the unit is no longer loaded.
///
/// A unit unloads asynchronously after it stops, so "not found" is the only
/// answer that proves collection happened; a single read taken the moment the
/// caller returned can legitimately still see `loaded` and `inactive`. The
/// wait is on `LoadState` rather than `ActiveState` because an unloaded unit
/// answers the latter with the default `inactive`, which is indistinguishable
/// from a clean stop.
pub(super) fn wait_until_unloaded(unit: &Unit) -> Result<()> {
    // Only `not-found` proves the manager no longer holds the unit. A value
    // such as `error` or `bad-setting` is a unit that exists in some other
    // state, so accepting "anything but loaded" would call it collected.
    poll_until(unit, "LoadState", |load| load == "not-found", "collection")
}

/// Poll until the unit is active, so a scenario can act on a running scope.
pub(super) fn wait_until_active(unit: &Unit) -> Result<()> {
    poll_until(
        unit,
        "ActiveState",
        |state| state == "active",
        "an active scope",
    )
}

/// Poll until the unit reaches a terminal state, returning what the manager held.
///
/// `systemd-run --scope` returns when the launcher dies rather than when the
/// unit stops, so a scope that was stopped correctly can still be
/// `deactivating` at that instant. A scenario that asks whether the manager
/// left anything behind is asking about the settled state, so it has to wait
/// for one. `None` means the unit unloaded before it could be observed, which
/// is settled too: a terminal unit holds no processes.
pub(super) fn wait_until_terminal(unit: &Unit) -> Result<Option<ScopeSnapshot>> {
    let started = Instant::now();
    loop {
        // An unloaded unit answers every query with defaults, so its absence
        // is the answer rather than a reading to interpret.
        let Some(snapshot) = scope_snapshot(unit)? else {
            return Ok(None);
        };
        if !is_busy(&snapshot.active) {
            return Ok(Some(snapshot));
        }
        ensure!(
            started.elapsed() < TERMINAL_CEILING,
            "{} was still {} after {TERMINAL_CEILING:?}",
            unit.scope_name(),
            snapshot.active
        );
        thread::sleep(POLL_INTERVAL);
    }
}
/// Assert one scenario's own unit is not left failed, naming what it recorded.
///
/// The unit is named exactly, not matched by a prefix. Every test in one binary
/// shares a process id, and `cargo nextest` runs each test in its own process
/// but a same-binary run under libtest does not: a prefix query would then see
/// a sibling scenario's retained failure and blame this one for it. Naming the
/// unit keeps the claim attached to the work that actually owns it.
///
/// `context` states what the scenario promised, so a failure reads as the claim
/// that was contradicted rather than as a bare state dump.
pub(super) fn ensure_own_unit_settled(unit: &Unit, context: &str) -> Result<()> {
    let Some(state) = scope_snapshot(unit)? else {
        return Ok(());
    };
    ensure!(
        state.active != "failed" && !is_busy(&state.active),
        "{context}, but {} is still {} with Result={}",
        unit.scope_name(),
        state.active,
        state.result
    );
    Ok(())
}
