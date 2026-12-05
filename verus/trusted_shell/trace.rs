//! The trace and exactness lemmas for the trusted-shell search.
//!
//! These lemmas relate the walk to the inspected trace: the trace is exactly
//! the row-major prefix up to and including the decisive cell, it is strictly
//! ascending, an exhausted walk inspects every cell, and the walk's outcome is
//! the least decisive cell. They build on the model in `search`.

use vstd::prelude::*;

verus! {

use crate::search::*;

/// Prove the inspection list is exactly the row-major prefix `[start, at]`,
/// every inspected cell before `at` misses, and the decision is decisive.
pub proof fn walk_inspects_exactly(
    rows: nat,
    columns: nat,
    probe: spec_fn(int, int) -> Candidate,
    at: Cell,
    row: int,
    column: int,
)
    requires
        0 <= row <= rows,
        0 <= column <= columns,
        in_grid(rows, columns, at),
        decides_at(rows, columns, probe, row, column, at),
        start_at_or_before(row, column, at),
    ensures
        forall |i: int| 0 <= i < cells(rows, columns, probe, row, column).len()
            ==> !before(#[trigger] cells(rows, columns, probe, row, column)[i], (row, column))
                && !before(at, #[trigger] cells(rows, columns, probe, row, column)[i]),
        forall |x: Cell| in_grid(rows, columns, x)
            && !before(x, (row, column)) && !before(at, x)
            ==> cells(rows, columns, probe, row, column).contains(x),
        forall |i: int| 0 <= i < cells(rows, columns, probe, row, column).len()
            && before(#[trigger] cells(rows, columns, probe, row, column)[i], at)
            ==> probe(
                    #[trigger] cells(rows, columns, probe, row, column)[i].0,
                    #[trigger] cells(rows, columns, probe, row, column)[i].1,
                ) == Candidate::Miss,
        probe(at.0, at.1) != Candidate::Miss,
    decreases rows - row, columns - column,
{
    broadcast use vstd::seq_lib::lemma_seq_concat_contains_all_elements;
    broadcast use vstd::seq_lib::lemma_seq_contains;
    broadcast use vstd::seq_lib::lemma_seq_contains_after_push;
    decision_is_decisive(rows, columns, probe, at, row, column);
    if row >= rows {
    } else if column >= columns {
        walk_inspects_exactly(rows, columns, probe, at, row + 1, 0);
    } else if probe(row, column) == Candidate::Hit {
    } else if probe(row, column) == Candidate::Fault {
    } else {
        let here: Cell = (row, column);
        let rest = cells(rows, columns, probe, row, column + 1);
        let all = cells(rows, columns, probe, row, column);
        assert(all == seq![here] + rest);
        walk_inspects_exactly(rows, columns, probe, at, row, column + 1);
        cells_are_in_grid(rows, columns, probe, row, column + 1);
        assert(here != at) by {
            if here == at {
                assert(probe(at.0, at.1) == Candidate::Miss);
            }
        }
        assert forall |i: int| 0 <= i < all.len()
            implies !before(#[trigger] all[i], here) && !before(at, #[trigger] all[i]) by {
            if i == 0 {
                assert(all[i] == here);
            } else {
                assert(all[i] == rest[i - 1]);
                successor_is_least(rows, columns, here, rest[i - 1]);
            }
        }
        assert forall |x: Cell| in_grid(rows, columns, x)
            && !before(x, here) && !before(at, x)
            implies all.contains(x) by {
            if x == here {
                assert(seq![here].contains(x));
            } else {
                assert(before(here, x)) by {
                    total_order(here, x);
                }
                successor_is_least(rows, columns, here, x);
                rolled_start_is_next(columns, row, column, x);
            }
        }
        assert forall |i: int| 0 <= i < all.len() && before(#[trigger] all[i], at)
            implies probe(all[i].0, all[i].1) == Candidate::Miss by {
            if i == 0 {
                assert(all[i] == here);
            }
        }
    }
}

/// A walk from the grid's start reports exactly its least decisive cell.
pub proof fn walked_decision_is_least(
    rows: nat,
    columns: nat,
    probe: spec_fn(int, int) -> Candidate,
    at: Cell,
)
    requires
        in_grid(rows, columns, at),
        decides_at(rows, columns, probe, 0, 0, at),
    ensures least_decisive(rows, columns, probe, at),
{
    walk_inspects_exactly(rows, columns, probe, at, 0, 0);
    assert forall |cell: Cell| in_grid(rows, columns, cell) && before(cell, at)
        implies #[trigger] probe(cell.0, cell.1) == Candidate::Miss by {
        assert(!before(cell, (0, 0)));
        assert(!before(at, cell));
    }
}

/// From a start at or before `at`, the walk decides at `at`.
pub proof fn walk_decides_at(
    rows: nat,
    columns: nat,
    probe: spec_fn(int, int) -> Candidate,
    at: Cell,
    row: int,
    column: int,
)
    requires
        least_decisive(rows, columns, probe, at),
        0 <= row <= rows,
        0 <= column <= columns,
        start_at_or_before(row, column, at),
    ensures
        match probe(at.0, at.1) {
            Candidate::Hit => walk(rows, columns, probe, row, column)
                == (Walk::Found { row: at.0, column: at.1 }),
            Candidate::Fault => walk(rows, columns, probe, row, column)
                == (Walk::Faulted { row: at.0, column: at.1 }),
            Candidate::Miss => false,
        },
    decreases rows - row, columns - column,
{
    if row >= rows {
        assert(in_grid(rows, columns, at));
    } else if column >= columns {
        assert(!before(at, (row + 1, 0))) by {
            if at.0 == row {
                assert(at.1 < columns);
            }
        }
        walk_decides_at(rows, columns, probe, at, row + 1, 0);
    } else if row == at.0 && column == at.1 {
    } else {
        assert(before((row, column), at)) by {
            assert(!before(at, (row, column)));
            if row == at.0 {
                assert(column < at.1 || column > at.1);
            }
        }
        assert(in_grid(rows, columns, (row, column)));
        assert(probe(row, column) == Candidate::Miss);
        assert(!before(at, (row, column + 1))) by {
            if at.0 == row {
                assert(column < at.1);
            } else {
                assert(at.0 > row);
            }
        }
        walk_decides_at(rows, columns, probe, at, row, column + 1);
    }
}

/// An exhausted walk inspects every in-grid cell at or after the start.
pub proof fn exhausted_inspects_everything(
    rows: nat,
    columns: nat,
    probe: spec_fn(int, int) -> Candidate,
    row: int,
    column: int,
)
    requires
        0 <= row <= rows,
        0 <= column <= columns,
        walk(rows, columns, probe, row, column) == Walk::Exhausted,
    ensures
        forall |x: Cell| in_grid(rows, columns, x) && !before(x, (row, column))
            ==> cells(rows, columns, probe, row, column).contains(x),
        forall |i: int| 0 <= i < cells(rows, columns, probe, row, column).len()
            ==> probe(
                    #[trigger] cells(rows, columns, probe, row, column)[i].0,
                    #[trigger] cells(rows, columns, probe, row, column)[i].1,
                ) == Candidate::Miss,
    decreases rows - row, columns - column,
{
    broadcast use vstd::seq_lib::lemma_seq_concat_contains_all_elements;
    broadcast use vstd::seq_lib::lemma_seq_contains;
    broadcast use vstd::seq_lib::lemma_seq_contains_after_push;
    if row >= rows {
    } else if column >= columns {
        exhausted_inspects_everything(rows, columns, probe, row + 1, 0);
    } else {
        let here: Cell = (row, column);
        if probe(row, column) == Candidate::Hit {
            assert(walk(rows, columns, probe, row, column)
                == (Walk::Found { row, column }));
        } else if probe(row, column) == Candidate::Fault {
            assert(walk(rows, columns, probe, row, column)
                == (Walk::Faulted { row, column }));
        }
        assert(probe(row, column) == Candidate::Miss);
        let rest = cells(rows, columns, probe, row, column + 1);
        let all = cells(rows, columns, probe, row, column);
        assert(all == seq![here] + rest);
        exhausted_inspects_everything(rows, columns, probe, row, column + 1);
        assert forall |x: Cell| in_grid(rows, columns, x) && !before(x, here)
            implies all.contains(x) by {
            if x == here {
                assert(seq![here].contains(x));
            } else {
                assert(before(here, x)) by {
                    total_order(here, x);
                }
                successor_is_least(rows, columns, here, x);
                rolled_start_is_next(columns, row, column, x);
            }
        }
        assert forall |i: int| 0 <= i < all.len()
            implies probe(#[trigger] all[i].0, #[trigger] all[i].1) == Candidate::Miss by {
            if i == 0 {
                assert(all[i] == here);
            }
        }
    }
}

/// If every in-grid cell misses, the walk exhausts.
pub proof fn all_miss_exhausts(
    rows: nat,
    columns: nat,
    probe: spec_fn(int, int) -> Candidate,
    row: int,
    column: int,
)
    requires
        0 <= row <= rows,
        0 <= column <= columns,
        forall |cell: Cell|
            in_grid(rows, columns, cell) ==> #[trigger] probe(cell.0, cell.1) == Candidate::Miss,
    ensures walk(rows, columns, probe, row, column) == Walk::Exhausted,
    decreases rows - row, columns - column,
{
    if row >= rows {
    } else if column >= columns {
        all_miss_exhausts(rows, columns, probe, row + 1, 0);
    } else {
        assert(in_grid(rows, columns, (row, column)));
        assert(probe(row, column) == Candidate::Miss);
        all_miss_exhausts(rows, columns, probe, row, column + 1);
    }
}

/// State the complete first-decisive-cell contract as three biconditionals.
pub proof fn walk_contract(
    rows: nat,
    columns: nat,
    probe: spec_fn(int, int) -> Candidate,
    at: Cell,
)
    requires in_grid(rows, columns, at),
    ensures
        (walk(rows, columns, probe, 0, 0) == (Walk::Found { row: at.0, column: at.1 }))
            <==> (least_decisive(rows, columns, probe, at)
                && probe(at.0, at.1) == Candidate::Hit),
        (walk(rows, columns, probe, 0, 0) == (Walk::Faulted { row: at.0, column: at.1 }))
            <==> (least_decisive(rows, columns, probe, at)
                && probe(at.0, at.1) == Candidate::Fault),
        (walk(rows, columns, probe, 0, 0) == Walk::Exhausted)
            <==> (forall |cell: Cell|
                    in_grid(rows, columns, cell)
                        ==> #[trigger] probe(cell.0, cell.1) == Candidate::Miss),
{
    decision_matches_probe(rows, columns, probe, 0, 0);
    if walk(rows, columns, probe, 0, 0) == (Walk::Found { row: at.0, column: at.1 }) {
        walked_decision_is_least(rows, columns, probe, at);
        assert(probe(at.0, at.1) == Candidate::Hit);
    }
    if walk(rows, columns, probe, 0, 0) == (Walk::Faulted { row: at.0, column: at.1 }) {
        walked_decision_is_least(rows, columns, probe, at);
        assert(probe(at.0, at.1) == Candidate::Fault);
    }
    if least_decisive(rows, columns, probe, at) && probe(at.0, at.1) == Candidate::Hit {
        walk_decides_at(rows, columns, probe, at, 0, 0);
    }
    if least_decisive(rows, columns, probe, at) && probe(at.0, at.1) == Candidate::Fault {
        walk_decides_at(rows, columns, probe, at, 0, 0);
    }
    if walk(rows, columns, probe, 0, 0) == Walk::Exhausted {
        exhausted_inspects_everything(rows, columns, probe, 0, 0);
    }
    if forall |cell: Cell|
        in_grid(rows, columns, cell) ==> #[trigger] probe(cell.0, cell.1) == Candidate::Miss
    {
        all_miss_exhausts(rows, columns, probe, 0, 0);
    }
}

} // verus!
