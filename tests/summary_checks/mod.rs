//! Parser and observation checks kept out of the crate root's line budget.
//!
//! The fixture is rendered in the producer's field order, so the parser tests
//! damage one structural property at a time and require the summary to report
//! the record as malformed rather than available. The observation test pins
//! the launch-under-queue classification.

use anyhow::{Context, Result, ensure};

use rstest::rstest;
use serde_json::{Value, json};

use crate::{
    FIXED_NOW, FIXED_NOW_TEXT, Invocation, ObservationCase, base_record, fixed, observation_for,
    run_summary, sandbox_with_record, set, summarise,
};

/// Require the summary to reject `text` as malformed.
fn assert_raw_malformed(text: &str) -> Result<()> {
    let (sandbox, path) = sandbox_with_record(text)?;
    let invocation = Invocation {
        record: &path,
        status: "0",
        now: Some(FIXED_NOW_TEXT),
        status_cmd: None,
    };
    let output = run_summary(&sandbox, &invocation)?;
    ensure!(
        output.contains("record=unavailable reason=malformed"),
        "a structurally invalid record must be malformed, got: {output}"
    );
    Ok(())
}

#[test]
fn an_oversized_number_is_malformed() -> Result<()> {
    let text = serde_json::to_string_pretty(&base_record()).context("render fixture")?;
    let broken = text.replace(
        "\"elapsed_seconds\": 12",
        "\"elapsed_seconds\": 123456789012345678901234567890",
    );
    ensure!(broken != text, "the fixture must contain elapsed_seconds");
    assert_raw_malformed(&broken)
}

#[test]
fn a_launch_under_waits_observes_the_queue() -> Result<()> {
    let text = observation_for(&ObservationCase {
        classification: "compiling-under-admission-queue",
        outcome: Some("failure"),
        status: "100",
    })?;
    ensure!(
        text.contains("observation=compiling-under-admission-queue"),
        "a launch under waits must name the queue observation, got: {text}"
    );
    Ok(())
}

/// Render the base record in the producer's pretty-printed shape.
fn pretty_base() -> Result<String> {
    serde_json::to_string_pretty(&base_record()).context("render the fixture record")
}

#[test]
fn an_overlong_member_line_is_malformed() -> Result<()> {
    let text = pretty_base()?;
    let padded = format!(
        "  \"schema\": \"netsuke.kani-prewarm/2\", {}",
        " ".repeat(300)
    );
    let broken = text.replace("  \"schema\": \"netsuke.kani-prewarm/2\",", &padded);
    ensure!(broken != text, "the fixture must contain the schema member");
    assert_raw_malformed(&broken)
}

#[test]
fn an_overlong_raw_value_is_malformed() -> Result<()> {
    let text = pretty_base()?;
    let long = "x".repeat(210);
    let broken = text.replace(
        "  \"classification\": \"compiling\",",
        &format!("  \"classification\": \"{long}\","),
    );
    ensure!(broken != text, "the fixture must contain classification");
    assert_raw_malformed(&broken)
}

/// A running record with no progress and no admission waits.
fn running_record() -> Result<Value> {
    let mut record = base_record();
    set(&mut record, "phase", json!("running"))?;
    set(&mut record, "outcome", Value::Null)?;
    set(&mut record, "classification", json!("no-progress-observed"))?;
    set(&mut record, "exit_status", Value::Null)?;
    set(&mut record, "compiling_lines", json!(0))?;
    set(&mut record, "artefacts_observed", json!(0))?;
    set(&mut record, "artefacts_completed", json!(0))?;
    set(&mut record, "seconds_since_last_artefact", Value::Null)?;
    Ok(record)
}

#[test]
fn a_future_update_is_stale() -> Result<()> {
    let mut record = running_record()?;
    set(&mut record, "updated_unix_seconds", json!(FIXED_NOW + 10))?;

    let text = summarise(&fixed(&record, "100"))?;

    ensure!(
        text.contains("record=unavailable reason=stale"),
        "a future update must be stale, got: {text}"
    );
    Ok(())
}

#[test]
fn an_invalid_clock_is_reported() -> Result<()> {
    let text = serde_json::to_string_pretty(&running_record()?).context("render fixture")?;
    let (sandbox, path) = sandbox_with_record(&text)?;

    let output = run_summary(
        &sandbox,
        &Invocation {
            record: &path,
            status: "100",
            now: Some("08"),
            status_cmd: None,
        },
    )?;

    ensure!(
        output.contains("record=unavailable reason=clock"),
        "an invalid clock must be reported, got: {output}"
    );
    Ok(())
}

