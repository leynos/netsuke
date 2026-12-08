//! Exact-threshold tests for the bounded collection key walk.
//!
//! Each case pins one ceiling at its exact allowance and one charge past it,
//! using [`KeyLimits::for_test`] so the numbers stay small. A case that only
//! proved "some limit fires" would not show which counter was charged or where
//! its boundary is. The shared-descendant case is the counterfactual for
//! identity deduplication: a walk that recognized the repeated host object
//! would admit a value whose hash traversal still visits both occurrences.

use anyhow::{Result, ensure};
use indexmap::IndexMap;
use minijinja::{ErrorKind, context, value::Value};
use rstest::rstest;

use super::{CollectionFilter, KeyBudget, KeyLimits};
use crate::stdlib::collections::GroupedValues;
use crate::stdlib::{MATCH_COUNT_CEILING, NESTING_DEPTH_CEILING, OUTPUT_BYTES_CEILING};

/// Start a budget for the `uniq` filter under `limits`.
fn uniq_budget(limits: KeyLimits) -> KeyBudget {
    KeyBudget::new(limits, CollectionFilter::Uniq)
}

/// Assert that admitting `value` is refused for `fragment`.
fn ensure_refused(budget: &mut KeyBudget, value: &Value, fragment: &str) -> Result<()> {
    let err = budget
        .admit(value)
        .expect_err("the value should exceed the configured ceiling");
    ensure!(
        err.kind() == ErrorKind::InvalidOperation,
        "the refusal should report InvalidOperation, but was {:?}",
        err.kind()
    );
    ensure!(
        err.to_string().contains(fragment),
        "the refusal should mention {fragment:?}: {err}"
    );
    Ok(())
}

#[rstest]
fn a_sequence_charges_its_synthetic_index_and_item() -> Result<()> {
    let value = Value::from(vec![Value::from(1)]);
    uniq_budget(KeyLimits::for_test(3, 8, 8))
        .admit(&value)
        .expect("a root, an index, and an item fit exactly");
    ensure_refused(
        &mut uniq_budget(KeyLimits::for_test(2, 8, 8)),
        &value,
        "value occurrences",
    )
}

#[rstest]
fn a_map_charges_its_key_value_and_payload_bytes() -> Result<()> {
    let value = context!(kind => "a");
    uniq_budget(KeyLimits::for_test(3, 8, 5))
        .admit(&value)
        .expect("a root, a key, a value, and five bytes fit exactly");
    ensure_refused(
        &mut uniq_budget(KeyLimits::for_test(2, 8, 5)),
        &value,
        "value occurrences",
    )?;
    ensure_refused(
        &mut uniq_budget(KeyLimits::for_test(3, 8, 4)),
        &value,
        "bytes",
    )
}

#[rstest]
fn repeated_descendants_are_charged_per_occurrence() -> Result<()> {
    let inner = Value::from(vec![Value::from(1)]);
    let shared = Value::from(vec![inner.clone(), inner]);
    uniq_budget(KeyLimits::for_test(9, 8, 8))
        .admit(&shared)
        .expect("nine occurrences fit exactly");
    // A walk that deduplicated the shared descendant would see six
    // occurrences and admit this value; hashing would still visit nine.
    ensure_refused(
        &mut uniq_budget(KeyLimits::for_test(8, 8, 8)),
        &shared,
        "value occurrences",
    )
}

#[rstest]
fn the_depth_ceiling_refuses_before_descending() -> Result<()> {
    let value = Value::from(vec![Value::from(1)]);
    uniq_budget(KeyLimits::for_test(3, 1, 8))
        .admit(&value)
        .expect("one level of nesting fits");
    ensure_refused(
        &mut uniq_budget(KeyLimits::for_test(3, 0, 8)),
        &value,
        "levels",
    )
}

#[rstest]
fn payload_bytes_are_charged_exactly() -> Result<()> {
    let value = Value::from("abcd");
    uniq_budget(KeyLimits::for_test(1, 8, 4))
        .admit(&value)
        .expect("four bytes fit exactly");
    ensure_refused(
        &mut uniq_budget(KeyLimits::for_test(1, 8, 3)),
        &value,
        "bytes",
    )
}

#[rstest]
fn one_budget_is_shared_across_candidates() -> Result<()> {
    let first = Value::from(vec![Value::from(1)]);
    let second = Value::from(vec![Value::from(2)]);

    let mut fits = uniq_budget(KeyLimits::for_test(6, 8, 8));
    fits.admit(&first).expect("the first candidate fits");
    fits.admit(&second)
        .expect("the second candidate fits the same allowance");

    let mut overflow = uniq_budget(KeyLimits::for_test(5, 8, 8));
    overflow.admit(&first).expect("the first candidate fits");
    ensure_refused(&mut overflow, &second, "value occurrences")
}

#[rstest]
fn a_grouped_lookup_refuses_an_over_budget_probe_as_missing() -> Result<()> {
    let probe = Value::from(vec![Value::from(1)]);
    let mut groups: IndexMap<Value, Vec<Value>> = IndexMap::new();
    groups.insert(probe.clone(), vec![Value::from("group")]);

    let refused = Value::from_object(GroupedValues::new(
        groups.clone(),
        KeyLimits::for_test(2, 8, 8),
    ));
    ensure!(
        refused.get_item(&probe)?.is_undefined(),
        "a refused lookup must behave like a missing key"
    );

    let admitted = Value::from_object(GroupedValues::new(groups, KeyLimits::for_test(3, 8, 8)));
    ensure!(
        !admitted.get_item(&probe)?.is_undefined(),
        "an admitted lookup must still resolve the stored group"
    );
    Ok(())
}

#[rstest]
fn a_grouped_result_charges_both_members_of_each_pair() -> Result<()> {
    let mut groups: IndexMap<Value, Vec<Value>> = IndexMap::new();
    groups.insert(Value::from("kind"), vec![Value::from("tool")]);
    let grouped = Value::from_object(GroupedValues::new(groups, KeyLimits::DEFAULT));

    uniq_budget(KeyLimits::for_test(5, 8, 8))
        .admit(&grouped)
        .expect("the grouped result should be walkable as a key");
    ensure_refused(
        &mut uniq_budget(KeyLimits::for_test(4, 8, 8)),
        &grouped,
        "value occurrences",
    )?;
    ensure_refused(
        &mut uniq_budget(KeyLimits::for_test(5, 8, 7)),
        &grouped,
        "bytes",
    )
}

#[rstest]
fn a_refusal_names_the_charging_filter() -> Result<()> {
    let value = Value::from(vec![Value::from(1)]);
    let mut budget = KeyBudget::new(KeyLimits::for_test(2, 8, 8), CollectionFilter::GroupBy);
    let err = budget
        .admit(&value)
        .expect_err("two occurrences cannot hold a three-occurrence value");
    ensure!(
        err.to_string().contains("group_by"),
        "the refusal should name the group_by filter: {err}"
    );
    Ok(())
}

#[test]
fn production_limits_use_the_shared_ceilings() {
    assert_eq!(
        KeyLimits::DEFAULT.max_occurrences,
        MATCH_COUNT_CEILING,
        "the occurrence ceiling must be the shared materialization ceiling"
    );
    assert_eq!(
        KeyLimits::DEFAULT.max_depth,
        NESTING_DEPTH_CEILING,
        "the depth ceiling must be the shared nesting ceiling"
    );
    assert_eq!(
        KeyLimits::DEFAULT.max_bytes,
        OUTPUT_BYTES_CEILING,
        "the byte ceiling must be the shared output-bytes ceiling"
    );
}
