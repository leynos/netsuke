//! Deterministic operation-count tests for duplicate-output collection.
//!
//! The reported defect was quadratic CPU work, so these tests bound the
//! algorithm's operations rather than its wall-clock time. An injected
//! deterministic hasher makes the membership equality count reproducible;
//! production keeps the keyed `RandomState`. For the fixed 4,096-key input,
//! the aggregate equality count is at most 4,096, and the stable comparison
//! sort performs `O(m log m)` comparisons where a quadratic sort performs
//! `m × (m − 1) / 2` on reverse-ordered input. Both bounds are far below the
//! counts the quadratic algorithms produce, so the tests reject those
//! algorithms for their work rather than for timing noise. A property test
//! compares the shipped collector with a quadratic reference scan over
//! generated small alphabets.

use std::cell::Cell;
use std::collections::HashSet;
use std::hash::{BuildHasherDefault, Hash, Hasher};
use std::rc::Rc;

use proptest::prelude::*;

use super::super::sort_utils::collect_colliding_outputs;

/// A deterministic hasher that returns the key's precomputed hash unchanged.
#[derive(Default)]
struct TestHasher(u64);

impl Hasher for TestHasher {
    fn finish(&self) -> u64 {
        self.0
    }

    fn write(&mut self, bytes: &[u8]) {
        for byte in bytes {
            self.0 = self.0.wrapping_mul(31).wrapping_add(u64::from(*byte));
        }
    }

    fn write_u64(&mut self, value: u64) {
        self.0 = value;
    }
}

/// A key that counts equality checks and hashes through a precomputed value.
#[derive(Clone)]
struct CountingKey {
    value: String,
    hash: u64,
    equality_checks: Rc<Cell<usize>>,
}

impl CountingKey {
    /// Build one key sharing `equality_checks` with its siblings.
    fn new(value: String, hash: u64, equality_checks: &Rc<Cell<usize>>) -> Self {
        Self {
            value,
            hash,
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
        state.write_u64(self.hash);
    }
}

/// Mix a test index into a well-spread hasher input.
fn deterministic_hash(index: usize) -> u64 {
    let seed = u64::try_from(index).expect("a test index fits in u64");
    let first = seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let second = (first ^ (first >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    let third = (second ^ (second >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    third ^ (third >> 31)
}

/// Compare two keys by value without recording an equality check.
fn compare_values(left: &CountingKey, right: &CountingKey) -> std::cmp::Ordering {
    left.value.cmp(&right.value)
}

/// Membership stays linear when every sibling output is distinct.
///
/// The helper accepts its set hasher so this test injects a deterministic one
/// and makes the equality count reproducible; production passes `RandomState`.
/// Hashbrown compares candidates only where control fingerprints match, so an
/// occasional equality check is normal even when full hashes differ. The bound
/// therefore allows one check per output, while a quadratic scan makes
/// `n(n-1)/2` checks. The production guarantee remains expected-time because
/// an adversarial `Hash` could force more collisions.
#[test]
fn sibling_membership_stays_linear_under_a_deterministic_hasher() {
    const OUTPUT_COUNT: usize = 4096;
    // Consecutive integers multiply to an even value, so shifting halves the
    // product exactly without the repository's disallowed division operator.
    const QUADRATIC_CHECKS: usize = (OUTPUT_COUNT * (OUTPUT_COUNT - 1)) >> 1;
    let equality_checks = Rc::new(Cell::new(0));
    let outputs: Vec<CountingKey> = (0..OUTPUT_COUNT)
        .map(|index| {
            CountingKey::new(
                format!("out/{index:04}.o"),
                deterministic_hash(index),
                &equality_checks,
            )
        })
        .collect();

    let collisions = collect_colliding_outputs(
        &outputs,
        |_| false,
        compare_values,
        BuildHasherDefault::<TestHasher>::default(),
    );

    assert!(
        collisions.is_none(),
        "distinct sibling outputs must not be reported as collisions"
    );
    let checks = equality_checks.get();
    assert!(
        checks <= OUTPUT_COUNT,
        concat!(
            "membership must stay linear in the output count; saw {} ",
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
        .map(|index| {
            CountingKey::new(
                format!("out/{index:04}.o"),
                deterministic_hash(index),
                &equality_checks,
            )
        })
        .collect();
    let comparisons = Cell::new(0);

    let collisions = collect_colliding_outputs(
        &outputs,
        |_| true,
        |left: &CountingKey, right: &CountingKey| {
            comparisons.set(comparisons.get() + 1);
            compare_values(left, right)
        },
        BuildHasherDefault::<TestHasher>::default(),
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

proptest! {
    /// Match the shipped collector against a quadratic reference scan.
    #[test]
    fn collect_colliding_outputs_matches_the_reference_scan(
        outputs in prop::collection::vec("[a-c]", 0..12),
        indexed_flags in prop::collection::vec(any::<bool>(), 3),
    ) {
        let mut indexed = HashSet::new();
        for (key, is_indexed) in ["a", "b", "c"].into_iter().zip(indexed_flags) {
            if is_indexed {
                indexed.insert(key.to_owned());
            }
        }

        let result = collect_colliding_outputs(
            &outputs,
            |key: &String| indexed.contains(key),
            String::cmp,
            BuildHasherDefault::<TestHasher>::default(),
        );

        let mut seen: Vec<&String> = Vec::new();
        let mut expected = Vec::new();
        for output in &outputs {
            if indexed.contains(output) || seen.contains(&output) {
                expected.push(output.clone());
            } else {
                seen.push(output);
            }
        }
        if expected.len() > 1 {
            expected.sort_by(String::cmp);
        }
        let expected_collisions = if expected.is_empty() {
            None
        } else {
            Some(expected)
        };

        prop_assert!(
            result == expected_collisions,
            "collector must match the reference scan; got {:?}, expected {:?}",
            result,
            expected_collisions
        );
    }
}
