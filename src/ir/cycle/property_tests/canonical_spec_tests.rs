//! Compare cycle canonicalization with an independent ordering specification.
//!
//! The properties exercise numeric cycles of varied lengths and path-backed
//! cycles whose component order differs from byte order.

use super::super::support::{canonicalize_cycle, canonicalize_cycle_by};
use camino::Utf8PathBuf;
use googletest::prelude::*;
use pretty_assertions::assert_eq;
use proptest::prelude::*;
use proptest::test_runner::{RngSeed, TestCaseError, TestRunner};
use rstest::rstest;
use std::cell::Cell;
const COVERAGE_SEED: u64 = 0x4359_434c_4543_414e;
const COVERAGE_CASES: u32 = 1_024;
/// Treat `index` as the first index containing the minimum element.
fn is_first_min(interior: &[u64], index: usize) -> bool {
    interior.get(index).is_some_and(|candidate| {
        interior.iter().enumerate().all(|(other_index, other)| {
            if other_index < index {
                candidate < other
            } else {
                candidate <= other
            }
        })
    })
}

/// Rotate `values` left by the valid `start` position.
fn rotation<T: Clone>(values: &[T], start: usize) -> Vec<T> {
    values
        .iter()
        .skip(start)
        .chain(values.iter().take(start))
        .cloned()
        .collect()
}

/// Return the cycle's first-minimum rotation and repeat its first node.
fn canonical_form(interior: &[u64]) -> Vec<u64> {
    let Some(start) = (0..interior.len()).find(|index| is_first_min(interior, *index)) else {
        return Vec::new();
    };
    let mut canonical = rotation(interior, start);
    if let Some(first) = canonical.first().copied() {
        canonical.push(first);
    }
    canonical
}

/// Close a non-empty cycle by cloning its first element.
fn close_cycle<T: Clone>(interior: &[T]) -> Vec<T> {
    let mut cycle = interior.to_vec();
    if let Some(first) = interior.first() {
        cycle.push(first.clone());
    }
    cycle
}

/// Generate a narrow numeric alphabet where equal minima occur frequently.
fn narrow_interior() -> impl Strategy<Value = Vec<u64>> {
    proptest::collection::vec(0_u64..=7, 1..=64)
}

/// Generate arbitrary numeric nodes across the full `u64` domain.
fn wide_interior() -> impl Strategy<Value = Vec<u64>> {
    proptest::collection::vec(any::<u64>(), 1..=64)
}

/// Generate cycles with a unique zero minimum at any valid rotation position.
fn unique_minimum_rotation() -> impl Strategy<Value = (Vec<u64>, usize)> {
    proptest::collection::vec(1_u64..=u64::MAX, 0..64)
        .prop_map(|tail| std::iter::once(0).chain(tail).collect::<Vec<_>>())
        .prop_flat_map(|interior| {
            let length = interior.len();
            (Just(interior), 0..length)
        })
}

proptest! {
    #[test]
    fn narrow_cycles_match_the_independent_spec(interior in narrow_interior()) {
        prop_assert_eq!(canonicalize_cycle_by(close_cycle(&interior), u64::cmp), canonical_form(&interior),
            "narrow cycle must use its first minimum: {:?}", interior);
    }
    #[test]
    fn wide_cycles_match_the_independent_spec(interior in wide_interior()) {
        prop_assert_eq!(canonicalize_cycle_by(close_cycle(&interior), u64::cmp), canonical_form(&interior),
            "wide cycle must use its first minimum: {:?}", interior);
    }
    #[test]
    fn canonicalization_is_idempotent(interior in narrow_interior()) {
        let once = canonicalize_cycle_by(close_cycle(&interior), u64::cmp);
        prop_assert_eq!(canonicalize_cycle_by(once.clone(), u64::cmp), once,
            "canonical cycle output must be idempotent: {:?}", interior);
    }
    #[test]
    fn unique_minimum_cycles_are_rotation_invariant((interior, start) in unique_minimum_rotation()) {
        let rotated = rotation(&interior, start);
        prop_assert_eq!(canonicalize_cycle_by(close_cycle(&rotated), u64::cmp),
            canonicalize_cycle_by(close_cycle(&interior), u64::cmp),
            "unique-minimum cycle must be rotation-invariant: {:?}, start {}", interior, start);
    }
}

