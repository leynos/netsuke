//! Ownership of one scenario's transient unit and its teardown.
//!
//! A scenario that calls `reset_failed` only on its normal path is one failed
//! assertion away from leaving a failed unit behind: an early `?` return or a
//! panic skips every trailing statement. On a host that has accumulated those,
//! `systemctl --user is-system-running` reports `degraded`, and the failed
//! units persist until someone resets them by hand.
//!
//! [`ScopeGuard`] closes that gap. The guard is created before the scope is
//! launched, so it exists on every path the body can take, and [`Drop`] is the
//! one teardown path a panic cannot bypass. The two paths are not
//! interchangeable, and the split mirrors `AppliedPatch` in
//! `tests/kani_mutation_evidence_tests/applied_patch.rs`:
//!
//! - [`ScopeGuard::finish`] makes a failed teardown a test failure, so a run
//!   cannot report success with its unit still failed.
//! - [`Drop`] reports a teardown failure instead of raising it, because a
//!   panic is already unwinding and replacing its message would hide the
//!   defect that caused it.
//!
//! # What teardown may touch
//!
//! Exactly one unit, always by its exact name, and only when the manager says
//! it exists. A wildcard is used for read-only queries and never for `stop` or
//! `reset-failed`: the units a glob would match belong to other runs, and a
//! blanket reset would hide the very accumulation this suite exists to detect.
//!
//! Teardown reads `LoadState` first and leaves an unloaded unit alone —
//! `reset-failed` on a unit that is not loaded fails with "Unit ... not
//! loaded", so calling it unconditionally would turn a clean run into a
//! failure. A unit that is still active is stopped first, which is bounded by
//! the scope's own `TimeoutStopSec`; the wait that follows is bounded by
//! [`SETTLE_CEILING`].

use std::{
    process::Command,
    thread,
    time::{Duration, Instant},
};

use anyhow::{Context, Result, ensure};

use super::{
    capture::remove_capture,
    harness::STOP_GRACE,
    manager::{is_busy, scope_snapshot},
    properties::ScopeSnapshot,
    unit::Unit,
};

/// A `systemctl --user` verb the guard applies to the one unit it owns.
#[derive(Clone, Copy)]
enum Verb {
    /// Stop a scope that is still running.
    Stop,
    /// Clear a failed state.
    ResetFailed,
}

impl Verb {
    /// The word `systemctl` expects.
    fn as_str(self) -> &'static str {
        match self {
            Self::Stop => "stop",
            Self::ResetFailed => "reset-failed",
        }
    }
}

/// How long teardown waits for a stopped unit to reach a settled state.
///
/// A stop is bounded by the scope's `TimeoutStopSec`, so this adds one grace
/// period of slack for the manager's own bookkeeping.
const SETTLE_CEILING: Duration = Duration::from_secs(4 * STOP_GRACE.as_secs());

/// The interval between property reads while waiting for a settled state.
const POLL_INTERVAL: Duration = Duration::from_millis(100);

/// How a guard reaches the manager to tear its unit down.
///
/// The production path is [`teardown_unit`]. The function is injectable so a
/// test can make teardown fail once and prove that [`ScopeGuard::finish`]
/// leaves the guard armed for the [`Drop`] fallback, which a live manager
/// cannot be asked to produce on demand.
type Teardown = Box<dyn Fn(&Unit) -> Result<()>>;

/// One scenario's unit, torn down on every exit path.
pub(super) struct ScopeGuard {
    /// The exact unit this guard owns.
    unit: Unit,
    /// True while teardown is still owed.
    ///
    /// Cleared by [`Self::finish`] and by the logging-only path so the `Drop`
    /// fallback does not run a second teardown, which would report a spurious
    /// error on every successful scenario.
    armed: bool,
    /// The teardown this guard applies, real unless a test injects one.
    teardown: Teardown,
}

impl ScopeGuard {
    /// Take ownership of `unit`, which must not be launched before this runs.
    pub(super) fn named(unit: Unit) -> Self {
        Self {
            unit,
            armed: true,
            teardown: Box::new(teardown_unit),
        }
    }

    /// Build a guard whose teardown the caller supplies.
    ///
    /// Only the guard's own tests use this, to inject a teardown failure.
    #[cfg(test)]
    pub(super) fn with_teardown<F>(unit: Unit, teardown: F) -> Self
    where
        F: Fn(&Unit) -> Result<()> + 'static,
    {
        Self {
            unit,
            armed: true,
            teardown: Box::new(teardown),
        }
    }

