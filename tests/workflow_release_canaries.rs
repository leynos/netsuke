//! Validate how the release workflow runs the downstream migration canaries.
//!
//! The v0.1.0 release is admitted by three real downstream repositories, each
//! pinned to one commit and driven through its own Netsukefile by the exact
//! candidate. These contracts hold the release to that: publication needs every
//! canary against its own commit, the pins stay full commits that match the
//! documented table, MXD's lanes stay distinct, and a pull request is never
//! blocked by a downstream failure.

mod common;

use std::collections::BTreeSet;

use anyhow::{Context, Result, ensure};
use common::workflow_contents;
use serde_yaml::{Mapping, Value as YamlValue};
use test_support::fs as test_fs;

/// The two canary jobs: the Linux lanes, and the ortho-config Windows gate.
const CANARY_JOBS: [&str; 2] = ["downstream-canaries", "downstream-canaries-windows"];

/// Return the YAML value stored under `key` in one mapping.
fn mapping_value<'a>(mapping: &'a Mapping, key: &str) -> Option<&'a YamlValue> {
    mapping.get(YamlValue::String(key.to_owned()))
}

/// Parse one workflow file from `.github/workflows`.
fn workflow(name: &str) -> Result<YamlValue> {
    serde_yaml::from_str(&workflow_contents(name)?).with_context(|| format!("parse {name}"))
}

/// Return a named job from a parsed workflow.
fn job<'a>(workflow: &'a YamlValue, name: &str) -> Result<&'a Mapping> {
    workflow
        .as_mapping()
        .and_then(|root| mapping_value(root, "jobs"))
        .and_then(YamlValue::as_mapping)
        .and_then(|jobs| mapping_value(jobs, name))
        .and_then(YamlValue::as_mapping)
        .with_context(|| format!("workflow should define the {name} job"))
}

/// Return a string field from a mapping, or an empty string.
fn text<'a>(mapping: &'a Mapping, key: &str) -> &'a str {
    mapping_value(mapping, key)
        .and_then(YamlValue::as_str)
        .unwrap_or_default()
}

/// Return a job's `needs` list.
fn needs(job: &Mapping) -> Vec<&str> {
    mapping_value(job, "needs")
        .and_then(YamlValue::as_sequence)
        .into_iter()
        .flatten()
        .filter_map(YamlValue::as_str)
        .collect()
}

/// Return every matrix row of a canary job.
fn canary_rows(job: &Mapping) -> Result<Vec<&Mapping>> {
    mapping_value(job, "strategy")
        .and_then(YamlValue::as_mapping)
        .and_then(|strategy| mapping_value(strategy, "matrix"))
        .and_then(YamlValue::as_mapping)
        .and_then(|matrix| mapping_value(matrix, "include"))
        .and_then(YamlValue::as_sequence)
        .context("canary job should declare matrix rows")?
        .iter()
        .map(|row| row.as_mapping().context("matrix row should be a mapping"))
        .collect()
}

/// Return every `(repository, ref)` pin across both canary jobs.
fn workflow_pins(release: &YamlValue) -> Result<BTreeSet<(String, String)>> {
    let mut pins = BTreeSet::new();
    for name in CANARY_JOBS {
        for row in canary_rows(job(release, name)?)? {
            pins.insert((
                text(row, "repository").to_owned(),
                text(row, "ref").to_owned(),
            ));
        }
    }
    Ok(pins)
}

/// Return every `(repository, ref)` pin in the documented canary table.
fn documented_pins() -> Result<BTreeSet<(String, String)>> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("docs")
        .join("release-admission-canaries.md");
    let contents = test_fs::read_to_string(&path).context("read the canary documentation")?;
    Ok(contents
        .lines()
        .filter(|line| line.starts_with("| `leynos/"))
        .filter_map(|line| {
            let cells: Vec<&str> = line
                .split('|')
                .map(|cell| cell.trim().trim_matches('`'))
                .collect();
            Some((cells.get(1)?.to_string(), cells.get(2)?.to_string()))
        })
        .collect())
}

/// Return whether `value` is a full lowercase 40-hex commit.
fn is_full_commit(value: &str) -> bool {
    value.len() == 40
        && value
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}

