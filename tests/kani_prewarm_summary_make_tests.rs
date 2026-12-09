//! Behavioural tests for the Kani prewarm summary wiring in the Make recipe.
//!
//! `make test-kani-mutations` runs two Nextest invocations. The new contract
//! is about the parent shell around the first one: it must print the observer
//! record after Nextest returns, preserve Nextest's own status, and run the
//! patch sweep only after a successful prewarm.
//!
//! The real Makefile runs in a hermetic `PATH`. A scripted `cargo` stands in
//! for both Nextest invocations and writes the record a real observer would
//! publish, so these tests assert the wiring rather than reimplementing it.
//! They assert Make's status and the phase log, never equality with the fake
//! child's status: Make reports any failed recipe as status 2.

#![cfg(all(unix, target_os = "linux"))]

use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result, ensure};
use camino::{Utf8Path, Utf8PathBuf};
use cap_std::{ambient_authority, fs_utf8::Dir};
use rstest::rstest;
use serde_json::{Value, json};
use test_support::build_tools::{
    MakeInvocation, Sandbox, combined, pinned_mold_version, pinned_toolchain,
};

/// The record the fake Cargo publishes for the prewarm invocation.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
enum RecordMode {
    /// A finished successful run that compiled.
    Success,
    /// A killed run with admission waits and no compilation.
    AdmissionStarved,
    /// The observer wrote nothing.
    Missing,
    /// A running record whose last update is much too old.
    Stale,
    /// A file that is not a valid record.
    Malformed,
}

impl RecordMode {
    /// The value the fake Cargo receives in `FAKE_KANI_PREWARM_MODE`.
    const fn as_str(self) -> &'static str {
        match self {
            Self::Success => "success",
            Self::AdmissionStarved => "admission-starved",
            Self::Missing => "missing",
            Self::Stale => "stale",
            Self::Malformed => "malformed",
        }
    }

    /// The record template this mode copies, or `None` for no file.
    const fn template(self) -> Option<TemplateKind> {
        match self {
            Self::Success => Some(TemplateKind::Success),
            Self::AdmissionStarved => Some(TemplateKind::Starved),
            Self::Stale => Some(TemplateKind::Stale),
            Self::Missing | Self::Malformed => None,
        }
    }
}

/// Which JSON template the test writes for the fake Cargo to copy.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
enum TemplateKind {
    /// Finished, successful, compiling.
    Success,
    /// Running, starved, freshly updated.
    Starved,
    /// Running, starved, updated long ago.
    Stale,
}

/// A hermetic sandbox with the fakes this recipe needs.
struct Prepared {
    /// The sandbox whose `PATH` and `HOME` the recipe runs with.
    sandbox: Sandbox,
    /// The scripted fake `cargo`.
    cargo: Utf8PathBuf,
    /// The JSON template the fake copies for a record-producing mode.
    template: Utf8PathBuf,
    /// The record path passed to the recipe.
    record: Utf8PathBuf,
}

impl Prepared {
    /// Build the sandbox and install every fake.
    fn new() -> Result<Self> {
        let sandbox = Sandbox::new()?;
        sandbox.write_mold(&sandbox.prefix().join("bin"), &pinned_mold_version()?)?;
        sandbox.write_rustup(&pinned_toolchain()?)?;
        sandbox.write_fake(
            &sandbox.bin(),
            "build-limits-status",
            concat!(
                "printf 'capacity 9, held 1, healthy, caching through sccache\\n'\n",
                "printf 'waiting 4.2s: example-crate in /tmp/example\\n'",
            ),
        )?;
        let cargo = sandbox.write_fake(&sandbox.bin(), "cargo", FAKE_CARGO)?;
        let template = sandbox.home().join("record-template.json");
        let record = sandbox.home().join("record.json");
        Ok(Self {
            sandbox,
            cargo,
            template,
            record,
        })
    }

    /// Write the template for `mode`, if it has one.
    fn write_template(&self, mode: RecordMode) -> Result<()> {
        let Some(kind) = mode.template() else {
            return Ok(());
        };
        let directory = Dir::open_ambient_dir(self.sandbox.home(), ambient_authority())
            .context("open the sandbox home")?;
        // The observer publishes pretty-printed JSON, one key per line, and the
        // summary parses that shape. A compact rendering here would exercise a
        // record the real producer never writes.
        let text =
            serde_json::to_string_pretty(&template_json(kind)?).context("render the template")?;
        directory
            .write("record-template.json", text)
            .context("write the record template")?;
        Ok(())
    }