/// Require a fake status command to supply the given snapshot fragments.
fn assert_status_snapshot(command: &str, body: &str, expected: &[&str]) -> Result<()> {
    let text = serde_json::to_string_pretty(&base_record()).context("render fixture")?;
    let (sandbox, path) = sandbox_with_record(&text)?;
    sandbox.write_fake(&sandbox.bin(), command, body)?;

    let output = run_summary(
        &sandbox,
        &Invocation {
            record: &path,
            status: "0",
            now: Some(FIXED_NOW_TEXT),
            status_cmd: Some(command),
        },
    )?;

    for fragment in expected {
        ensure!(
            output.contains(fragment),
            "the snapshot must contain {fragment:?}, got: {output}"
        );
    }
    Ok(())
}

#[test]
fn a_failing_status_command_is_reported() -> Result<()> {
    assert_status_snapshot("failing-status", "exit 3", &["status unavailable (exit 3)"])
}

#[test]
fn a_failing_status_with_unterminated_output_is_reported() -> Result<()> {
    assert_status_snapshot(
        "partial-status",
        "printf 'partial'; exit 3",
        &[
            "build-limits[summary-time] partial",
            "status unavailable (exit 3)",
        ],
    )
}

#[rstest]
#[case::missing_separator("\",\n", "\"\n")]
#[case::wrong_schema(
    "\"schema\": \"netsuke.kani-prewarm/2\"",
    "\"schema\": \"netsuke.kani-prewarm/3\""
)]
#[case::quoted_number("\"compiling_lines\": 372", "\"compiling_lines\": \"372\"")]
#[case::reordered(
    "  \"phase\": \"finished\",\n  \"outcome\": \"success\",",
    "  \"outcome\": \"success\",\n  \"phase\": \"finished\","
)]
#[case::duplicate("  \"pid\": 4242,", "  \"pid\": 4242,\n  \"pid\": 4242,")]
#[case::unknown(
    "  \"schema\": \"netsuke.kani-prewarm/2\",",
    "  \"schema\": \"netsuke.kani-prewarm/2\",\n  \"extra\": 1,"
)]
#[case::missing_colon("  \"pid\": 4242,", "  \"pid\" 4242,")]
#[case::leading_zero("  \"pid\": 4242,", "  \"pid\": 04242,")]
#[case::out_of_range("  \"pid\": 4242,", "  \"pid\": 9999999999999999999,")]
#[case::quoted_null("\"outcome\": \"success\"", "\"outcome\": \"null\"")]
fn structurally_invalid_records_are_malformed(#[case] old: &str, #[case] new: &str) -> Result<()> {
    let text = pretty_base()?;
    let broken = text.replacen(old, new, 1);
    ensure!(broken != text, "the fixture must contain {old:?}");
    assert_raw_malformed(&broken)
}

#[rstest]
#[case::zero("0", true)]
#[case::one("1", true)]
#[case::nine("9", true)]
#[case::ten("10", true)]
#[case::leading_zero("08", false)]
#[case::empty("", false)]
#[case::over_width("1234567890123456789", false)]
fn clock_overrides_are_validated(#[case] now: &str, #[case] valid: bool) -> Result<()> {
    let mut record = running_record()?;
    set(&mut record, "updated_unix_seconds", json!(0))?;
    let text = serde_json::to_string_pretty(&record).context("render fixture")?;
    let (sandbox, path) = sandbox_with_record(&text)?;

    let output = run_summary(
        &sandbox,
        &Invocation {
            record: &path,
            status: "100",
            now: Some(now),
            status_cmd: None,
        },
    )?;

    if valid {
        ensure!(
            output.contains("record=available"),
            "clock {now:?} must be accepted, got: {output}"
        );
    } else {
        ensure!(
            output.contains("record=unavailable reason=clock"),
            "clock {now:?} must be rejected, got: {output}"
        );
    }
    Ok(())
}

#[test]
fn an_overlong_nextest_status_is_unknown() -> Result<()> {
    let text = serde_json::to_string_pretty(&base_record()).context("render fixture")?;
    let (sandbox, path) = sandbox_with_record(&text)?;
    let status = "1".repeat(64);

    let output = run_summary(
        &sandbox,
        &Invocation {
            record: &path,
            status: &status,
            now: Some(FIXED_NOW_TEXT),
            status_cmd: None,
        },
    )?;

    ensure!(
        output.contains("nextest_status=unknown"),
        "an overlong status must normalise to unknown, got: {output}"
    );
    Ok(())
}
