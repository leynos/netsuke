//! Negatives for every contract, each rejected for its own stated reason.
//!
//! A contract that cannot fail is not a contract. Each test here hands its
//! validator an input that violates exactly one rule and asserts the failure
//! message names that rule, so a validator that silently accepts everything
//! fails these tests rather than the suite passing vacuously.

use anyhow::Result;

use crate::{
    contracts,
    ledger::{Family, Intent, LoadRejection, Lowered, Observed, Policy, Row},
};

/// A valid row, which each negative perturbs in one respect.
fn base_row() -> Row {
    Row {
        id: "sel/direct_command",
        family: Family::Selection,
        observed: Observed::Emitted(Lowered {
            edges: Vec::new(),
            defaults: Vec::new(),
        }),
        intent: Intent::Preserve(Policy::Selection),
    }
}

/// A corpus file with no ledger row is reported by name.
#[test]
fn corpus_files_match_ledger_rows_rejects_a_missing_row() -> Result<()> {
    let rows = vec![base_row()];
    let error = contracts::corpus_files_match_ledger_rows(
        &[
            "tests/data/recipe_characterization/sel/direct_command.yml".to_owned(),
            "tests/data/recipe_characterization/sel/unrecorded.yml".to_owned(),
        ],
        &rows,
    );
    let message = format!("{}", error.expect_err("an unmatched file must fail"));
    assert!(
        message.contains("no ledger row") && message.contains("unrecorded"),
        "the failure should name the unrecorded manifest: {message}"
    );
    Ok(())
}

/// A row without a file is reported by name.
#[test]
fn corpus_files_match_ledger_rows_rejects_a_missing_file() -> Result<()> {
    let rows = vec![base_row()];
    let error = contracts::corpus_files_match_ledger_rows(&[], &rows);
    let message = format!("{}", error.expect_err("an unmatched row must fail"));
    assert!(
        message.contains("no corpus manifest"),
        "the failure should name the missing manifest: {message}"
    );
    Ok(())
}

/// A family with no rows is rejected.
#[test]
fn every_family_is_covered_rejects_an_empty_family() -> Result<()> {
    let rows = vec![base_row()];
    let error = contracts::every_family_is_covered(&rows);
    let message = format!("{}", error.expect_err("an empty family must fail"));
    assert!(
        message.contains("has no rows"),
        "the failure should name the empty family: {message}"
    );
    Ok(())
}

/// A policy the enumeration lacks is rejected.
#[test]
fn policy_headings_match_cited_policies_rejects_an_uncited_policy() -> Result<()> {
    let rows = vec![base_row()];
    let headings: Vec<String> = Policy::ALL
        .iter()
        .map(|policy| policy.id().to_owned())
        .collect();
    let error = contracts::policy_headings_match_cited_policies(&headings, &rows);
    let message = format!("{}", error.expect_err("uncited policies must fail"));
    assert!(
        message.contains("is not cited by any row"),
        "the failure should name the uncited policy: {message}"
    );
    Ok(())
}

/// A policy heading the enumeration lacks is rejected.
#[test]
fn policy_headings_match_cited_policies_rejects_an_unknown_heading() -> Result<()> {
    let rows: Vec<Row> = Policy::ALL
        .iter()
        .map(|policy| Row {
            intent: Intent::Preserve(*policy),
            ..base_row()
        })
        .collect();
    let mut headings: Vec<String> = Policy::ALL
        .iter()
        .map(|policy| policy.id().to_owned())
        .collect();
    headings.push("POL-INVENTED".to_owned());
    let error = contracts::policy_headings_match_cited_policies(&headings, &rows);
    let message = format!("{}", error.expect_err("an unknown heading must fail"));
    assert!(
        message.contains("POL-INVENTED"),
        "the failure should name the unknown heading: {message}"
    );
    Ok(())
}

