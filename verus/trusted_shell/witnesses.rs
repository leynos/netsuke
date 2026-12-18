//! Witnesses that the kernel's theorems are not vacuous.
//!
//! Each witness exhibits an input the contract classifies: an admission with
//! accepted and rejected positions, a hit at the last cell of a two-by-two
//! grid after three misses, a fault that wins over a later hit, exhaustion, an
//! empty grid, a full resolution whose trace contains an inspection beside a
//! faulted extension input, an already extended name with one empty column,
//! and a zero-entry `Ext::Entries` that closes as a fault.

use vstd::prelude::*;

verus! {
use crate::admission::{Component, admission_partitions, kept_of, skipped_of};
use crate::cells::{cells_are_ascending, cells_are_non_empty};
use crate::resolve::{
    Ext, Outcome, ext_fault, resolve, resolve_outcome, resolve_trace_non_empty,
};
use crate::search::{Candidate, Walk, cells, least_decisive, walk};
use crate::trace::walk_contract;

pub open spec fn selects_ends(component: Component) -> bool {
    component[0] == b'a' || component[0] == b'e'
}

/// Exhibit accepted and decisive inputs, so the theorems are not vacuous.
pub proof fn non_vacuity_witnesses() {
    let components: Seq<Component> = seq![
        seq![b'a'], seq![b'b'], seq![b'c'], seq![b'd'], seq![b'e'],
    ];
    let ends = |component: Component| selects_ends(component);
    admission_partitions(components, ends);
    admission_partitions(components, |component: Component| false);
    assert(selects_ends(seq![b'a']));
    assert(!selects_ends(seq![b'b']));
    assert(selects_ends(seq![b'e']));
    assert(kept_of(components, ends).contains(0));
    assert(kept_of(components, ends).contains(4));
    assert(skipped_of(components, ends).contains(1));
    assert(skipped_of(components, ends).contains(3));
    assert(skipped_of(components, |component: Component| false).contains(0));
    assert(skipped_of(components, |component: Component| false).contains(4));

    // A two-by-two grid that hits at (1, 1) after three misses.
    let hit_last = |r: int, c: int| if r == 1 && c == 1 { Candidate::Hit } else { Candidate::Miss };
    walk_contract(2, 2, hit_last, (1, 1));
    assert(least_decisive(2, 2, hit_last, (1, 1)));
    assert(walk(2, 2, hit_last, 0, 0) == (Walk::Found { row: 1, column: 1 }));
    cells_are_ascending(2, 2, hit_last, 0, 0);
    cells_are_non_empty(2, 2, hit_last, 0, 0);

    // A fault at (0, 1) that wins over a later hit at (1, 1).
    let fault_second = |r: int, c: int| {
        if r == 0 && c == 1 {
            Candidate::Fault
        } else if r == 1 && c == 1 {
            Candidate::Hit
        } else {
            Candidate::Miss
        }
    };
    walk_contract(2, 2, fault_second, (0, 1));
    assert(least_decisive(2, 2, fault_second, (0, 1)));
    assert(walk(2, 2, fault_second, 0, 0) == (Walk::Faulted { row: 0, column: 1 }));

    // Exhaustion: every cell misses.
    let all_miss = |r: int, c: int| Candidate::Miss;
    walk_contract(3, 3, all_miss, (0, 0));
    assert(walk(3, 3, all_miss, 0, 0) == Walk::Exhausted);

    // An empty grid exhausts with an empty trace. Production never searches
    // one — an empty kept list is NoAdmissibleDirectory and a zero-entry
    // Entries sequence is a fault — but the model states the case.
    assert(walk(0, 3, all_miss, 0, 0) == Walk::Exhausted);
    assert(cells(0, 3, all_miss, 0, 0).len() == 0);

    // A full resolution with an inspection trace, and a malformed extension
    // input beside a skipped list.
    let ext = Ext::Entries(seq![seq![b'e'], seq![b'x']]);
    let hit_second = |r: int, c: int| if r == 0 && c == 1 { Candidate::Hit } else { Candidate::Miss };
    let resolved = resolve(seq![0], seq![1, 2], ext, false, hit_second);
    resolve_outcome(seq![0], seq![1, 2], ext, false, hit_second, 0, 1);
    assert(least_decisive(1, 2, hit_second, (0, 1)));
    assert(resolved.0 == (Outcome::Found { row: 0, column: 1 }));
    resolve_trace_non_empty(seq![0], seq![1, 2], ext, false, hit_second);
    assert(resolved.1.len() > 0);
    let faulted = resolve(seq![0], seq![1, 2], Ext::ValueFault, false, hit_second);
    assert(faulted.0 == Outcome::ExtFault);
    assert(faulted.1.len() == 0);

    // An already extended name walks one empty column (D21).
    let hit_first = |r: int, c: int| if r == 0 && c == 0 { Candidate::Hit } else { Candidate::Miss };
    let extended = resolve(seq![0], Seq::empty(), ext, true, hit_first);
    resolve_outcome(seq![0], Seq::empty(), ext, true, hit_first, 0, 0);
    assert(extended.0 == (Outcome::Found { row: 0, column: 0 }));

    // A zero-entry Entries sequence closes as a fault before inspection.
    assert(ext_fault(Ext::Entries(Seq::empty())));
    let empty_entries = resolve(seq![0], seq![1], Ext::Entries(Seq::empty()), false, hit_first);
    assert(empty_entries.0 == Outcome::ExtFault);
    assert(empty_entries.1.len() == 0);
}

} // verus!
