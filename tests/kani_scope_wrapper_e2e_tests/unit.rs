//! The transient unit one scenario owns, as a value rather than a bare string.
//!
//! A unit name is not free text: it is written into a `systemd-run --unit`
//! argument, a `<name>.scope` property query, a `journalctl -u` selector and a
//! `/tmp/<name>.out` capture path, and every one of those has to agree. Passing
//! it as `&str` alongside other `&str` parameters makes a transposition a
//! silent bug — the scope would write one file and the assertion would read
//! another — and it makes "which string is this?" unanswerable at each call
//! site. [`Unit`] names the concept once and derives the rest.
//!
//! # Naming
//!
//! A generated name carries the process id, a start stamp fixed once per test
//! process, and a process-wide counter. Nextest runs each test in its own
//! process, so the process id alone already separates concurrent tests; the
//! stamp and the counter also separate successive runs that happen to reuse a
//! pid, which is what left same-named units behind when cleanup was skipped.
//! The stamp is fixed at first use rather than read per call so a name is
//! reproducible within one run.

use std::{
    fmt,
    sync::{
        OnceLock,
        atomic::{AtomicU64, Ordering},
    },
    time::{SystemTime, UNIX_EPOCH},
};

/// The shared prefix of every unit this suite creates.
const UNIT_PREFIX: &str = "netsuke-kani-wrapper";

/// The directory the payloads write their captures into.
pub(super) const CAPTURE_DIR: &str = "/tmp";

/// The transient unit one scenario owns, without the `.scope` suffix.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct Unit(String);

impl Unit {
    /// Derive a unique unit for one scenario.
    ///
    /// See the module documentation for what each component of the name keeps
    /// apart.
    pub(super) fn for_scenario(scenario: &str) -> Self {
        static START_STAMP: OnceLock<String> = OnceLock::new();
        static SEQUENCE: AtomicU64 = AtomicU64::new(0);

        let stamp = START_STAMP.get_or_init(|| {
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_or(0, |elapsed| elapsed.as_millis())
                .to_string()
        });
        let sequence = SEQUENCE.fetch_add(1, Ordering::Relaxed);
        Self(format!(
            "{UNIT_PREFIX}-{}-{stamp}-{sequence}-{scenario}",
            std::process::id()
        ))
    }

    /// The name as systemd writes it in a unit selector.
    pub(super) fn scope_name(&self) -> String {
        format!("{}.scope", self.0)
    }

    /// The capture file's name within [`CAPTURE_DIR`].
    pub(super) fn capture_name(&self) -> String {
        format!("{}.out", self.0)
    }

    /// The capture file's absolute path.
    pub(super) fn capture_path(&self) -> String {
        format!("{CAPTURE_DIR}/{}", self.capture_name())
    }

    /// The bare name, for the few places that need a `&str`.
    pub(super) fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for Unit {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

#[cfg(test)]
mod tests {
    //! Naming properties that hold without a live user manager.
    //!
    //! A unit name is written into a `systemd-run --unit` argument, a
    //! `<name>.scope` query and a `/tmp/<name>.out` capture path, so the
    //! derived forms must agree with the name they came from. These tests
    //! check the derivation and the uniqueness the suite relies on.

    use std::collections::HashSet;

    use anyhow::{Result, ensure};

    use super::Unit;

    /// Distinct scenarios never share a unit name.
    ///
    /// The whole design rests on this: a shared name makes `systemd-run`
    /// refuse the second launch, and one run's capture is then attributed to
    /// another. The counter separates calls within a process, and the process
    /// id separates processes.
    #[test]
    fn distinct_scenarios_get_distinct_names() -> Result<()> {
        let names: Vec<String> = (0..16)
            .map(|index| Unit::for_scenario(&format!("scenario-{index}")))
            .map(|unit| unit.as_str().to_owned())
            .collect();
        let unique: HashSet<&String> = names.iter().collect();
        ensure!(
            unique.len() == names.len(),
            "unit names must be unique, got {} names with {} distinct values: {names:?}",
            names.len(),
            unique.len()
        );
        Ok(())
    }

    /// The selector and capture name are derived from the same base name.
    #[test]
    fn the_derived_forms_share_the_base_name() -> Result<()> {
        let unit = Unit::for_scenario("derivation");
        let base = unit.as_str();
        ensure!(
            unit.scope_name() == format!("{base}.scope"),
            "the selector must be the base name with `.scope`, got {}",
            unit.scope_name()
        );
        ensure!(
            unit.capture_name() == format!("{base}.out"),
            "the capture name must be the base name with `.out`, got {}",
            unit.capture_name()
        );
        ensure!(
            unit.capture_path() == format!("/tmp/{base}.out"),
            "the capture path must be the capture name under /tmp, got {}",
            unit.capture_path()
        );
        Ok(())
    }

    /// Every generated name is a valid unescaped systemd unit name.
    ///
    /// `systemd-run` escapes an invalid name and warns, which would silently
    /// change the selector the assertions query. The scenario names this
    /// suite uses are lower-case with hyphens, and the generated parts are
    /// digits, so the whole name must already be valid.
    #[test]
    fn generated_names_need_no_escaping() -> Result<()> {
        let unit = Unit::for_scenario("escaping");
        let valid = unit
            .as_str()
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || ":-_.\\".contains(character));
        ensure!(
            valid,
            "a generated unit name must not need systemd escaping, got {unit}"
        );
        Ok(())
    }
}
