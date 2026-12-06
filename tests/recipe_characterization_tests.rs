//! Characterization of recipe and declaration behaviour (roadmap 26.1.2).
//!
//! Netsuke's phase 26 replaces the compiler's internal recipe representation.
//! Before that happens this suite records, for every shape of recipe and
//! declaration, *what lowering does today* and, separately, *what it must do*.
//! Without both halves a refactor cannot tell a preserved behaviour from an
//! accident, or a deliberate correction from a regression.
//!
//! The corpus is `tests/data/recipe_characterization/`; the statement of intent
//! is the typed ledger in [`ledger`]; the model that both are checked against is
//! [`selection_model`]; and the rules they encode are [ADR-0089]. A reviewer
//! checks the suite by running it, then changing one line of lowering and
//! seeing named cases fail.
//!
//! [ADR-0089]: ../../docs/adrs/adr-0089-select-one-rule-and-reject-delegation-during-lowering.md

use anyhow::Result;
use rstest::rstest;

#[path = "recipe_characterization_tests/command_line.rs"]
mod command_line;
#[path = "recipe_characterization_tests/contract_negative_tests.rs"]
mod contract_negative_tests;
#[path = "recipe_characterization_tests/contracts.rs"]
mod contracts;
#[path = "recipe_characterization_tests/diagnostics.rs"]
mod diagnostics;
#[path = "recipe_characterization_tests/files.rs"]
mod files;
#[path = "recipe_characterization_tests/generator.rs"]
mod generator;
#[path = "recipe_characterization_tests/ledger.rs"]
mod ledger;
#[path = "recipe_characterization_tests/lint_consumers.rs"]
mod lint_consumers;
#[path = "recipe_characterization_tests/model_property_tests.rs"]
mod model_property_tests;
#[path = "recipe_characterization_tests/observation.rs"]
mod observation;
#[path = "recipe_characterization_tests/relation_property_tests.rs"]
mod relation_property_tests;
#[path = "recipe_characterization_tests/rows/mod.rs"]
mod rows;
#[path = "recipe_characterization_tests/selection_model.rs"]
mod selection_model;
#[path = "recipe_characterization_tests/selection_property_tests.rs"]
mod selection_property_tests;

/// Observe every corpus manifest and compare it with its ledger row.
///
/// This is the single entry point that ties the corpus to the ledger. The
/// manifest set is discovered at compile time by `#[files]`, so a manifest that
/// exists is a case that runs, and a case that runs has a row by construction.
///
/// # Errors
///
/// Returns an error naming the manifest, its row, and the field that disagrees
/// when the observed outcome differs from the recorded one.
#[rstest]
fn characterized_case(
    #[files("tests/data/recipe_characterization/*/*.yml")] path: std::path::PathBuf,
) -> Result<()> {
    let row = rows::lookup_by_path(&path.to_string_lossy())?;
    observation::check_case(row)
}

/// Every corpus manifest has exactly one ledger row, and every row a manifest.
///
/// # Errors
///
/// Returns an error naming each unmatched file or row.
#[test]
fn corpus_files_match_ledger_rows() -> Result<()> {
    contracts::corpus_files_match_ledger_rows(&contracts::corpus_paths()?, rows::all())
}

/// Each family is non-empty, and each delegation case has its emitted control.
///
/// # Errors
///
/// Returns an error naming a family with no rows or a missing control.
#[test]
fn every_family_is_covered() -> Result<()> {
    contracts::every_family_is_covered(rows::all())
}

/// The ADR's `POL-` headings, the policy enumeration, and the cited policies
/// are the same set.
///
/// # Errors
///
/// Returns an error naming a policy one of the three lacks.
#[test]
fn policy_headings_match_cited_policies() -> Result<()> {
    let adr = files::read_repo_file(
        "docs/adrs/adr-0089-select-one-rule-and-reject-delegation-during-lowering.md",
    )?;
    contracts::policy_headings_match_cited_policies(&adr_policy_headings(&adr), rows::all())
}

/// The `POL-` identifiers the ADR states as level-three headings.
fn adr_policy_headings(adr: &str) -> Vec<String> {
    adr.lines()
        .filter_map(|line| line.strip_prefix("### "))
        .filter_map(|heading| heading.split_whitespace().next())
        .filter(|token| token.starts_with("POL-"))
        .map(ToOwned::to_owned)
        .collect()
}

/// Every `Replace` row states the model's intended outcome, which differs from
/// its observation; every other lowered row agrees with the model.
///
/// # Errors
///
/// Returns an error naming the row and the field that disagrees.
#[test]
fn replacement_rows_state_the_policy_outcome() -> Result<()> {
    contracts::replacement_rows_state_the_policy_outcome(rows::all(), |row| {
        let source = files::read_repo_file(&row.manifest_path())?;
        netsuke::manifest::from_str_with_env(&source, &observation::empty_env())
    })
}

/// No corpus manifest contains placeholder or shell-dialect text.
///
/// # Errors
///
/// Returns an error naming each offending file and construct.
#[test]
fn corpus_excludes_placeholder_and_shell_text() -> Result<()> {
    let sources = contracts::corpus_paths()?
        .into_iter()
        .map(|path| {
            let source = files::read_repo_file(&path)?;
            Ok((path, source))
        })
        .collect::<Result<Vec<_>>>()?;
    contracts::corpus_excludes_placeholder_and_shell_text(&sources)
}
