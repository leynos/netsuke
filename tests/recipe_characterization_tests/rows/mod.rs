//! The corpus ledger: every row, and lookup by identifier.
//!
//! Rows are grouped by corpus family, one file per family. [`ROWS`] is the
//! whole table and [`lookup`], [`lookup_by_path`], and [`family_of_path`] are
//! the only accessors, so the file-driven runner and the contract tests cannot
//! drift apart.
//!
//! The `const fn` helpers below build a [`Lowered`] with the smallest shape a
//! row needs, so a row states its intent rather than restating defaults.

use std::sync::LazyLock;

use anyhow::{Context, Result, ensure};

use crate::{
    ledger::{Lowered, Row},
    observation::{EdgeFact, EdgeFlags, RecipeFact},
};

mod cycles;
mod delegation;
mod dependency_only;
mod duplicates;
mod missing;
mod selection;
mod variants;

/// Every ledger row, flattened from the per-family blocks.
///
/// Family blocks follow the corpus directory order, and each block is sorted by
/// identifier so a review diff shows an insertion where the alphabet puts it.
///
/// A `LazyLock` rather than a `const`, because stable Rust cannot concatenate
/// arrays of differing length in a const context. The table is built once and
/// is immutable afterwards, so the cost is a single allocation per test process.
static ROWS: LazyLock<Vec<Row>> = LazyLock::new(|| {
    [
        selection::rows(),
        missing::rows(),
        delegation::rows(),
        cycles::rows(),
        duplicates::rows(),
        dependency_only::rows(),
        variants::rows(),
    ]
    .concat()
});

/// Every ledger row.
#[must_use]
pub fn all() -> &'static [Row] {
    &ROWS
}

/// Build one edge with the defaults every corpus row shares.
pub fn edge(outputs: &[&str], recipe: RecipeFact) -> EdgeFact {
    EdgeFact {
        outputs: owned(outputs),
        recipe,
        description: None,
        inputs: Vec::new(),
        implicit_deps: Vec::new(),
        order_only_deps: Vec::new(),
        flags: EdgeFlags {
            phony: false,
            always: false,
            serial: false,
        },
        action_group: 0,
    }
}

/// Own a slice of string literals, as every row's fact list needs.
#[must_use]
pub fn owned(items: &[&str]) -> Vec<String> {
    items.iter().map(|item| (*item).to_owned()).collect()
}

/// Set an edge's description.
#[must_use]
pub fn described(mut fact: EdgeFact, description: &str) -> EdgeFact {
    fact.description = Some(description.to_owned());
    fact
}

/// Set an edge's explicit inputs.
#[must_use]
pub fn with_inputs(mut fact: EdgeFact, inputs: &[&str]) -> EdgeFact {
    fact.inputs = owned(inputs);
    fact
}

/// Set an edge's implicit dependencies.
#[must_use]
pub fn with_deps(mut fact: EdgeFact, deps: &[&str]) -> EdgeFact {
    fact.implicit_deps = owned(deps);
    fact
}

/// Mark an edge phony.
#[must_use]
pub fn phony(mut fact: EdgeFact) -> EdgeFact {
    fact.flags.phony = true;
    fact
}

/// Mark an edge as always running.
#[must_use]
pub fn always(mut fact: EdgeFact) -> EdgeFact {
    fact.flags.always = true;
    fact
}

/// Mark an edge's dependencies as serial.
#[must_use]
pub fn serial(mut fact: EdgeFact) -> EdgeFact {
    fact.flags.serial = true;
    fact
}

/// Put an edge in an explicit action group.
#[must_use]
pub fn group(mut fact: EdgeFact, action_group: u8) -> EdgeFact {
    fact.action_group = action_group;
    fact
}

/// A successfully emitted graph.
pub fn emitted(edges: Vec<EdgeFact>) -> crate::ledger::Observed {
    crate::ledger::Observed::Emitted(Lowered {
        edges,
        defaults: Vec::new(),
    })
}

/// A successfully emitted graph with default targets.
pub fn emitted_defaulting(edges: Vec<EdgeFact>, defaults: &[&str]) -> crate::ledger::Observed {
    crate::ledger::Observed::Emitted(Lowered {
        edges,
        defaults: owned(defaults),
    })
}

/// A graph that lowered but cannot be emitted because an action delegates.
pub fn backend_rejects(edges: Vec<EdgeFact>) -> crate::ledger::Observed {
    crate::ledger::Observed::BackendRejectsDelegation(Lowered {
        edges,
        defaults: Vec::new(),
    })
}

/// A delegating graph that also carries default targets.
pub fn backend_rejects_defaulting(
    edges: Vec<EdgeFact>,
    defaults: &[&str],
) -> crate::ledger::Observed {
    crate::ledger::Observed::BackendRejectsDelegation(Lowered {
        edges,
        defaults: owned(defaults),
    })
}

/// Find a row by its identifier.
///
/// # Errors
///
/// Returns an error when no row has that identifier.
pub fn lookup(id: &str) -> Result<&'static Row> {
    ROWS.iter()
        .find(|row| row.id == id)
        .with_context(|| format!("no ledger row for identifier {id}"))
}

/// Find a row by the corpus manifest path the runner supplied.
///
/// # Errors
///
/// Returns an error when the path is outside the corpus root or names no row.
pub fn lookup_by_path(path: &str) -> Result<&'static Row> {
    lookup(identifier_of_path(path)?)
}

/// Strip everything up to and including the corpus root, and the `.yml`
/// extension, from a manifest path.
///
/// `rstest`'s `#[files]` attribute yields an absolute path, so the corpus root
/// is located wherever it sits in the path rather than required as a prefix.
/// The corpus root is distinctive enough that a false match is not credible,
/// and the `.yml` and family checks still reject a path that is not a corpus
/// manifest.
///
/// # Errors
///
/// Returns an error when the path names no corpus manifest.
pub fn identifier_of_path(path: &str) -> Result<&str> {
    let normalised = path.replace('\\', "/");
    let marker = CORPUS_ROOT;
    let (_, after_root) = normalised
        .split_once(marker)
        .with_context(|| format!("{path} is outside {marker}"))?;
    let identifier = after_root
        .strip_suffix(".yml")
        .with_context(|| format!("{path} is not a .yml manifest"))?;
    ensure!(
        !identifier.is_empty(),
        "{path} names the corpus root itself"
    );
    // The returned slice borrows `normalised`, which dies at the end of this
    // function, so re-derive the same suffix from the caller's `path`. The
    // separators are ASCII and unaffected by the backslash replacement, so the
    // split points agree.
    let (_, from_path) = path
        .split_once(marker)
        .with_context(|| format!("{path} is outside {marker}"))?;
    from_path
        .strip_suffix(".yml")
        .with_context(|| format!("{path} is not a .yml manifest"))
}

/// The corpus root, relative to the repository root.
pub const CORPUS_ROOT: &str = "tests/data/recipe_characterization/";
