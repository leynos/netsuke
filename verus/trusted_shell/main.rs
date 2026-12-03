//! Probe skeleton for the trusted-shell search proof.
//!
//! This answers `EP-M0` question 4: whether the pinned Verus release accepts
//! the specification style roadmap 11.2.3 needs. The grid, the ordering, and
//! the least-decisive-cell predicate are the ones the full kernel will use; the
//! uniqueness lemma below is the first half of `L-SEARCH-UNIQUE`. The traversal
//! model and the admission lemmas are added by `EP-M2` and `EP-M3a`.
//!
//! The probe is removed before `EP-M1` unless the plan records it as adopted.
//!
//! No `assume`, `admit`, external body, or axiom beyond `vstd`'s own appears.

use vstd::prelude::*;

verus! {

/// Classify one inspected candidate.
pub enum Candidate {
    /// The candidate is a regular executable.
    Hit,
    /// The candidate is absent or unusable.
    Miss,
    /// Inspection failed in a way that stops the search.
    Fault,
}

/// Report whether `cell` names a row of the `n` by `m` candidate grid.
spec fn in_grid(n: nat, m: nat, cell: (int, int)) -> bool {
    0 <= cell.0 < n && 0 <= cell.1 < m
}

/// Order cells by directory first, then by extension column.
spec fn before(a: (int, int), b: (int, int)) -> bool {
    a.0 < b.0 || (a.0 == b.0 && a.1 < b.1)
}

/// State that `at` is the least decisive cell of the grid.
///
/// Decisive means the probe reports `Hit` or `Fault`; every earlier cell must
/// miss. This is the specification the traversal must refine.
spec fn least_decisive(
    n: nat,
    m: nat,
    probe: spec_fn(int, int) -> Candidate,
    at: (int, int),
) -> bool {
    &&& in_grid(n, m, at)
    &&& probe(at.0, at.1) != Candidate::Miss
    &&& forall |cell: (int, int)|
            in_grid(n, m, cell) && before(cell, at)
                ==> #[trigger] probe(cell.0, cell.1) == Candidate::Miss
}

/// Classify the witness grid: miss at (0, 0), miss at (0, 1), hit at (1, 0).
///
/// A `spec_fn` parameter takes a closure value, not a named `spec fn` item, so
/// each call site below passes this logic as a closure literal.
spec fn witness_probe(row: int, column: int) -> Candidate {
    if row == 1 && column == 0 {
        Candidate::Hit
    } else {
        Candidate::Miss
    }
}

/// Prove the least decisive cell, when one exists, is unique.
proof fn decisive_unique(
    n: nat,
    m: nat,
    probe: spec_fn(int, int) -> Candidate,
    a: (int, int),
    b: (int, int),
)
    requires
        least_decisive(n, m, probe, a),
        least_decisive(n, m, probe, b),
    ensures a == b,
{
    if before(a, b) {
        assert(probe(a.0, a.1) == Candidate::Miss);
        assert(probe(a.0, a.1) != Candidate::Miss);
    } else if before(b, a) {
        assert(probe(b.0, b.1) == Candidate::Miss);
        assert(probe(b.0, b.1) != Candidate::Miss);
    } else {
        assert(a.0 == b.0 && a.1 == b.1);
    }
}

/// Exhibit a grid whose least decisive cell is known, so the lemma is not
/// vacuous: a two-by-two grid that misses at (0, 0), misses at (0, 1), and
/// hits at (1, 0).
proof fn non_vacuity_witness() {
    let probe = |row: int, column: int| witness_probe(row, column);
    assert(least_decisive(2, 2, probe, (1, 0)));
    assert(!least_decisive(2, 2, probe, (0, 0)));
    decisive_unique(2, 2, probe, (1, 0), (1, 0));
}

/// Provide the entry point Verus requires; it carries no proof of its own.
fn main() {}

} // verus!