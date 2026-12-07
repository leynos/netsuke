//! Contracts that keep the corpus, ledger, model, and ADR in agreement.
//!
//! Each contract is a pure validator over finite sets, so it can be checked
//! without running a manifest. The negatives that must be rejected live in
//! `contract_negative_tests`, one per contract, each asserting its stated
//! reason.

use anyhow::{Context, Result, ensure};

use crate::{
    ledger::{Family, Intent, Observed, Policy, Row},
    rows,
    selection_model::{self, IntendedOutcome},
};

/// Every corpus manifest has exactly one ledger row, and every row a manifest.
///
/// # Errors
///
/// Returns an error naming each file without a row and each row without a file.
pub fn corpus_files_match_ledger_rows(corpus: &[String], rows: &[Row]) -> Result<()> {
    let mut row_paths: Vec<String> = rows.iter().map(Row::manifest_path).collect();
    // Two rows for one manifest would satisfy both membership checks while
    // breaking the "exactly one ledger row" contract, so duplicates are
    // rejected before the counterparts are compared.
    row_paths.sort();
    let duplicate = row_paths.windows(2).find_map(|pair| match pair {
        [first, second] if first == second => Some(first.clone()),
        _ => None,
    });
    ensure!(
        duplicate.is_none(),
        "ledger names one manifest twice: {duplicate:?}"
    );
    let missing_rows: Vec<&String> = corpus
        .iter()
        .filter(|path| !row_paths.iter().any(|row| row == *path))
        .collect();
    let missing_files: Vec<&String> = row_paths
        .iter()
        .filter(|path| !corpus.iter().any(|file| file == *path))
        .collect();
    ensure!(
        missing_rows.is_empty(),
        "corpus manifests with no ledger row: {missing_rows:?}"
    );
    ensure!(
        missing_files.is_empty(),
        "ledger rows with no corpus manifest: {missing_files:?}"
    );
    Ok(())
}

/// Every family is non-empty, and each delegation case has its control.
///
/// # Errors
///
/// Returns an error naming a family with no rows, or a delegation case whose
/// control is missing or is not emitted.
pub fn every_family_is_covered(rows: &[Row]) -> Result<()> {
    for family in Family::ALL {
        ensure!(
            rows.iter().any(|row| row.family == family),
            "family {family} has no rows"
        );
    }
    for (delegation, control) in [
        ("del/one_hop", "sel/direct_command"),
        ("del/from_action", "sel/from_action"),
        ("del/serial_deps", "sel/serial_deps"),
    ] {
        ensure_delegation_control(rows, delegation, control)?;
    }
    Ok(())
}

/// Check one delegation row has an emitted control.
fn ensure_delegation_control(rows: &[Row], delegation: &str, control: &str) -> Result<()> {
    let row = find(rows, delegation)?;
    ensure!(
        matches!(
            row.observed,
            crate::ledger::Observed::BackendRejectsDelegation(_)
        ),
        "{delegation} is not observed as a backend delegation rejection"
    );
    let control_row = find(rows, control)?;
    ensure!(
        matches!(control_row.observed, crate::ledger::Observed::Emitted(_)),
        "control {control} for {delegation} is not emitted"
    );
    Ok(())
}

/// The ADR's `### POL-` headings, the policy enum, and the cited policies are
/// the same set.
///
/// # Errors
///
/// Returns an error naming any policy the ADR states that the enumeration does
/// not, any the enumeration states that the ADR does not, and any policy no
/// row cites.
pub fn policy_headings_match_cited_policies(adr_headings: &[String], rows: &[Row]) -> Result<()> {
    let stated: Vec<&str> = adr_headings.iter().map(String::as_str).collect();
    let enumerated: Vec<&str> = Policy::ALL.iter().map(|policy| policy.id()).collect();
    for id in &enumerated {
        ensure!(stated.contains(id), "ADR lacks a `### {id}` heading");
    }
    for id in &stated {
        ensure!(
            Policy::from_id(id).is_some(),
            "ADR states {id}, which the Policy enumeration lacks"
        );
    }
    for policy in Policy::ALL {
        ensure!(
            rows.iter().any(|row| row.intent.policy() == policy),
            "{policy} is not cited by any row"
        );
    }
    Ok(())
}

