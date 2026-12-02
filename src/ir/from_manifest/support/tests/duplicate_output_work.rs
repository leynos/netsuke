//! Deterministic work-count tests for duplicate-output collection.
//!
//! The reported defect was quadratic CPU work, so these tests bound the
//! algorithm's operations rather than its wall-clock time. Under the default
//! keyed hasher, a hash-set scan performs at most one equality check per
//! distinct output in expectation, and the stable comparison sort performs
//! `O(m log m)` comparisons where a quadratic sort performs
//! `m × (m − 1) / 2` on reverse-ordered input. Both bounds are far below the
//! counts the quadratic algorithms produce, so the tests reject those
//! algorithms for their work rather than for timing noise.

use std::cell::Cell;
use std::hash::{Hash, Hasher};
use std::rc::Rc;

use super::super::sort_utils::collect_colliding_outputs;

/// A key that counts equality checks and delegates hashing to its value.
#[derive(Clone)]
struct CountingKey {
    value: String,
    equality_checks: Rc<Cell<usize>>,
}

impl CountingKey {
    /// Build one key sharing `equality_checks` with its siblings.
    fn new(value: String, equality_checks: &Rc<Cell<usize>>) -> Self {
        Self {
            value,
            equality_checks: Rc::clone(equality_checks),
        }
    }
}

impl PartialEq for CountingKey {
    fn eq(&self, other: &Self) -> bool {
        self.equality_checks.set(self.equality_checks.get() + 1);
        self.value == other.value
    }
}

impl Eq for CountingKey {}

impl Hash for CountingKey {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.value.hash(state);
    }
}

/// Compare two keys by value without recording an equality check.
fn compare_values(left: &CountingKey, right: &CountingKey) -> std::cmp::Ordering {
    left.value.cmp(&right.value)
}

/// Membership stays expected-linear when every sibling output is distinct.
///
/// The default `RandomState` keys `SipHash` per set, so distinct keys collide
/// only with negligible probability and an insertion makes no equality check
/// unless a hash collides. The total equality count therefore stays at most
/// one per output in expectation; a quadratic scan makes `n(n-1)/2` checks.
/// An adversarial or broken `Hash` could still force extra checks, so this is
/// an expected-complexity check rather than a worst-case bound.
#[test]
fn sibling_membership_stays_expected_linear_under_random_state_hashing() {
    const OUTPUT_COUNT: usize = 4096;
    // Consecutive integers multiply to an even value, so shifting halves the
    // product exactly without the repository's disallowed division operator.
    const QUADRATIC_CHECKS: usize = (OUTPUT_COUNT * (OUTPUT_COUNT - 1)) >> 1;
    let equality_checks = Rc::new(Cell::new(0));
    let outputs: Vec<CountingKey> = (0..OUTPUT_COUNT)
        .map(|index| CountingKey::new(format!("out/{index:04}.o"), &equality_checks))
        .collect();

    let collisions = collect_colliding_outputs(&outputs, |_| false, compare_values);

    assert!(
        collisions.is_none(),
        "distinct sibling outputs must not be reported as collisions"
    );
    let checks = equality_checks.get();
    assert!(
        checks <= OUTPUT_COUNT,
        concat!(
            "membership must stay expected-linear in the output count; saw {} ",
            "equality checks for {} outputs, while a quadratic scan would ",
            "perform {}"
        ),
        checks,
        OUTPUT_COUNT,
        QUADRATIC_CHECKS
    );
}

/// Diagnostics sort within a linearithmic comparison budget.
#[test]
fn duplicate_diagnostics_sort_with_a_linearithmic_comparison_budget() {
    const COLLISION_COUNT: usize = 1024;
    // Consecutive integers multiply to an even value, so shifting halves the
    // product exactly without the repository's disallowed division operator.
    const QUADRATIC_COMPARISONS: usize = (COLLISION_COUNT * (COLLISION_COUNT - 1)) >> 1;
    let equality_checks = Rc::new(Cell::new(0));
    let outputs: Vec<CountingKey> = (0..COLLISION_COUNT)
        .rev()
        .map(|index| CountingKey::new(format!("out/{index:04}.o"), &equality_checks))
        .collect();
    let comparisons = Cell::new(0);

    let collisions = collect_colliding_outputs(
        &outputs,
        |_| true,
        |left: &CountingKey, right: &CountingKey| {
            comparisons.set(comparisons.get() + 1);
            compare_values(left, right)
        },
    )
    .expect("every indexed output must be reported as a collision");

    let actual: Vec<&str> = collisions.iter().map(|key| key.value.as_str()).collect();
    let expected_values: Vec<String> = (0..COLLISION_COUNT)
        .map(|index| format!("out/{index:04}.o"))
        .collect();
    let expected: Vec<&str> = expected_values.iter().map(String::as_str).collect();
    assert!(
        actual == expected,
        "collisions must be sorted into ascending path order"
    );

    let budget = 4 * COLLISION_COUNT * COLLISION_COUNT.ilog2() as usize;
    let observed = comparisons.get();
    assert!(
        observed <= budget,
        concat!(
            "collision sorting must stay linearithmic; saw {} comparisons ",
            "for {} collisions, budget {}, while insertion sort would ",
            "perform {}"
        ),
        observed,
        COLLISION_COUNT,
        budget,
        QUADRATIC_COMPARISONS
    );
}
