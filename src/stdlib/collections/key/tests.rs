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
#[case::sequence_boundaries(
    Value::from(vec![Value::from(1)]),
    KeyLimits::for_test(3, 8, 8),
    KeyLimits::for_test(2, 8, 8),
    "value occurrences"
)]
#[case::payload_boundaries(
    Value::from("abcd"),
    KeyLimits::for_test(1, 8, 4),
    KeyLimits::for_test(1, 8, 3),
    "bytes"
)]
#[case::depth_boundaries(
    Value::from(vec![Value::from(1)]),
    KeyLimits::for_test(3, 1, 8),
    KeyLimits::for_test(3, 0, 8),
    "levels"
)]
fn each_ceiling_admits_its_exact_value_and_refuses_the_next(
    #[case] value: Value,
    #[case] exact: KeyLimits,
    #[case] short: KeyLimits,
    #[case] fragment: &str,
) -> Result<()> {
    uniq_budget(exact)
        .admit(&value)
        .expect("the exact ceiling must admit the value");
    ensure_refused(&mut uniq_budget(short), &value, fragment)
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
fn a_grouped_result_charges_every_pair() -> Result<()> {
    let mut groups: IndexMap<Value, Vec<Value>> = IndexMap::new();
    groups.insert(Value::from("kind"), vec![Value::from("tool")]);
    groups.insert(Value::from("class"), vec![Value::from("input")]);
    let grouped = Value::from_object(GroupedValues::new(groups, KeyLimits::DEFAULT));

    // Two pairs: the root, each key, each sequence, each index, and each item.
    uniq_budget(KeyLimits::for_test(9, 8, 18))
        .admit(&grouped)
        .expect("both grouped pairs should fit exactly");
    ensure_refused(
        &mut uniq_budget(KeyLimits::for_test(8, 8, 18)),
        &grouped,
        "value occurrences",
    )?;
    ensure_refused(
        &mut uniq_budget(KeyLimits::for_test(9, 8, 17)),
        &grouped,
        "bytes",
    )
}

#[rstest]
fn an_engine_invalid_value_is_refused() -> Result<()> {
    let invalid = Value::from(minijinja::Error::new(ErrorKind::InvalidOperation, "boom"));
    for value in [invalid.clone(), Value::from(vec![invalid])] {
        let err = uniq_budget(KeyLimits::DEFAULT)
            .admit(&value)
            .expect_err("an invalid value must be refused");
        ensure!(
            err.kind() == ErrorKind::InvalidOperation,
            "the refusal should report InvalidOperation, but was {:?}",
            err.kind()
        );
        ensure!(
            err.to_string().contains("invalid"),
            "the refusal should explain that the value is invalid: {err}"
        );
    }
    Ok(())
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