/// Every `Replace` row's `by` differs from its observation and matches the
/// model; every other lowered row's intent matches the model.
///
/// # Errors
///
/// Returns an error naming the row and the field that disagrees.
pub fn replacement_rows_state_the_policy_outcome(
    rows: &[Row],
    manifest_of: impl Fn(&Row) -> Result<netsuke::ast::NetsukeManifest>,
) -> Result<()> {
    for row in rows {
        check_row_outcome(row, &manifest_of)?;
    }
    Ok(())
}

/// Check one row's recorded intent against the model.
fn check_row_outcome(
    row: &Row,
    manifest_of: &impl Fn(&Row) -> Result<netsuke::ast::NetsukeManifest>,
) -> Result<()> {
    // A row whose manifest does not load has no lowered model to compare.
    // The inequality between a `Replace` row's replacement and its observation
    // is model-independent, so it is checked before a manifest that will not
    // load can skip the row.
    if let Intent::Replace { by, .. } = &row.intent {
        ensure!(
            *by != row.observed,
            "{} is a Replace row whose replacement equals its observation",
            row.id
        );
    }
    let Ok(manifest) = manifest_of(row) else {
        return Ok(());
    };
    let model = selection_model::ModelManifest::from_manifest(&manifest);
    match &row.intent {
        Intent::Replace { by, .. } => {
            check_replacement(row, by, &selection_model::intended_outcome(&model))
        }
        Intent::Preserve(_) | Intent::Hold { .. } => {
            // A `Preserve` or `Hold` row records what lowering does now, so it
            // is checked against the model's observed outcome. A row in either
            // class that reaches a delegating selection is a contradiction:
            // observed delegation is exactly what a `Replace` row records, and
            // `check_preserved` rejects the mismatch.
            check_preserved(row, &selection_model::observed_outcome(&model))
        }
    }
}

/// A `Replace` row must state an outcome different from its observation and
/// equal to the model's intent.
///
/// The model's intent is a delegation rejection for such a row, and nothing
/// else. A row whose model intent is a lowering error or a lowered graph is
/// claiming that delegation is not involved, which contradicts `Replace`.
fn check_replacement(row: &Row, by: &Observed, intended: &IntendedOutcome) -> Result<()> {
    let expected = match intended {
        IntendedOutcome::DelegationUnsupported { .. } => {
            Observed::LowerRejected(crate::ledger::LowerRejection::RuleDelegationUnsupported {
                target: delegation_part(intended, true),
                rule: delegation_part(intended, false),
            })
        }
        IntendedOutcome::Lowered | IntendedOutcome::Error(_) => anyhow::bail!(
            "{} is a Replace row but the model intends {intended:?}",
            row.id
        ),
    };
    ensure!(
        *by == expected,
        "{} records {by:?} but the model intends {expected:?}",
        row.id
    );
    Ok(())
}

/// The target or rule a `DelegationUnsupported` model outcome names.
fn delegation_part(intended: &IntendedOutcome, want_target: bool) -> String {
    match intended {
        IntendedOutcome::DelegationUnsupported { target, rule } => {
            if want_target {
                target.clone()
            } else {
                rule.clone()
            }
        }
        _ => String::new(),
    }
}

/// Every non-`Replace` row must agree with the model's *observed* outcome.
///
/// A `Preserve` row says the observed outcome is the contract, so the model
/// must reproduce it exactly. A `Hold` row says phases 26 and 27 must not
/// change it, so the model must reproduce it too; only the decision that would
/// change it is deferred. Compare the model's observed error, which is what a
/// lowered graph comes from, not its intent.
fn check_preserved(row: &Row, observed: &IntendedOutcome) -> Result<()> {
    let modelled = match observed {
        IntendedOutcome::Lowered => None,
        IntendedOutcome::Error(error) => Some(error.to_lower_rejection()),
        IntendedOutcome::DelegationUnsupported { .. } => anyhow::bail!(
            "{} is not a Replace row but the model reports a selected delegation",
            row.id
        ),
    };
    match (row.observed.clone(), modelled) {
        (Observed::LowerRejected(recorded), Some(computed)) => {
            ensure!(
                recorded == computed,
                "{} records the lowering error {recorded:?} but the model computes {computed:?}",
                row.id
            );
            Ok(())
        }
        (Observed::LowerRejected(recorded), None) => anyhow::bail!(
            "{} records the lowering error {recorded:?} but the model lowers",
            row.id
        ),
        (
            Observed::LoadRejected(_)
            | Observed::Emitted(_)
            | Observed::BackendRejectsDelegation(_),
            None,
        ) => Ok(()),
        (
            Observed::LoadRejected(_)
            | Observed::Emitted(_)
            | Observed::BackendRejectsDelegation(_),
            Some(computed),
        ) => {
            anyhow::bail!(
                "{} records a loaded, non-lowering outcome but the model computes {computed:?}",
                row.id
            )
        }
    }
}

