//! The resolution layer that ties admission and search together.
//!
//! A resolution first validates the extension input, and a fault returns
//! before any inspection. Otherwise the search walks the admitted-directory by
//! extension grid, and the reported skip list is the admission record exactly
//! when the search exhausts. The confinement lemma reads the admission
//! contract back out of every inspected cell, and the composed lemma binds the
//! kept and skipped lists to one admission input.
//!
//! An already extended name has one empty suffix (D21), and a zero-entry
//! `Ext::Entries` sequence is closed as a fault because production's parser
//! never produces one; together they keep every walked grid non-empty.
//!
//! No `assume`, `admit`, external body, or axiom beyond `vstd`'s own appears.

use vstd::prelude::*;

verus! {
use crate::admission::{Component, kept_of, kept_ok, skipped_of};
use crate::cells::cells_are_non_empty;
use crate::search::{
    Candidate, Cell, Walk, cells, cells_are_in_grid, decision_matches_probe, in_grid,
    least_decisive, walk,
};
use crate::trace::walk_contract;

pub proof fn resolve_trace_non_empty(
    kept: Seq<int>,
    skipped: Seq<int>,
    ext: Ext,
    extended: bool,
    probe: spec_fn(int, int) -> Candidate,
)
    requires
        !ext_fault(ext),
        kept.len() > 0,
        column_count(ext, extended) > 0,
    ensures resolve(kept, skipped, ext, extended, probe).1.len() > 0,
{
    cells_are_non_empty(
        kept.len() as nat,
        column_count(ext, extended),
        probe,
        0,
        0,
    );
}

/// The extension input, modelled exactly as D9 admits it.
pub enum Ext {
    /// Extensions do not apply on this host family.
    NotApplicable,
    /// The variable is unset; the fixed default applies.
    Unset,
    /// The value violates the grammar; no inspection may start.
    ValueFault,
    /// The normalized entries, never empty.
    Entries(Seq<Seq<u8>>),
}

/// The outcome of one resolution.
pub enum Outcome {
    /// The extension input was rejected before any inspection.
    ExtFault,
    /// The probe hit at the named cell.
    Found { row: int, column: int },
    /// Inspection faulted at the named cell.
    Faulted { row: int, column: int },
    /// Every candidate was inspected and missed.
    Exhausted,
}

/// Report whether the extension input is a typed fault.
///
/// A zero-entry `Ext::Entries` sequence is unrepresentable in production — the
/// parser rejects an empty value — and is closed here as a fault so no walked
/// grid ever has zero columns.
pub open spec fn ext_fault(ext: Ext) -> bool {
    match ext {
        Ext::ValueFault => true,
        Ext::Entries(entries) => entries.len() == 0,
        _ => false,
    }
}

/// Number of extension columns the input yields; never zero.
///
/// An already extended name receives one empty suffix (D21), whatever the
/// extension input holds.
pub open spec fn column_count(ext: Ext, extended: bool) -> nat {
    if extended {
        1
    } else {
        match ext {
            Ext::NotApplicable => 1,
            Ext::ValueFault => 1,
            Ext::Unset => 11,
            Ext::Entries(entries) => entries.len(),
        }
    }
}

pub open spec fn outcome_of(walked: Walk) -> Outcome {
    match walked {
        Walk::Exhausted => Outcome::Exhausted,
        Walk::Found { row, column } => Outcome::Found { row, column },
        Walk::Faulted { row, column } => Outcome::Faulted { row, column },
    }
}

/// Resolve a bare name: outcome, inspected trace, and reported skips.
///
/// A faulted extension input returns before any inspection and reports no
/// trace, which is `L-CLOSED`. The reported skip list is the admission's own
/// skipped list exactly when the search exhausts, which is `L-REPORT`.
pub open spec fn resolve(
    kept: Seq<int>,
    skipped: Seq<int>,
    ext: Ext,
    extended: bool,
    probe: spec_fn(int, int) -> Candidate,
) -> (Outcome, Seq<Cell>, Seq<int>) {
    if ext_fault(ext) {
        (Outcome::ExtFault, Seq::empty(), Seq::empty())
    } else {
        let rows = kept.len() as nat;
        let columns = column_count(ext, extended);
        let walked = walk(rows, columns, probe, 0, 0);
        let trace = cells(rows, columns, probe, 0, 0);
        let reported = match walked {
            Walk::Exhausted => skipped,
            _ => Seq::empty(),
        };
        (outcome_of(walked), trace, reported)
    }
}

/// A faulted extension input is reported before any inspection (`L-CLOSED`).
pub proof fn resolve_closed(
    kept: Seq<int>,
    skipped: Seq<int>,
    ext: Ext,
    extended: bool,
    probe: spec_fn(int, int) -> Candidate,
)
    ensures
        ext_fault(ext) ==> resolve(kept, skipped, ext, extended, probe).0 == Outcome::ExtFault,
        !ext_fault(ext) || resolve(kept, skipped, ext, extended, probe).1.len() == 0,
{
}

/// Every inspected cell lies inside the kept directories (`L-CONFINE`).
pub proof fn resolve_confined(
    components: Seq<Seq<u8>>,
    ok: spec_fn(Seq<u8>) -> bool,
    kept: Seq<int>,
    skipped: Seq<int>,
    ext: Ext,
    extended: bool,
    probe: spec_fn(int, int) -> Candidate,
    index: int,
)
    requires
        kept_ok(components, ok, kept),
        !ext_fault(ext),
        0 <= index < resolve(kept, skipped, ext, extended, probe).1.len(),
    ensures
        ({
            let cell = resolve(kept, skipped, ext, extended, probe).1[index];
            0 <= cell.0 < kept.len()
                && 0 <= cell.1 < column_count(ext, extended)
                && ok(components[kept[cell.0]])
        }),
{
    let rows = kept.len() as nat;
    let columns = column_count(ext, extended);
    let trace = resolve(kept, skipped, ext, extended, probe).1;
    assert(trace == cells(rows, columns, probe, 0, 0));
    decision_matches_probe(rows, columns, probe, 0, 0);
    cells_are_in_grid(rows, columns, probe, 0, 0);
    let cell = trace[index];
    assert(in_grid(rows, columns, cell));
    let kept_index = kept[cell.0];
    assert(0 <= cell.0 < kept.len());
    assert(ok(components[kept_index]));
}

/// An exhausted search reports exactly the admission's skipped indexes
/// (`L-REPORT`).
pub proof fn resolve_report(
    kept: Seq<int>,
    skipped: Seq<int>,
    ext: Ext,
    extended: bool,
    probe: spec_fn(int, int) -> Candidate,
)
    requires !ext_fault(ext),
    ensures
        resolve(kept, skipped, ext, extended, probe).0 == Outcome::Exhausted
            ==> resolve(kept, skipped, ext, extended, probe).2 == skipped,
{
}

/// Resolve directly from one component sequence (`L-REPORT` composition).
///
/// The kept and skipped lists are the admission of the same input, so an
/// exhausted resolution reports that admission's own skipped indexes and a
/// faulted extension input inspects nothing. Confinement is `resolve_confined`,
/// which takes the kept list and the `kept_ok` contract as its premises; this
/// lemma supplies that provenance but does not restate confinement.
pub proof fn resolve_of_admission(
    components: Seq<Component>,
    ok: spec_fn(Component) -> bool,
    ext: Ext,
    extended: bool,
    probe: spec_fn(int, int) -> Candidate,
)
    ensures
        ({
            let kept = kept_of(components, ok);
            let skipped = skipped_of(components, ok);
            let resolved = resolve(kept, skipped, ext, extended, probe);
            &&& (resolved.0 == Outcome::Exhausted ==> resolved.2 == skipped)
            &&& (ext_fault(ext) ==> resolved.1.len() == 0)
        }),
{
    crate::admission::admission_partitions(components, ok);
    let kept = kept_of(components, ok);
    let skipped = skipped_of(components, ok);
    if !ext_fault(ext) {
        resolve_report(kept, skipped, ext, extended, probe);
    }
    resolve_closed(kept, skipped, ext, extended, probe);
}

/// The resolution's outcome refines the search contract (`INV-FIRST`).
pub proof fn resolve_outcome(
    kept: Seq<int>,
    skipped: Seq<int>,
    ext: Ext,
    extended: bool,
    probe: spec_fn(int, int) -> Candidate,
    row: int,
    column: int,
)
    requires
        !ext_fault(ext),
        in_grid(kept.len() as nat, column_count(ext, extended), (row, column)),
    ensures
        (resolve(kept, skipped, ext, extended, probe).0 == Outcome::Found { row, column })
            <==> (least_decisive(kept.len() as nat, column_count(ext, extended), probe, (row, column))
                && probe(row, column) == Candidate::Hit),
        (resolve(kept, skipped, ext, extended, probe).0 == Outcome::Faulted { row, column })
            <==> (least_decisive(kept.len() as nat, column_count(ext, extended), probe, (row, column))
                && probe(row, column) == Candidate::Fault),
        (resolve(kept, skipped, ext, extended, probe).0 == Outcome::Exhausted)
            <==> (forall |cell: Cell|
                    in_grid(kept.len() as nat, column_count(ext, extended), cell)
                        ==> #[trigger] probe(cell.0, cell.1) == Candidate::Miss),
{
    walk_contract(
        kept.len() as nat,
        column_count(ext, extended),
        probe,
        (row, column),
    );
}

} // verus!