    /// The unit this guard owns.
    pub(super) fn unit(&self) -> &Unit {
        &self.unit
    }

    /// The capture path the payload writes, derived from the owned unit.
    pub(super) fn capture_path(&self) -> String {
        self.unit.capture_path()
    }

    /// Tear the unit down, propagating a teardown or cleanup failure.
    ///
    /// A failed teardown keeps the capture: the capture is the evidence a
    /// developer needs to explain why the unit would not settle, and deleting
    /// it would discard the only artefact that outlived the failure.
    pub(super) fn finish(mut self) -> Result<()> {
        let outcome = self.teardown();
        // Keep the guard armed while the teardown this call reports is failing:
        // `Drop` is the only remaining fallback, and it must not be disarmed by
        // the very failure it exists to cover.
        if outcome.is_ok() {
            self.armed = false;
        }
        outcome?;
        remove_capture(&self.unit)
    }

    /// Apply the guard's teardown to the unit it owns.
    fn teardown(&self) -> Result<()> {
        (self.teardown)(&self.unit)
    }

    /// Run teardown without raising, for the panic path.
    fn teardown_logging_only(&mut self) {
        if !self.armed {
            return;
        }
        if let Err(err) = self.teardown() {
            tracing::error!(
                unit = %self.unit,
                %err,
                "failed to tear down a test scope; it may need `systemctl --user reset-failed` by hand"
            );
        }
        self.armed = false;
    }
}

impl Drop for ScopeGuard {
    fn drop(&mut self) {
        self.teardown_logging_only();
    }
}

/// Stop and reset `unit` in the user manager, then wait for it to settle.
///
/// Nothing is attempted against a unit that is not loaded. A stop is only
/// issued for a unit the manager says is still running, and a reset only for
/// one it says is failed: an `inactive` unit has no failure to clear, and the
/// manager unloads it on its own schedule.
fn teardown_unit(unit: &Unit) -> Result<()> {
    let Some(snapshot) = scope_snapshot(unit)? else {
        return Ok(());
    };
    if is_busy(&snapshot.active) {
        systemctl_verb(Verb::Stop, unit)?;
    }
    // The stop under `--collect` may already have unloaded the unit, and a
    // stop issued against a failed unit can change its state, so the decision
    // to reset is taken from a fresh read rather than the first.
    match scope_snapshot(unit)? {
        Some(state) if state.active == "failed" => {
            systemctl_verb(Verb::ResetFailed, unit)?;
        }
        _ => {}
    }
    wait_until_settled(unit)
}

/// Run `body` with a freshly named unit, tearing the unit down afterwards.
///
/// The closure receives the guard rather than a bare name so a scenario cannot
/// launch a unit the guard does not own. On a body error the teardown is still
/// attempted, the capture is kept, and the body's own error is returned with
/// the capture path attached: a cleanup failure must never replace the defect
/// that caused the failure.
pub(super) fn with_scope<F>(scenario: &str, body: F) -> Result<()>
where
    F: FnOnce(&ScopeGuard) -> Result<()>,
{
    with_unit(Unit::for_scenario(scenario), body)
}

/// Run `body` with a caller-chosen unit name, tearing the unit down afterwards.
///
/// This exists for the scenario that proves a name can be reused: a second
/// launch under the same name only succeeds if the first teardown really
/// unloaded the unit.
pub(super) fn with_unit<F>(unit: Unit, body: F) -> Result<()>
where
    F: FnOnce(&ScopeGuard) -> Result<()>,
{
    let guard = ScopeGuard::named(unit);
    match body(&guard) {
        Ok(()) => guard.finish(),
        Err(error) => {
            let capture = guard.capture_path();
            drop(guard);
            Err(error.context(format!("capture retained at {capture}")))
        }
    }
}

/// Run one `systemctl --user` verb against the owned unit, by exact name.
///
/// `stop` waits for the stop job, which the scope's own `TimeoutStopSec`
/// bounds, so this cannot outlast the grace period by much.
///
/// A unit can unload between the state read that decided to act and the
/// command that acts: collection is asynchronous, and a scope that finishes in
/// that window is gone. systemd reports that as `Unit ... not loaded`, and it
/// is success here rather than failure — the state the caller wanted is the
/// state the manager reached on its own. Every other refusal is an error, so a
/// genuinely refused stop or reset still fails the scenario.
fn systemctl_verb(verb: Verb, unit: &Unit) -> Result<()> {
    let word = verb.as_str();
    let name = unit.scope_name();
    let output = Command::new("systemctl")
        .args(["--user", word, &name])
        .output()
        .with_context(|| format!("run systemctl --user {word} {name}"))?;
    if output.status.success() {
        return Ok(());
    }
    let stderr = String::from_utf8_lossy(&output.stderr);
    ensure!(
        stderr.contains("not loaded"),
        "systemctl --user {word} {name} failed: {}",
        stderr.trim()
    );
    Ok(())
}

