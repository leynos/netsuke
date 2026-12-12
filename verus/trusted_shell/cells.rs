//! Ordering and non-emptiness lemmas for the inspected trace.
//!
//! The inspected cells are strictly ascending in row-major order and never lie
//! before the walk's start, and a walk that starts inside the grid inspects at
//! least one cell. These support the trace contract in `trace`.

use vstd::prelude::*;

verus! {

use crate::search::*;

/// Every inspected cell is at or after the walk's start.
pub proof fn cells_after_start(
    rows: nat,
    columns: nat,
    probe: spec_fn(int, int) -> Candidate,
    row: int,
    column: int,
)
    requires 0 <= row <= rows, 0 <= column <= columns,
    ensures
        forall |i: int| 0 <= i < cells(rows, columns, probe, row, column).len()
            ==> !before(
                    #[trigger] cells(rows, columns, probe, row, column)[i],
                    (row, column),
                ),
    decreases rows - row, columns - column,
{
    if row >= rows {
    } else if column >= columns {
        assert(cells(rows, columns, probe, row, column)
            == cells(rows, columns, probe, row + 1, 0));
        cells_after_start(rows, columns, probe, row + 1, 0);
    } else if probe(row, column) == Candidate::Miss {
        let here: Cell = (row, column);
        let rest = cells(rows, columns, probe, row, column + 1);
        let all = cells(rows, columns, probe, row, column);
        assert(all == seq![here] + rest);
        assert(before(here, (row, column + 1)));
        cells_after_start(rows, columns, probe, row, column + 1);
        assert forall |i: int| 0 <= i < all.len()
            implies !before(#[trigger] all[i], here) by {
            if i == 0 {
                assert(all[i] == here);
            } else {
                assert(all[i] == rest[i - 1]);
                assert(!before(rest[i - 1], (row, column + 1)));
                if before(rest[i - 1], here) {
                    assert(before(here, (row, column + 1)));
                    before_transitive(rest[i - 1], here, (row, column + 1));
                }
            }
        }
    } else {
        assert(cells(rows, columns, probe, row, column) == seq![(row, column)]);
    }
}

/// The inspected trace is strictly ascending (`L-SEARCH-TRACE`).
pub proof fn cells_are_ascending(
    rows: nat,
    columns: nat,
    probe: spec_fn(int, int) -> Candidate,
    row: int,
    column: int,
)
    requires 0 <= row <= rows, 0 <= column <= columns,
    ensures
        forall |i: int, j: int|
            0 <= i < j < cells(rows, columns, probe, row, column).len()
                ==> before(
                    #[trigger] cells(rows, columns, probe, row, column)[i],
                    #[trigger] cells(rows, columns, probe, row, column)[j],
                ),
    decreases rows - row, columns - column,
{
    if row >= rows {
    } else if column >= columns {
        assert(cells(rows, columns, probe, row, column)
            == cells(rows, columns, probe, row + 1, 0));
        cells_are_ascending(rows, columns, probe, row + 1, 0);
    } else if probe(row, column) == Candidate::Miss {
        let here: Cell = (row, column);
        let rest = cells(rows, columns, probe, row, column + 1);
        let all = cells(rows, columns, probe, row, column);
        assert(all == seq![here] + rest);
        assert(before(here, (row, column + 1)));
        cells_are_ascending(rows, columns, probe, row, column + 1);
        cells_after_start(rows, columns, probe, row, column + 1);
        assert forall |i: int, j: int| 0 <= i < j < all.len()
            implies before(#[trigger] all[i], #[trigger] all[j]) by {
            if i == 0 {
                assert(all[i] == here);
                assert(all[j] == rest[j - 1]);
                assert(!before(rest[j - 1], here));
                assert(rest[j - 1] != here) by {
                    if rest[j - 1] == here {
                        assert(!before(here, (row, column + 1)));
                        assert(before(here, (row, column + 1)));
                    }
                }
                total_order(here, rest[j - 1]);
            } else {
                assert(all[i] == rest[i - 1]);
                assert(all[j] == rest[j - 1]);
            }
        }
    } else {
        assert(cells(rows, columns, probe, row, column) == seq![(row, column)]);
    }
}

pub proof fn cells_are_non_empty(
    rows: nat,
    columns: nat,
    probe: spec_fn(int, int) -> Candidate,
    row: int,
    column: int,
)
    requires 0 <= row < rows, 0 <= column < columns,
    ensures cells(rows, columns, probe, row, column).len() > 0,
{
    if probe(row, column) == Candidate::Miss {
        assert(cells(rows, columns, probe, row, column)
            == seq![(row, column)] + cells(rows, columns, probe, row, column + 1));
    } else {
        assert(cells(rows, columns, probe, row, column) == seq![(row, column)]);
    }
}

} // verus!