// Verify that admission reads evidence produced after both canary jobs.
//
// Every write-authority job requires an enforcing, successful admission of
// this commit. Admission needs the evidence producer, and the producer needs
// both canary jobs, so no publisher can run before the canaries concluded and
// their results were declared in the manifest the gate verifies.
#[test]
fn admission_reads_evidence_produced_after_every_canary() -> Result<()> {
    let release_workflow = workflow("release.yml")?;
    let admission = job(&release_workflow, "release-admission-canaries")?;
    let producer = job(&release_workflow, "release-admission-evidence")?;

    ensure!(
        needs(admission).contains(&"release-admission-evidence"),
        "admission should need the evidence producer"
    );
    for required in CANARY_JOBS {
        ensure!(
            needs(producer).contains(&required),
            "the evidence producer should need {required}"
        );
    }
    ensure!(
        !text(producer, "if").contains("||"),
        "no clause may widen when the producer runs"
    );
    Ok(())
}

// Verify that each downstream repository has one full-commit pin, as documented.
//
// A tag or branch could move under a release, and a pin that drifts from the
// documented table leaves release review reading the wrong revision.
#[test]
fn every_canary_is_pinned_to_a_documented_full_commit() -> Result<()> {
    let pins = workflow_pins(&workflow("release.yml")?)?;
    let repositories: BTreeSet<&str> = pins
        .iter()
        .map(|(repository, _)| repository.as_str())
        .collect();

    ensure!(
        repositories
            == BTreeSet::from([
                "leynos/mxd",
                "leynos/ortho-config",
                "leynos/repovec-appliance"
            ]),
        "the canaries should cover exactly the three downstream repositories: {repositories:?}"
    );
    ensure!(
        pins.len() == 3,
        "each repository should have one pin across its rows: {pins:?}"
    );
    for (repository, reference) in &pins {
        ensure!(
            is_full_commit(reference),
            "{repository} should pin a full commit, got {reference}"
        );
    }
    ensure!(
        pins == documented_pins()?,
        "the workflow pins should match the documented table"
    );
    Ok(())
}

// Keep the full Repovec suite while isolating its shared tracing callsites.
#[test]
fn only_repovec_serializes_libtest() -> Result<()> {
    let release = workflow("release.yml")?;
    let mut matched = 0;
    for name in CANARY_JOBS {
        for row in canary_rows(job(&release, name)?)? {
            let selectors = text(row, "selectors");
            if text(row, "repository") == "leynos/repovec-appliance" {
                matched += 1;
                ensure!(
                    text(row, "targets") == "all" && selectors == "RUST_TEST_THREADS=1",
                    "Repovec must run all gates with isolated log capture: {row:?}"
                );
            } else {
                ensure!(
                    !selectors.contains("RUST_TEST_THREADS"),
                    "Repovec's libtest setting leaked into another lane: {row:?}"
                );
            }
        }
    }
    ensure!(matched == 1, "expected one Repovec canary, got {matched}");
    Ok(())
}

// Verify that MXD runs one isolated row per feature lane.
//
// The lanes are mutually exclusive, so each row must select exactly one,
// forbid the others' features, and start PostgreSQL only for its own lane.
#[test]
fn mxd_lanes_are_distinct_and_isolated() -> Result<()> {
    let release_workflow = workflow("release.yml")?;
    let rows = canary_rows(job(&release_workflow, CANARY_JOBS[0])?)?;
    let lanes: Vec<&Mapping> = rows
        .into_iter()
        .filter(|row| text(row, "repository") == "leynos/mxd")
        .collect();
    let selectors: BTreeSet<&str> = lanes.iter().map(|row| text(row, "selectors")).collect();

    ensure!(
        selectors
            == BTreeSet::from([
                "MXD_BACKEND=postgres",
                "MXD_BACKEND=sqlite",
                "MXD_BACKEND=wireframe-only"
            ]),
        "MXD should run one row per lane: {selectors:?}"
    );
    for row in lanes {
        ensure!(
            !text(row, "forbid").trim().is_empty(),
            "every MXD lane should forbid the others"
        );
        ensure!(
            mapping_value(row, "postgres").and_then(YamlValue::as_bool)
                == Some(text(row, "selectors") == "MXD_BACKEND=postgres"),
            "only the PostgreSQL lane should start the database service"
        );
    }
    Ok(())
}