/// Wait until the owned unit is neither busy nor failed.
///
/// An unloaded unit is settled. A loaded unit that is `inactive` is settled
/// too: it holds no failure and the manager may unload it whenever it likes,
/// so waiting for the unload itself would be waiting on garbage collection.
fn wait_until_settled(unit: &Unit) -> Result<()> {
    let started = Instant::now();
    loop {
        if let Some(reason) = unsettled_reason(scope_snapshot(unit)?.as_ref()) {
            ensure!(
                started.elapsed() < SETTLE_CEILING,
                "{} did not settle within {SETTLE_CEILING:?} after teardown: {reason}",
                unit.scope_name()
            );
            thread::sleep(POLL_INTERVAL);
            continue;
        }
        return Ok(());
    }
}

/// Why a snapshot is not settled, or `None` when there is nothing left to do.
///
/// An unloaded unit and an `inactive` one both report settled, so the arms that
/// answer `None` are merged rather than left to look like distinct cases.
fn unsettled_reason(snapshot: Option<&ScopeSnapshot>) -> Option<String> {
    let state = snapshot?;
    if state.active == "failed" {
        Some(format!("it is still failed with Result={}", state.result))
    } else if is_busy(&state.active) {
        Some(format!("it is still {}", state.active))
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    //! Guard lifecycle tests that need no live user manager.
    //!
    //! The decisive property is what [`super::ScopeGuard::finish`] leaves
    //! armed when its own teardown fails. A live manager will not fail a
    //! teardown on demand, so the teardown is injected; the assertions are on
    //! the guard's observable behaviour — the error the caller receives and
    //! the number of times teardown ran — rather than on its internals.

    use std::{cell::Cell, rc::Rc};

    use anyhow::{Result, ensure};

    use super::{ScopeGuard, Unit};

    /// Record teardown attempts behind a shared counter the test can read.
    fn counting_attempts() -> (Rc<Cell<u32>>, Rc<Cell<u32>>) {
        let attempts = Rc::new(Cell::new(0_u32));
        (Rc::clone(&attempts), attempts)
    }

    /// A failed teardown is reported, and `Drop` retries it.
    ///
    /// This is the fallback the guard exists for: `finish` reports the
    /// teardown failure, but the unit may still be left behind, so the guard
    /// must stay armed and try once more on the way out. The original error
    /// must survive as the one the caller sees.
    #[test]
    fn finish_keeps_the_guard_armed_when_teardown_fails() -> Result<()> {
        let unit = Unit::for_scenario("injected-teardown-failure");
        let (seen, attempts) = counting_attempts();
        let guard = ScopeGuard::with_teardown(unit, move |_| {
            seen.set(seen.get() + 1);
            anyhow::bail!("injected teardown failure")
        });

        let error = guard
            .finish()
            .expect_err("a failed teardown must be reported to the caller");
        ensure!(
            format!("{error:#}").contains("injected teardown failure"),
            "the teardown failure must reach the caller unchanged, got: {error:#}"
        );
        ensure!(
            attempts.get() == 2,
            "Drop must retry a teardown that failed in finish, got {} attempt(s)",
            attempts.get()
        );
        Ok(())
    }

    /// A successful teardown disarms the guard, so `Drop` stays quiet.
    ///
    /// Without this half, the retry test above could pass with a guard that
    /// tore every unit down twice.
    #[test]
    fn finish_disarms_after_a_successful_teardown() -> Result<()> {
        let unit = Unit::for_scenario("injected-teardown-success");
        let (seen, attempts) = counting_attempts();
        let guard = ScopeGuard::with_teardown(unit, move |_| {
            seen.set(seen.get() + 1);
            Ok(())
        });

        guard.finish()?;
        ensure!(
            attempts.get() == 1,
            "Drop must not repeat a teardown that already succeeded, got {} attempt(s)",
            attempts.get()
        );
        Ok(())
    }
}