/// Count numeric input classes reached by the fixed-seed coverage run.
#[derive(Clone, Copy, Debug, Default)]
struct NumericCoverage {
    long: usize,
    duplicated_minimum: usize,
    minimum_not_first: usize,
    single_node: usize,
}

/// Record the relevant length and minimum properties for one generated cycle.
fn record_numeric_coverage(coverage: &Cell<NumericCoverage>, interior: &[u64]) {
    let mut observed = coverage.get();
    observed.long += usize::from(interior.len() >= 11);
    observed.single_node += usize::from(interior.len() == 1);
    if interior
        .first()
        .is_some_and(|first| interior.iter().any(|node| node < first))
    {
        observed.minimum_not_first += 1;
    }
    if let Some(minimum) = interior.iter().min() {
        observed.duplicated_minimum +=
            usize::from(interior.iter().filter(|node| *node == minimum).count() > 1);
    }
    coverage.set(observed);
}

#[test]
fn numeric_coverage_reaches_each_planned_class() {
    let coverage = Cell::new(NumericCoverage::default());
    let mut runner = TestRunner::new(ProptestConfig {
        cases: COVERAGE_CASES,
        rng_seed: RngSeed::Fixed(COVERAGE_SEED),
        ..ProptestConfig::default()
    });
    runner
        .run(
            &prop_oneof![5 => narrow_interior(), 2 => wide_interior()],
            |interior| {
                record_numeric_coverage(&coverage, &interior);
                Ok(())
            },
        )
        .expect("the numeric cycle strategy should generate every coverage case");

    let observed = coverage.into_inner();
    assert!(
        observed.long > 0,
        "coverage must include length >= 11: {observed:?}"
    );
    assert!(
        observed.duplicated_minimum > 0,
        "coverage must include duplicated minima: {observed:?}"
    );
    assert!(
        observed.minimum_not_first > 0,
        "coverage must include a non-first minimum: {observed:?}"
    );
    assert!(
        observed.single_node > 0,
        "coverage must include a one-node interior: {observed:?}"
    );
}

/// Generate multi-component paths with a forced component-order witness.
fn path_interior() -> impl Strategy<Value = Vec<Utf8PathBuf>> {
    (
        proptest::collection::btree_set(any::<u64>(), 0..=62),
        0_usize..64,
    )
        .prop_map(|(identifiers, pivot)| {
            let mut paths = vec![Utf8PathBuf::from("a/b"), Utf8PathBuf::from("a-b")];
            paths.extend(
                identifiers
                    .into_iter()
                    .map(|id| Utf8PathBuf::from(format!("generated/{id}"))),
            );
            rotation(&paths, pivot.min(paths.len() - 1))
        })
}

/// Repeat a separator without changing the closing node's identity.
fn closing_spelling(interior: &[Utf8PathBuf]) -> Utf8PathBuf {
    interior.first().map_or_else(Utf8PathBuf::new, |path| {
        Utf8PathBuf::from(path.as_str().replace('/', "//"))
    })
}

/// Assign each path its order-preserving rank among distinct interior paths.
fn path_rank(path: &camino::Utf8Path, sorted: &[Utf8PathBuf]) -> u64 {
    sorted.partition_point(|candidate| candidate.as_path() < path) as u64
}

/// Count the real-path edge cases exercised by the fixed-seed run.
#[derive(Clone, Copy, Debug, Default)]
struct PathCoverage {
    different_closing_spelling: usize,
    component_order_disagrees_with_bytes: usize,
}

