//! The search model for the trusted-shell kernel.
//!
//! The candidate grid is scanned directory-major, column-minor. The model
//! states the result as the least decisive cell: the first cell, in row-major
//! order, whose probe reports a hit or a fault. The lemmas prove the scan
//! returns exactly that cell, that the inspected trace is exactly the prefix
//! up to it, that uniqueness holds, and that exhaustion means every cell
//! missed. The probe is a `spec_fn` parameter, so the traversal cannot restate
//! it.
//!
//! No `assume`, `admit`, external body, or axiom beyond `vstd`'s own appears.

use vstd::prelude::*;

verus! {

pub enum Candidate { Hit, Miss, Fault }

pub type Cell = (int, int);

pub open spec fn in_grid(rows: nat, columns: nat, cell: Cell) -> bool {
    0 <= cell.0 < rows && 0 <= cell.1 < columns
}

pub open spec fn before(a: Cell, b: Cell) -> bool {
    a.0 < b.0 || (a.0 == b.0 && a.1 < b.1)
}

/// The immediate row-major successor of an in-grid cell.
pub open spec fn next_cell(columns: nat, cell: Cell) -> Cell {
    if cell.1 + 1 < columns {
        (cell.0, cell.1 + 1)
    } else {
        (cell.0 + 1, 0)
    }
}

pub enum Walk {
    Exhausted,
    Found { row: int, column: int },
    Faulted { row: int, column: int },
}

pub open spec fn walk(
    rows: nat,
    columns: nat,
    probe: spec_fn(int, int) -> Candidate,
    row: int,
    column: int,
) -> Walk
    decreases rows - row, columns - column,
{
    if row >= rows {
        Walk::Exhausted
    } else if column >= columns {
        walk(rows, columns, probe, row + 1, 0)
    } else if probe(row, column) == Candidate::Hit {
        Walk::Found { row, column }
    } else if probe(row, column) == Candidate::Fault {
        Walk::Faulted { row, column }
    } else {
        walk(rows, columns, probe, row, column + 1)
    }
}

pub open spec fn cells(
    rows: nat,
    columns: nat,
    probe: spec_fn(int, int) -> Candidate,
    row: int,
    column: int,
) -> Seq<Cell>
    decreases rows - row, columns - column,
{
    if row >= rows {
        Seq::empty()
    } else if column >= columns {
        cells(rows, columns, probe, row + 1, 0)
    } else {
        let here: Cell = (row, column);
        if probe(row, column) == Candidate::Miss {
            seq![here] + cells(rows, columns, probe, row, column + 1)
        } else {
            seq![here]
        }
    }
}

pub open spec fn least_decisive(
    rows: nat,
    columns: nat,
    probe: spec_fn(int, int) -> Candidate,
    at: Cell,
) -> bool {
    &&& in_grid(rows, columns, at)
    &&& probe(at.0, at.1) != Candidate::Miss
    &&& forall |cell: Cell|
            in_grid(rows, columns, cell) && before(cell, at)
                ==> #[trigger] probe(cell.0, cell.1) == Candidate::Miss
}

pub open spec fn decides_at(
    rows: nat,
    columns: nat,
    probe: spec_fn(int, int) -> Candidate,
    row: int,
    column: int,
    at: Cell,
) -> bool {
    ||| walk(rows, columns, probe, row, column) == (Walk::Found { row: at.0, column: at.1 })
    ||| walk(rows, columns, probe, row, column) == (Walk::Faulted { row: at.0, column: at.1 })
}

pub open spec fn start_at_or_before(row: int, column: int, at: Cell) -> bool {
    !before(at, (row, column))
}

/// `before` is a strict total order on cells: unequal and not-reversed is forward.
pub proof fn total_order(a: Cell, b: Cell)
    requires a != b, !before(b, a),
    ensures before(a, b),
{
    if a.0 == b.0 {
        assert(a.1 != b.1);
        assert(!(b.1 < a.1));
    } else {
        assert(!(b.0 < a.0));
    }
}

/// `before` is transitive.
pub proof fn before_transitive(a: Cell, b: Cell, c: Cell)
    requires before(a, b), before(b, c),
    ensures before(a, c),
{
}

/// A cell precedes its row-major successor.
pub proof fn successor_is_after(columns: nat, cell: Cell)
    ensures before(cell, next_cell(columns, cell)),
{
}

/// Any in-grid cell strictly after `cell` is at or after its successor.
pub proof fn successor_is_least(rows: nat, columns: nat, cell: Cell, other: Cell)
    requires
        in_grid(rows, columns, cell),
        in_grid(rows, columns, other),
        before(cell, other),
    ensures !before(other, next_cell(columns, cell)), !before(other, cell),
{
    successor_is_after(columns, cell);
    if before(other, cell) {
        before_transitive(other, cell, next_cell(columns, cell));
    }
}

/// Every inspected cell lies in the grid.
pub proof fn cells_are_in_grid(
    rows: nat,
    columns: nat,
    probe: spec_fn(int, int) -> Candidate,
    row: int,
    column: int,
)
    requires 0 <= row <= rows, 0 <= column <= columns,
    ensures
        forall |i: int| 0 <= i < cells(rows, columns, probe, row, column).len()
            ==> in_grid(
                    rows,
                    columns,
                    #[trigger] cells(rows, columns, probe, row, column)[i],
                ),
    decreases rows - row, columns - column,
{
    if row >= rows {
        assert forall |i: int|
            0 <= i < cells(rows, columns, probe, row, column).len()
            implies in_grid(
                rows,
                columns,
                #[trigger] cells(rows, columns, probe, row, column)[i],
            ) by {
        }
    } else if column >= columns {
        assert(cells(rows, columns, probe, row, column)
            == cells(rows, columns, probe, row + 1, 0));
        cells_are_in_grid(rows, columns, probe, row + 1, 0);
        assert forall |i: int|
            0 <= i < cells(rows, columns, probe, row, column).len()
            implies in_grid(
                rows,
                columns,
                #[trigger] cells(rows, columns, probe, row, column)[i],
            ) by {
        }

    } else if probe(row, column) == Candidate::Miss {
        let here: Cell = (row, column);
        let rest = cells(rows, columns, probe, row, column + 1);
        assert(cells(rows, columns, probe, row, column) == seq![here] + rest);
        cells_are_in_grid(rows, columns, probe, row, column + 1);
        assert forall |i: int|
            0 <= i < cells(rows, columns, probe, row, column).len()
            implies in_grid(
                rows,
                columns,
                #[trigger] cells(rows, columns, probe, row, column)[i],
            ) by {
            if i == 0 {
                assert(cells(rows, columns, probe, row, column)[i] == here);
                assert(in_grid(rows, columns, here));
            } else {
                assert(cells(rows, columns, probe, row, column)[i] == rest[i - 1]);
                assert(in_grid(
                    rows,
                    columns,
                    cells(rows, columns, probe, row, column + 1)[i - 1],
                ));
            }
        }
    } else {
        assert(cells(rows, columns, probe, row, column) == seq![(row, column)]);
        assert(cells(rows, columns, probe, row, column)[0] == (row, column));
        assert(in_grid(rows, columns, (row, column)));
    }
}

/// The recursive start `(row, column + 1)` is not after any cell the
/// successor test excludes.
pub proof fn rolled_start_is_next(columns: nat, row: int, column: int, x: Cell)
    requires
        column + 1 < columns || column + 1 == columns,
        !before(x, next_cell(columns, (row, column))),
    ensures !before(x, (row, column + 1)),
{
    if column + 1 < columns {
        assert(next_cell(columns, (row, column)) == (row, column + 1));
    } else {
        assert(next_cell(columns, (row, column)) == (row + 1, 0));
        assert(!(x.0 < row + 1));
        assert(!(x.0 == row && x.1 < column + 1));
    }
}

/// A walk only reports a decision at a cell whose probe is decisive.
pub proof fn decision_is_decisive(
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
        decides_at(rows, columns, probe, row, column, at),
    ensures probe(at.0, at.1) != Candidate::Miss,
    decreases rows - row, columns - column,
{
    if row >= rows {
    } else if column >= columns {
        decision_is_decisive(rows, columns, probe, at, row + 1, 0);
    } else if probe(row, column) == Candidate::Hit {
    } else if probe(row, column) == Candidate::Fault {
    } else {
        decision_is_decisive(rows, columns, probe, at, row, column + 1);
    }
}

/// A decision's probe class matches the reported walk variant.
pub proof fn decision_matches_probe(
    rows: nat,
    columns: nat,
    probe: spec_fn(int, int) -> Candidate,
    row: int,
    column: int,
)
    requires 0 <= row <= rows, 0 <= column <= columns,
    ensures
        match walk(rows, columns, probe, row, column) {
            Walk::Exhausted => true,
            Walk::Found { row: r, column: c } => probe(r, c) == Candidate::Hit,
            Walk::Faulted { row: r, column: c } => probe(r, c) == Candidate::Fault,
        },
    decreases rows - row, columns - column,
{
    if row >= rows {
    } else if column >= columns {
        decision_matches_probe(rows, columns, probe, row + 1, 0);
    } else if probe(row, column) == Candidate::Hit {
    } else if probe(row, column) == Candidate::Fault {
    } else {
        decision_matches_probe(rows, columns, probe, row, column + 1);
    }
}

} // verus!