/// No corpus manifest contains placeholder or shell-dialect text (`C-3`).
///
/// # Errors
///
/// Returns an error naming each file and the first offending construct.
pub fn corpus_excludes_placeholder_and_shell_text(sources: &[(String, String)]) -> Result<()> {
    for (path, source) in sources {
        for (needle, reason) in FORBIDDEN {
            if let Some(offset) = find_outside_comment(source, needle) {
                anyhow::bail!("{path} contains {reason} at byte {offset}: {needle:?}");
            }
        }
    }
    Ok(())
}

/// The constructs a corpus manifest may not contain.
///
/// Each is either a placeholder marker in any Jinja spelling or a shell-dialect
/// character, both of which belong to other owners (`C-3`, `REQ-DEFER`).
const FORBIDDEN: &[(&str, &str)] = &[
    ("{{ ins", "a Jinja `ins` marker"),
    ("{{ins", "a Jinja `ins` marker"),
    ("{{ outs", "a Jinja `outs` marker"),
    ("{{outs", "a Jinja `outs` marker"),
    ("{{- ins", "a Jinja `ins` marker"),
    ("{{- outs", "a Jinja `outs` marker"),
    ("$", "a dollar sign"),
    ("`", "a backtick"),
    ("\\", "a backslash"),
    ("<<", "a heredoc operator"),
    ("{{ ins }}", "a Jinja `ins` marker"),
    ("{{ outs }}", "a Jinja `outs` marker"),
];

/// Find a forbidden construct outside a line comment.
///
/// A `#` comment may legitimately mention a marker or a shell character while
/// explaining why it is absent, so the scan skips to the end of that line.
fn find_outside_comment(source: &str, needle: &str) -> Option<usize> {
    let mut offset = 0;
    for line in source.split('\n') {
        if let Some(index) = code_part(line).find(needle) {
            return Some(offset + index);
        }
        offset += line.len() + 1;
    }
    None
}

/// The part of one line before an unquoted `#` comment.
fn code_part(line: &str) -> &str {
    let mut quote: Option<char> = None;
    for (index, character) in line.char_indices() {
        match (quote, character) {
            (None, '"' | '\'') => quote = Some(character),
            (Some(open), close) if close == open => quote = None,
            (None, '#') => return line.get(..index).unwrap_or(line),
            _ => {}
        }
    }
    line
}

/// Find a row by identifier.
fn find<'a>(rows: &'a [Row], id: &str) -> Result<&'a Row> {
    rows.iter()
        .find(|row| row.id == id)
        .with_context(|| format!("no row {id}"))
}

/// The corpus manifest paths, read from the file system.
///
/// # Errors
///
/// Returns an error when the corpus directory cannot be read.
pub fn corpus_paths() -> Result<Vec<String>> {
    let mut paths = Vec::new();
    let root = crate::files::repo_root()?;
    for family in Family::ALL {
        let directory = format!("{}{}", rows::CORPUS_ROOT, family.directory());
        for entry_result in root
            .read_dir(&directory)
            .with_context(|| format!("read corpus directory {directory}"))?
        {
            let entry = entry_result.context("read a corpus directory entry")?;
            let name = entry.file_name()?;
            if let Some(stem) = name.strip_suffix(".yml") {
                paths.push(format!("{directory}/{stem}.yml"));
            }
        }
    }
    paths.sort();
    Ok(paths)
}