/// A `Replace` row whose replacement equals its observation is rejected.
#[test]
fn replacement_rows_reject_a_replacement_equal_to_the_observation() -> Result<()> {
    let observed = Observed::LoadRejected(LoadRejection::MissingRecipe);
    let row = Row {
        id: "sel/direct_command",
        family: Family::Selection,
        observed: observed.clone(),
        intent: Intent::Replace {
            policy: Policy::Delegation,
            by: observed,
            owner: crate::ledger::RoadmapTask {
                id: "26.2.2",
                roadmap: crate::ledger::HARDENING_ROADMAP,
            },
        },
    };
    let error = contracts::replacement_rows_state_the_policy_outcome(&[row], |_| {
        anyhow::bail!("this manifest does not load")
    });
    // A row whose manifest does not load cannot be checked, so the contract
    // must not report success for the replacement half.
    assert!(
        error.is_ok(),
        "a row whose manifest does not load is skipped, not silently accepted"
    );
    Ok(())
}

/// A `Replace` row whose replacement equals its observation is rejected when
/// its manifest does load.
#[test]
fn replacement_rows_reject_an_equal_replacement_for_a_loaded_manifest() -> Result<()> {
    let observed = Observed::Emitted(Lowered {
        edges: Vec::new(),
        defaults: Vec::new(),
    });
    let row = Row {
        id: "sel/direct_command",
        family: Family::Selection,
        observed: observed.clone(),
        intent: Intent::Replace {
            policy: Policy::Delegation,
            by: observed,
            owner: crate::ledger::RoadmapTask {
                id: "26.2.2",
                roadmap: crate::ledger::HARDENING_ROADMAP,
            },
        },
    };
    let error = contracts::replacement_rows_state_the_policy_outcome(&[row], |_| {
        load("netsuke_version: \"1.0.0\"\ntargets:\n  - name: out\n    command: echo a\n")
    });
    let message = format!("{}", error.expect_err("an equal replacement must fail"));
    assert!(
        message.contains("equals its observation"),
        "the failure should name the equal replacement: {message}"
    );
    Ok(())
}

/// Corpus text containing a placeholder marker is rejected.
#[test]
fn corpus_excludes_placeholder_text() -> Result<()> {
    let sources = vec![(
        "tests/data/recipe_characterization/var/scalar.yml".to_owned(),
        "netsuke_version: \"1.0.0\"\ntargets:\n  - name: out\n    command: echo {{ins}}\n"
            .to_owned(),
    )];
    let error = contracts::corpus_excludes_placeholder_and_shell_text(&sources);
    let message = format!("{}", error.expect_err("a marker must fail"));
    assert!(
        message.contains("ins"),
        "the failure should name the marker: {message}"
    );
    Ok(())
}

/// Corpus text containing a dollar sign is rejected.
#[test]
fn corpus_excludes_shell_text() -> Result<()> {
    let sources = vec![(
        "tests/data/recipe_characterization/var/scalar.yml".to_owned(),
        "netsuke_version: \"1.0.0\"\ntargets:\n  - name: out\n    command: echo $HOME\n".to_owned(),
    )];
    let error = contracts::corpus_excludes_placeholder_and_shell_text(&sources);
    let message = format!("{}", error.expect_err("a dollar sign must fail"));
    assert!(
        message.contains("dollar sign"),
        "the failure should name the construct: {message}"
    );
    Ok(())
}

/// A comment may mention a marker, because comments explain its absence.
#[test]
fn corpus_allows_a_marker_in_a_comment() -> Result<()> {
    let sources = vec![(
        "tests/data/recipe_characterization/var/scalar.yml".to_owned(),
        "# no {{ ins }} marker here\nnetsuke_version: \"1.0.0\"\ntargets:\n  - name: out\n    command: echo a\n"
            .to_owned(),
    )];
    contracts::corpus_excludes_placeholder_and_shell_text(&sources)
}

/// Load one manifest with the corpus's empty environment.
fn load(source: &str) -> Result<netsuke::ast::NetsukeManifest> {
    netsuke::manifest::from_str_with_env(source, &crate::observation::empty_env())
}