/// Record closing spelling and path-order coverage for one generated interior.
fn record_path_coverage(coverage: &Cell<PathCoverage>, interior: &[Utf8PathBuf]) {
    let mut observed = coverage.get();
    let closing = closing_spelling(interior);
    if let Some(first) = interior.first() {
        observed.different_closing_spelling +=
            usize::from(first == &closing && first.as_str() != closing.as_str());
    }
    let order_disagrees = interior.iter().enumerate().any(|(index, left)| {
        interior
            .iter()
            .skip(index + 1)
            .any(|right| left.cmp(right) != left.as_str().cmp(right.as_str()))
    });
    observed.component_order_disagrees_with_bytes += usize::from(order_disagrees);
    coverage.set(observed);
}

proptest! {
    #[test]
    fn path_wrapper_agrees_with_its_ranked_numeric_kernel(interior in path_interior()) {
        let closing = closing_spelling(&interior);
        let mut closed = interior.clone();
        closed.push(closing);
        let mut sorted = interior.clone();
        sorted.sort();
        sorted.dedup();
        let ranked_closed: Vec<_> = closed.iter().map(|path| path_rank(path, &sorted)).collect();
        let ranked_output = canonicalize_cycle_by(ranked_closed, u64::cmp);
        let path_output = canonicalize_cycle(closed);
        let path_output_ranks: Vec<_> = path_output
            .iter()
            .map(|path| path_rank(path, &sorted))
            .collect();
        prop_assert_eq!(&path_output_ranks, &ranked_output,
            "path wrapper ranks must agree with numeric kernel: {:?}", interior);
        for left in &interior {
            for right in &interior {
                prop_assert_eq!(left.cmp(right), path_rank(left, &sorted).cmp(&path_rank(right, &sorted)),
                    "rank must preserve camino order for {:?} and {:?}", left, right);
            }
        }
        let first_rank = ranked_output
            .first()
            .copied()
            .ok_or_else(|| TestCaseError::fail("a path cycle has a canonical first rank"))?;
        let start = interior
            .iter()
            .position(|path| path_rank(path, &sorted) == first_rank)
            .ok_or_else(|| TestCaseError::fail("canonical rank identifies an interior path"))?;
        let expected_open = rotation(&interior, start);
        let mut expected_spelling: Vec<_> = expected_open.iter().map(|path| path.as_str()).collect();
        if let Some(first) = expected_spelling.first().copied() {
            expected_spelling.push(first);
        }
        let actual_spelling: Vec<_> = path_output.iter().map(|path| path.as_str()).collect();
        prop_assert_eq!(actual_spelling, expected_spelling,
            "path output must rotate and close with the chosen first spelling");
    }
}

#[test]
fn path_coverage_reaches_closing_spelling_and_order_disagreement() {
    let coverage = Cell::new(PathCoverage::default());
    let mut runner = TestRunner::new(ProptestConfig {
        cases: COVERAGE_CASES,
        rng_seed: RngSeed::Fixed(COVERAGE_SEED),
        ..ProptestConfig::default()
    });
    runner
        .run(&path_interior(), |interior| {
            record_path_coverage(&coverage, &interior);
            Ok(())
        })
        .expect("the path strategy should generate every coverage case");

    let observed = coverage.into_inner();
    assert!(
        observed.different_closing_spelling > 0,
        "coverage must include an equal but differently spelled closing path: {observed:?}"
    );
    assert!(
        observed.component_order_disagrees_with_bytes > 0,
        "coverage must include component and byte order disagreement: {observed:?}"
    );
}
#[rstest]
#[case(vec![2, 1, 1, 2], vec![1, 1, 2, 1])]
#[case(vec![5, 5, 5, 5], vec![5, 5, 5, 5])]
#[case(vec![3, 1, 2, 1, 3], vec![1, 2, 1, 3, 1])]
#[case(vec![1, 2, 1], vec![1, 2, 1])]
#[case(vec![2, 1, 2], vec![1, 2, 1])]
fn named_tie_cases_choose_the_first_minimum(#[case] input: Vec<u64>, #[case] expected: Vec<u64>) {
    let actual = canonicalize_cycle_by(input.clone(), u64::cmp);
    assert_that!(
        actual.first(),
        eq(expected.first()),
        "canonical output must start at the expected minimum for {input:?}",
    );
    assert_eq!(
        actual, expected,
        "canonical output must preserve the first occurrence of the minimum for {input:?}",
    );
}
