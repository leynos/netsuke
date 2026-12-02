//! The relations the mutation-selection contract asserts.
//!
//! Everything here is a statement about what the tool selected, expressed as a
//! violation list rather than as an assertion per property. That shape is what
//! lets the negative controls assert *which* defect was detected: a seeded
//! over-exclusion must produce the over-exclusion violation, not merely a
//! failure of any kind.
//!
//! The contract is relational, not absolute. It never asserts a total, and it
//! never records what the inventory contained. An unrelated mutation appearing
//! or disappearing elsewhere in the file leaves these checks untouched, which
//! is the point: only the designated implementations are pinned.

use anyhow::{Context, Result, ensure};

use super::inventory::{Inventory, Record};
use super::subject::{Kind, Subject};
use crate::mutation_selection::subject;

/// A way the observed selection departs from the contract.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Violation {
    /// A proof-only implementation was selected; it must be read nowhere.
    ProofOnlySelected(String),
    /// A production twin was not selected, so the ordinary lane lost it.
    ProductionTwinMissing(String),
    /// Shared graph logic was not selected.
    SharedMissing(String),
    /// The inventory was empty, so nothing at all was selected.
    ///
    /// This is the strongest form of over-exclusion, and it must be reported
    /// rather than treated as an error: an `impl`-level skip and a file-wide
    /// glob both produce it, and both are defects the contract exists to catch.
    Empty,
    /// A protected subject's mutations differ between the ordinary tree and
    /// the counterfactual, so the exclusion changed more than the proof-only
    /// implementations.
    Diverged(String),
}

impl Violation {
    /// A short, stable description for a failure message.
    #[must_use]
    pub fn describe(&self) -> String {
        match self {
            Self::ProofOnlySelected(label) => {
                format!("proof-only `{label}` is selected but must not be")
            }
            Self::ProductionTwinMissing(label) => {
                format!("production twin `{label}` is not selected")
            }
            Self::SharedMissing(label) => format!("shared logic `{label}` is not selected"),
            Self::Empty => "the inventory is empty, so nothing at all is selected".to_owned(),
            Self::Diverged(label) => format!(
                "`{label}` has different mutations with and without the \
                 exclusions, so they removed more than the proof-only \
                 implementations"
            ),
        }
    }
}

/// The violations of the single-run contract.
///
/// # Errors
///
/// Returns an error when the inventory is empty, which would make every
/// absence assertion vacuous.
pub fn single_run(inventory: &Inventory, subjects: &[Subject]) -> Vec<Violation> {
    let total: usize = inventory
        .by_label
        .iter()
        .map(|(_, records)| records.len())
        .sum();
    if total == 0 {
        return vec![Violation::Empty];
    }
    let mut violations = Vec::new();
    for subject in subjects {
        let records = inventory.of(subject.label);
        match subject.kind {
            Kind::ProofOnly if !records.is_empty() => {
                violations.push(Violation::ProofOnlySelected(subject.label.to_owned()));
            }
            Kind::ProductionTwin if records.is_empty() => {
                violations.push(Violation::ProductionTwinMissing(subject.label.to_owned()));
            }
            Kind::Shared if records.is_empty() => {
                violations.push(Violation::SharedMissing(subject.label.to_owned()));
            }
            _ => {}
        }
    }
    // Mutations outside the designated implementations are deliberately not a
    // violation: the contract pins these implementations, not the file's whole
    // inventory. An unrelated mutation must be free to appear or disappear
    // without failing a check about exclusion.
    violations
}

/// The violations of the counterfactual pair.
///
/// `excluded` is the inventory of the current tree, `unexcluded` the inventory
/// of a copy with the exclusion attributes removed. The relation is:
///
/// - every proof-only implementation contributes a mutation to `unexcluded`,
///   so the exclusions demonstrably hide something;
/// - the two inventories agree, per designated subject, on everything else, so
///   the exclusions demonstrably removed *only* those mutations.
///
/// The second clause is what a broad exclusion breaks: suppressing an entire
/// `impl`, a module, or the file removes protected mutations as well.
///
/// An empty inventory needs no special case: [`single_run`] reports it as
/// [`Violation::Empty`], which is the strongest over-exclusion there is.
#[must_use]
pub fn counterfactual(
    excluded: &Inventory,
    unexcluded: &Inventory,
    subjects: &[Subject],
) -> Vec<Violation> {
    let mut violations = single_run(excluded, subjects);

    for subject in subjects {
        let hidden = unexcluded.of(subject.label);
        let kept = excluded.of(subject.label);
        if subject.kind == Kind::ProofOnly {
            if hidden.is_empty() {
                violations.push(Violation::ProofOnlySelected(format!(
                    "{} (contributing nothing even without its exclusion)",
                    subject.label
                )));
            }
            continue;
        }
        if hidden != kept {
            violations.push(Violation::Diverged(subject.label.to_owned()));
        }
    }
    violations
}

/// Fail unless `violations` is empty, naming every one.
///
/// # Errors
///
/// Returns an error listing each violation.
pub fn require_clean(violations: &[Violation]) -> Result<()> {
    ensure!(
        violations.is_empty(),
        "the mutation-selection contract is violated:\n  {}",
        violations
            .iter()
            .map(Violation::describe)
            .collect::<Vec<_>>()
            .join("\n  ")
    );
    Ok(())
}

/// True when `violations` contains a `ProofOnlySelected` naming `label`.
#[must_use]
pub fn selects_proof_only(violations: &[Violation], label: &str) -> bool {
    violations
        .iter()
        .any(|v| matches!(v, Violation::ProofOnlySelected(name) if name.contains(label)))
}

/// True when `violations` contains a `ProductionTwinMissing` naming `label`.
#[must_use]
pub fn loses_production(violations: &[Violation], label: &str) -> bool {
    violations
        .iter()
        .any(|v| matches!(v, Violation::ProductionTwinMissing(name) if name.contains(label)))
}

/// True when any protected subject is reported missing.
#[must_use]
pub fn loses_protected(violations: &[Violation]) -> bool {
    violations.iter().any(|v| {
        matches!(
            v,
            Violation::ProductionTwinMissing(_) | Violation::SharedMissing(_) | Violation::Empty
        )
    })
}

/// Locate the subjects of `source`, for callers holding the text.
///
/// # Errors
///
/// Returns an error when the subject table does not match the source.
pub fn subjects_of(source: &str) -> Result<Vec<Subject>> {
    subject::locate(source).context("locate the designated implementations")
}

/// The records of `label` in `inventory`.
#[must_use]
pub fn records<'a>(inventory: &'a Inventory, label: &str) -> &'a [Record] {
    inventory.of(label)
}
