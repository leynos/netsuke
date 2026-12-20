//! The wider ordinary-mutation exclusion guarantee, observed end to end.
//!
//! The narrow contract in [`super::checks`] pins fourteen designated
//! implementations. This one asks the question that contract cannot: over the
//! tool's whole corpus, does any *effective* exclusion suppress a mutation the
//! ordinary build can judge?
//!
//! The observation is a difference between two inventories produced by the
//! pinned tool, followed by one compiler verdict:
//!
//! 1. Enumerate the corpus with every exclusion neutralized. Item-level
//!    `mutants::skip` attributes are renamed in a disposable copy;
//!    [`super::exclusions`] does that without moving a coordinate.
//! 2. Enumerate the same corpus with the lane's own exclusion arguments.
//! 3. Subtract, by source coordinate.
//! 4. Replace the body of every item that lost a mutation with a call to a
//!    nonexistent name, and run the ordinary compiler.
//!
//! A successful compile proves every suppressed item is absent from the
//! ordinary build. A failed compile that names one of those items is the
//! violation, and it names the file and the suppressed mutation's coordinates.
//! A failed compile that names none of them is an observation error, never
//! evidence.
//!
//! A second, library-target probe seeds one extra whole-file exclusion for an
//! ordinary library module. That seed must produce its own violation, which is
//! what proves the observation can fail rather than passing vacuously. Keeping
//! the seed in its own probe stops a seeded finding from masking an unrelated
//! failure, or a target the main build never reached.

use anyhow::{Result, ensure};

mod budget;
mod observation;

pub use observation::observe;

/// One compiled item whose mutation an exclusion suppressed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Violation {
    /// Repository-relative file.
    pub file: String,
    /// The item's identifier.
    pub label: String,
    /// Line of the first suppressed mutation in the item.
    pub line: usize,
    /// Column of the first suppressed mutation in the item.
    pub column: usize,
    /// How many mutations the exclusion suppressed in this item.
    pub mutations: usize,
}

impl Violation {
    /// A short, stable description for a failure message.
    #[must_use]
    pub fn describe(&self) -> String {
        format!(
            concat!(
                "{}:{}:{}: the exclusion suppresses {} mutation(s) in `{}`, which the ",
                "ordinary build compiles and can judge",
            ),
            self.file, self.line, self.column, self.mutations, self.label
        )
    }
}

/// The evidence gathered by one run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outcome {
    /// Items the effective lane suppresses although the compiler compiles them.
    pub violations: Vec<Violation>,
    /// The ordinary production file seeded as an extra whole-file exclusion.
    pub seeded_file: String,
    /// The seeded exclusion's findings, which must not be empty.
    pub seeded_violations: Vec<Violation>,
}

/// Fail unless the effective lane suppresses nothing the ordinary build compiles.
///
/// # Errors
///
/// Returns an error listing every violation.
pub fn require_clean(violations: &[Violation]) -> Result<()> {
    ensure!(
        violations.is_empty(),
        "the wider exclusion guarantee is violated:\n  {}",
        violations
            .iter()
            .map(Violation::describe)
            .collect::<Vec<_>>()
            .join("\n  ")
    );
    Ok(())
}

/// Fail unless the seeded over-broad exclusion was rejected for its own reason.
///
/// # Errors
///
/// Returns an error when the seed produced no compiled-scope finding, or when a
/// finding does not name the seeded file and a mutation coordinate in it.
pub fn require_seeded_rejected(outcome: &Outcome) -> Result<()> {
    ensure!(
        !outcome.seeded_violations.is_empty(),
        "seeding a whole-file exclusion for {} produced no compiled-scope \
         finding, so the observation cannot fail and proves nothing",
        outcome.seeded_file
    );
    for violation in &outcome.seeded_violations {
        ensure!(
            violation.file == outcome.seeded_file,
            "a seeded finding must name {}, got {:?}",
            outcome.seeded_file,
            violation
        );
        ensure!(
            violation.line >= 1 && violation.column >= 1,
            "a seeded finding must carry a mutation coordinate, got {violation:?}"
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests;