    /// Run the real `test-kani-mutations` recipe with this sandbox.
    fn run(&self, mode: RecordMode, sweep_status: Option<&str>) -> Result<std::process::Output> {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .context("read the clock")?
            .as_secs();
        let mut invocation = MakeInvocation::new("test-kani-mutations")
            .variable("CARGO", self.cargo.as_str())
            .variable("KANI_PREWARM_RECORD", self.record.as_str())
            .environment("KANI_PREWARM_NOW", now)
            .environment("FAKE_KANI_PREWARM_MODE", mode.as_str())
            .environment("FAKE_RECORD_TEMPLATE", self.template.as_str());
        if let Some(status) = sweep_status {
            invocation = invocation.environment("FAKE_CARGO_SWEEP_STATUS", status);
        }
        self.sandbox.run_make(&invocation)
    }

    /// The fake Cargo's phase log, in invocation order.
    fn phases(&self) -> Result<Vec<String>> {
        let directory = Dir::open_ambient_dir(self.sandbox.home(), ambient_authority())
            .context("open the sandbox home")?;
        match directory.read_to_string("phases.log") {
            Ok(text) => Ok(text.lines().map(str::to_owned).collect()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
            Err(error) => Err(error).context("read the fake Cargo phase log"),
        }
    }
}

/// The scripted fake Cargo.
///
/// `fetch --locked` succeeds silently. A `nextest run` records whether it is
/// the prewarm or the sweep and then either publishes the requested record
/// and exits with the mode's status, or exits zero for the sweep. The fake
/// never distinguishes the two invocations by position, only by the selected
/// test name, which is what the real recipe passes to Cargo.
const FAKE_CARGO: &str = r#"record=${NETSUKE_KANI_PREWARM_RECORD:-}
printf '%s\n' "$*" >> "$HOME/cargo.log"
case "$*" in
    *"fetch --locked"*) exit 0 ;;
    *"nextest run"*)
        case "$*" in
            *prewarm_kani_mutation_target*) phase=prewarm ;;
            *) phase=sweep ;;
        esac
        printf '%s\n' "$phase" >> "$HOME/phases.log"
        if [ "$phase" = sweep ]; then
            exit "${FAKE_CARGO_SWEEP_STATUS:-0}"
        fi
        mode=${FAKE_KANI_PREWARM_MODE:-success}
        case "$mode" in
            success) cp "$FAKE_RECORD_TEMPLATE" "$record"; exit 0 ;;
            admission-starved) cp "$FAKE_RECORD_TEMPLATE" "$record"; exit 100 ;;
            missing) exit 100 ;;
            stale) cp "$FAKE_RECORD_TEMPLATE" "$record"; exit 100 ;;
            malformed) printf '{"schema": "netsuke.kani-prewarm/2"\n' > "$record"; exit 100 ;;
            *) exit 99 ;;
        esac
        ;;
    *) exit 0 ;;
esac"#;

/// Build the JSON record for one template kind.
fn template_json(kind: TemplateKind) -> Result<Value> {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .context("read the clock")?
        .as_secs();
    let updated = if kind == TemplateKind::Stale { 1 } else { now };
    Ok(match kind {
        TemplateKind::Success => json!({
            "schema": "netsuke.kani-prewarm/2",
            "phase": "finished",
            "outcome": "success",
            "classification": "compiling",
            "pid": 4242,
            "started_unix_seconds": now.saturating_sub(12),
            "updated_unix_seconds": updated,
            "elapsed_seconds": 12,
            "exit_status": 0,
            "admission_wait_events": 0,
            "admission_waits_without_depth": 0,
            "peak_queue_depth": null,
            "package_cache_lock_waits": 0,
            "compiling_lines": 372,
            "oversized_lines": 0,
            "artefacts_baseline": 1200,
            "artefacts_observed": 1500,
            "artefacts_completed": 300,
            "seconds_since_last_artefact": 3,
            "artefacts_complete": true,
        }),
        TemplateKind::Starved | TemplateKind::Stale => json!({
            "schema": "netsuke.kani-prewarm/2",
            "phase": "running",
            "outcome": null,
            "classification": "admission-starved",
            "pid": 4242,
            "started_unix_seconds": now.saturating_sub(900),
            "updated_unix_seconds": updated,
            "elapsed_seconds": 900,
            "exit_status": null,
            "admission_wait_events": 326,
            "admission_waits_without_depth": 0,
            "peak_queue_depth": 216,
            "package_cache_lock_waits": 3,
            "compiling_lines": 0,
            "oversized_lines": 0,
            "artefacts_baseline": 1200,
            "artefacts_observed": 1200,
            "artefacts_completed": 0,
            "seconds_since_last_artefact": null,
            "artefacts_complete": true,
        }),
    })
}

/// Prepare a sandbox and its template for `mode`.
fn prepare(mode: RecordMode) -> Result<Prepared> {
    let prepared = Prepared::new()?;
    prepared.write_template(mode)?;
    Ok(prepared)
}

