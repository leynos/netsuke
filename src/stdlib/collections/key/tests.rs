//! Exact-threshold tests for the bounded collection key walk.
//!
//! Each case pins one ceiling at its exact allowance and one charge past it,
//! using [`KeyLimits::for_test`] so the numbers stay small. A case that only
//! proved "some limit fires" would not show which counter was charged or where
//! its boundary is. The shared-descendant case is the counterfactual for
//! identity deduplication: a walk that recognized the repeated host object
//! would admit a value whose hash traversal still visits both occurrences.

use std::{
    collections::hash_map::DefaultHasher,
    hash::{Hash, Hasher},
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering as AtomicOrdering},
    },
};

use anyhow::{Result, ensure};
use indexmap::IndexMap;
use minijinja::{
    Error, ErrorKind, context,
    value::{Enumerator, Object, ObjectRepr, Value},
};
use rstest::rstest;

use super::{CollectionFilter, KeyBudget, KeyLimits};
use crate::stdlib::collections::{GroupedValues, group_by_filter, uniq_filter};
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

    let refused = GroupedValues::new(groups.clone(), KeyLimits::for_test(2, 8, 8));
    let err = refused
        .try_lookup(&probe)
        .expect_err("the probe exceeds the occurrence allowance");
    ensure!(
        err.kind() == ErrorKind::InvalidOperation,
        "the refusal should report InvalidOperation, but was {:?}",
        err.kind()
    );
    ensure!(
        err.to_string().contains("group_by"),
        "the refusal should name the charging filter: {err}"
    );
    ensure!(
        Value::from_object(refused).get_item(&probe)?.is_undefined(),
        "a refused lookup must behave like a missing key"
    );

    let admitted = GroupedValues::new(groups, KeyLimits::for_test(3, 8, 8));
    let resolved = admitted
        .try_lookup(&probe)?
        .expect("an admitted lookup must resolve the stored group");
    ensure!(
        resolved == Value::from(vec![Value::from("group")]),
        "the lookup should return the stored group, but returned {resolved:?}"
    );
    ensure!(
        !Value::from_object(admitted)
            .get_item(&probe)?
            .is_undefined(),
        "an admitted lookup must still resolve through item access"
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

/// Build a two-candidate subject for the selected filter.
fn byte_subject(filter: CollectionFilter, first: &str, second: &str) -> Value {
    let items = [first, second]
        .into_iter()
        .map(|text| match filter {
            CollectionFilter::Uniq => Value::from(text),
            CollectionFilter::GroupBy => context!(kind => text),
        })
        .collect::<Vec<_>>();
    Value::from(items)
}

/// Apply the selected filter to `values` under `limits`.
fn apply_filter(
    filter: CollectionFilter,
    values: &Value,
    limits: KeyLimits,
) -> Result<Value, Error> {
    match filter {
        CollectionFilter::Uniq => uniq_filter(values, limits),
        CollectionFilter::GroupBy => group_by_filter(values, "kind", limits),
    }
}

#[rstest]
#[case::uniq(CollectionFilter::Uniq)]
#[case::group_by(CollectionFilter::GroupBy)]
fn cumulative_byte_charges_span_duplicate_candidates(
    #[case] filter: CollectionFilter,
) -> Result<()> {
    let exact = byte_subject(filter, "abcd", "abcd");
    apply_filter(filter, &exact, KeyLimits::for_test(100, 8, 8))
        .expect("two four-byte keys fit exactly");

    // The refused subject is the same duplicate pair under a seven-byte limit,
    // so skipping the charge for a duplicate would wrongly admit it.
    let err = apply_filter(filter, &exact, KeyLimits::for_test(100, 8, 7))
        .expect_err("the duplicate pair must be charged twice");
    ensure!(
        err.kind() == ErrorKind::InvalidOperation,
        "the refusal should report InvalidOperation, but was {:?}",
        err.kind()
    );
    let message = err.to_string();
    ensure!(
        message.contains("bytes"),
        "the refusal should name the byte ceiling: {message}"
    );
    ensure!(
        message.contains(filter.name()),
        "the refusal should name the charging filter: {message}"
    );

    let distinct = byte_subject(filter, "abcd", "abcde");
    let distinct_err = apply_filter(filter, &distinct, KeyLimits::for_test(100, 8, 8))
        .expect_err("nine bytes must be refused");
    ensure!(
        distinct_err.to_string().contains("bytes"),
        "the distinct pair should be refused for its byte total: {distinct_err}"
    );
    Ok(())
}

/// Hash one value with the default hasher.
fn hash_of(value: &Value) -> u64 {
    let mut hasher = DefaultHasher::new();
    value.hash(&mut hasher);
    hasher.finish()
}

#[rstest]
fn distinct_empty_container_sequences_share_a_hash() -> Result<()> {
    let empty_seq = Value::from(Vec::<Value>::new());
    let empty_map = Value::from(std::collections::BTreeMap::<String, Value>::new());
    let seq_chain = Value::from(vec![empty_seq; 3]);
    let map_chain = Value::from(vec![empty_map; 3]);

    ensure!(
        seq_chain != map_chain,
        "the empty sequence and map chains must be distinct values"
    );
    ensure!(
        hash_of(&seq_chain) == hash_of(&map_chain),
        "the fixture must collide under MiniJinja's structural hash"
    );
    // The occurrence allowance bounds each structural hash walk. Equality
    // comparisons between distinct keys that share a hash are outside it.
    uniq_budget(KeyLimits::DEFAULT)
        .admit(&seq_chain)
        .expect("the empty-sequence chain fits the occurrence allowance");
    uniq_budget(KeyLimits::DEFAULT)
        .admit(&map_chain)
        .expect("the empty-map chain fits the occurrence allowance");
    Ok(())
}

/// A grouped result wrapper that counts item-access lookups.
///
/// Hashing must traverse the stored pairs through enumeration, so a nonzero
/// count proves the engine took the lookup path instead.
#[derive(Debug)]
struct LookupCounting {
    /// The grouped result under test.
    inner: Arc<GroupedValues>,
    /// Number of `get_value` calls observed at this boundary.
    lookups: Arc<AtomicUsize>,
}

impl Object for LookupCounting {
    fn repr(self: &Arc<Self>) -> ObjectRepr {
        self.inner.repr()
    }

    fn enumerate(self: &Arc<Self>) -> Enumerator {
        self.inner.enumerate()
    }

    fn enumerator_len(self: &Arc<Self>) -> Option<usize> {
        self.inner.enumerator_len()
    }

    fn get_value(self: &Arc<Self>, key: &Value) -> Option<Value> {
        self.lookups.fetch_add(1, AtomicOrdering::Relaxed);
        self.inner.get_value(key)
    }
}

#[rstest]
fn hashing_a_grouped_result_does_not_look_up_stored_keys() -> Result<()> {
    let mut groups: IndexMap<Value, Vec<Value>> = IndexMap::new();
    groups.insert(Value::from("kind"), vec![Value::from("tool")]);
    groups.insert(Value::from("class"), vec![Value::from("input")]);
    let lookups = Arc::new(AtomicUsize::new(0));
    let value = Value::from_object(LookupCounting {
        inner: Arc::new(GroupedValues::new(groups, KeyLimits::DEFAULT)),
        lookups: Arc::clone(&lookups),
    });

    let mut hasher = DefaultHasher::new();
    value.hash(&mut hasher);
    ensure!(
        lookups.load(AtomicOrdering::Relaxed) == 0,
        "hashing a grouped result must not call get_value for stored keys"
    );
    ensure!(
        value.try_iter()?.count() == 2,
        "the grouped result should enumerate both stored keys"
    );
    Ok(())
}