// Verify the canaries' placement and their pull-request policy.
//
// They run on GitHub-hosted runners, build the resolved candidate, and on a
// pull request run only when it is ready for review, without gating it.
#[test]
fn canaries_run_on_github_hosted_runners_and_never_gate_pull_requests() -> Result<()> {
    let release_workflow = workflow("release.yml")?;
    let candidate = job(&release_workflow, "release-candidate")?;

    ensure!(
        text(candidate, "if")
            == concat!(
                "github.event_name != 'pull_request' || ",
                "github.event.action == 'ready_for_review' || ",
                "github.event.action == 'reopened'"
            ),
        "a pull request should run the canaries only when marked ready for review"
    );
    for (name, runner) in [
        (CANARY_JOBS[0], "ubuntu-latest"),
        (CANARY_JOBS[1], "windows-latest"),
    ] {
        let canary = job(&release_workflow, name)?;
        ensure!(
            text(canary, "runs-on") == runner,
            "{name} should run on {runner}"
        );
        ensure!(
            needs(canary).contains(&"release-candidate"),
            "{name} should build the resolved candidate"
        );
        ensure!(
            text(canary, "continue-on-error") == "${{ github.event_name == 'pull_request' }}",
            "{name} should never gate a pull request"
        );
    }
    Ok(())
}

// Verify that the release build jobs request only `contents: read`.
//
// None of them publishes or exchanges an OIDC token, so any wider scope is
// unused privilege.
#[test]
fn release_build_jobs_request_only_the_checkout_read_scope() -> Result<()> {
    let release_workflow = workflow("release.yml")?;
    for name in ["build-linux", "build-windows", "build-macos"] {
        let permissions = mapping_value(job(&release_workflow, name)?, "permissions")
            .and_then(YamlValue::as_mapping)
            .with_context(|| format!("{name} should declare permissions"))?;
        ensure!(
            permissions.len() == 1 && text(permissions, "contents") == "read",
            "{name} should request only contents read permission"
        );
    }
    Ok(())
}

// Verify the dry run offers the pull-request and manual-dispatch rehearsals.
//
// The resolver treats `workflow_dispatch` as a forced dry run, so a manual
// trigger can benchmark a chosen candidate without reaching publication. The
// dispatch takes exactly one optional string input, which the caller forwards;
// a pull request forwards the same expression, which resolves empty and keeps
// its own commit as the candidate.
#[test]
fn dry_run_declares_the_pull_request_and_dispatch_rehearsal() -> Result<()> {
    let dry_run = workflow("release-dry-run.yml")?;
    let triggers = dry_run
        .as_mapping()
        .and_then(|root| mapping_value(root, "on"))
        .and_then(YamlValue::as_mapping)
        .context("the dry run should declare triggers")?;
    let events: Vec<&str> = triggers.keys().filter_map(YamlValue::as_str).collect();
    ensure!(
        events == ["pull_request", "workflow_dispatch"],
        "the dry run should declare pull_request and workflow_dispatch, found {events:?}"
    );

    let dispatch = mapping_value(triggers, "workflow_dispatch")
        .and_then(YamlValue::as_mapping)
        .context("workflow_dispatch should declare its inputs")?;
    let inputs = mapping_value(dispatch, "inputs")
        .and_then(YamlValue::as_mapping)
        .context("workflow_dispatch should declare inputs")?;
    let input_names: Vec<&str> = inputs.keys().filter_map(YamlValue::as_str).collect();
    ensure!(
        input_names == ["candidate-ref"],
        "the dispatch should declare only candidate-ref, found {input_names:?}"
    );
    let candidate = mapping_value(inputs, "candidate-ref")
        .and_then(YamlValue::as_mapping)
        .context("candidate-ref should be an input mapping")?;
    ensure!(
        text(candidate, "type") == "string",
        "candidate-ref should be a string input, got {:?}",
        mapping_value(candidate, "type")
    );
    ensure!(
        text(candidate, "default") == "auto",
        "candidate-ref should default to auto, got {:?}",
        mapping_value(candidate, "default")
    );
    ensure!(
        mapping_value(candidate, "required").and_then(YamlValue::as_bool) != Some(true),
        "candidate-ref should be optional"
    );

    let caller = job(&dry_run, "release")?;
    let with = mapping_value(caller, "with")
        .and_then(YamlValue::as_mapping)
        .context("the caller should pass release inputs")?;
    ensure!(
        mapping_value(with, "dry-run").and_then(YamlValue::as_bool) == Some(true),
        "the caller should force dry-run true, got {:?}",
        mapping_value(with, "dry-run")
    );
    ensure!(
        text(with, "candidate-ref") == "${{ inputs.candidate-ref }}",
        "the caller should forward candidate-ref, got {:?}",
        mapping_value(with, "candidate-ref")
    );
    Ok(())
}
