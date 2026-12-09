//! Parser and observation checks kept out of the crate root's line budget.
//!
//! The fixture is rendered in the producer's field order, so the parser tests
//! damage one structural property at a time and require the summary to report
//! the record as malformed rather than available. The observation test pins
//! the launch-under-queue classification.

use anyhow::{Context, Result, ensure};

use crate::{
    FIXED_NOW_TEXT, Invocation, ObservationCase, base_record, observation_for, run_summary,
    sandbox_with_record,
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
fn a_missing_member_separator_is_malformed() -> Result<()> {
    let text = serde_json::to_string_pretty(&base_record()).context("render fixture")?;
    let broken = text.replacen("\",\n", "\"\n", 1);
    ensure!(
        broken != text,
        "the fixture must contain a member separator"
    );
    assert_raw_malformed(&broken)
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