#[rstest]
#[case::success(
    RecordMode::Success,
    0,
    &["prewarm", "sweep"],
    &[
        "phase=finished",
        "classification=compiling",
        "nextest_status=0",
        "build-limits[summary-time] capacity 9, held 1, healthy",
    ]
)]
#[case::admission_starved(
    RecordMode::AdmissionStarved,
    2,
    &["prewarm"],
    &[
        "phase=running",
        "classification=admission-starved",
        "nextest_status=100",
        "observation=admission-starved",
    ]
)]
#[case::missing(
    RecordMode::Missing,
    2,
    &["prewarm"],
    &["record=unavailable reason=missing", "nextest_status=100"]
)]
#[case::stale(
    RecordMode::Stale,
    2,
    &["prewarm"],
    &["record=unavailable reason=stale", "nextest_status=100"]
)]
#[case::malformed(
    RecordMode::Malformed,
    2,
    &["prewarm"],
    &["record=unavailable reason=malformed", "nextest_status=100"]
)]
fn the_recipe_summarises_the_record_and_preserves_the_status(
    #[case] mode: RecordMode,
    #[case] expected_status: i32,
    #[case] expected_phases: &[&str],
    #[case] expected_fragments: &[&str],
) -> Result<()> {
    let prepared = prepare(mode)?;
    let output = prepared.run(mode, None)?;
    let text = combined(&output);

    ensure!(
        output.status.code() == Some(expected_status),
        "make should exit {expected_status}, got {:?}: {text}",
        output.status.code()
    );
    let phases = prepared.phases()?;
    let expected: Vec<String> = expected_phases
        .iter()
        .map(|phase| (*phase).to_owned())
        .collect();
    ensure!(
        phases == expected,
        "the sweep should run only after a successful prewarm, got {phases:?}"
    );
    for fragment in expected_fragments {
        ensure!(
            text.contains(fragment),
            "the summary should contain {fragment:?}, got: {text}"
        );
    }
    Ok(())
}

#[rstest]
#[case::success_keeps_zero(RecordMode::Success, 0, &["prewarm", "sweep"])]
#[case::failure_keeps_nonzero(RecordMode::AdmissionStarved, 2, &["prewarm"])]
fn a_failing_summary_does_not_change_the_gate_status(
    #[case] mode: RecordMode,
    #[case] expected_status: i32,
    #[case] expected_phases: &[&str],
) -> Result<()> {
    let prepared = prepare(mode)?;
    // Replace the summary interpreter with one that always fails. The recipe
    // must swallow that failure and preserve the Nextest status.
    prepared
        .sandbox
        .write_fake(&prepared.sandbox.bin(), "sh", "exit 1")?;
    let output = prepared.run(mode, None)?;
    let text = combined(&output);

    ensure!(
        output.status.code() == Some(expected_status),
        "a failing summary must not change make's status, got {:?}: {text}",
        output.status.code()
    );
    let phases = prepared.phases()?;
    let expected: Vec<String> = expected_phases
        .iter()
        .map(|phase| (*phase).to_owned())
        .collect();
    ensure!(
        phases == expected,
        "a failing summary must not change which phases ran, got {phases:?}"
    );
    ensure!(
        !text.contains("record=available"),
        "the failing summary must print nothing: {text}"
    );
    Ok(())
}

#[test]
fn a_failing_sweep_fails_the_target_after_the_summary() -> Result<()> {
    let prepared = prepare(RecordMode::Success)?;
    let output = prepared.run(RecordMode::Success, Some("100"))?;
    let text = combined(&output);

    ensure!(
        output.status.code() == Some(2),
        "a failing sweep must fail make, got {:?}: {text}",
        output.status.code()
    );
    ensure!(
        prepared.phases()? == ["prewarm", "sweep"],
        "both invocations should run when the prewarm succeeds"
    );
    ensure!(
        text.contains("classification=compiling"),
        "the summary should still be printed before the sweep: {text}"
    );
    Ok(())
}

/// The record path and the phase log are test fixtures, not tracked files.
#[test]
fn the_fixture_paths_are_outside_the_checkout() -> Result<()> {
    let prepared = Prepared::new()?;
    let record = Utf8Path::new(prepared.record.as_str());
    ensure!(
        record.starts_with(prepared.sandbox.home()),
        "the record must live in the sandbox home, got {record}"
    );
    Ok(())
}

#[test]
fn the_recipe_removes_a_prior_record() -> Result<()> {
    let prepared = prepare(RecordMode::Missing)?;
    let directory = Dir::open_ambient_dir(prepared.sandbox.home(), ambient_authority())?;
    directory.write("record.json", b"{\"schema\": \"stale\"}")?;

    let output = prepared.run(RecordMode::Missing, None)?;
    let text = combined(&output);

    ensure!(
        directory.read_to_string("record.json").is_err(),
        "the recipe must remove the prior record"
    );
    ensure!(
        text.contains("record=unavailable reason=missing"),
        "the summary must report the record as missing, got: {text}"
    );
    Ok(())
}
