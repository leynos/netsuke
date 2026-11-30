//! Pin the structural estimator's model and its early-termination bounds.

use super::*;
use minijinja::value::{Enumerator, Object, ObjectRepr};
use proptest::prelude::*;
use std::sync::{Arc, Mutex};

/// Build one arbitrary JSON value with bounded recursion.
fn json_strategy() -> impl Strategy<Value = ManifestValue> {
    let leaf = prop_oneof![
        Just(ManifestValue::Null),
        any::<bool>().prop_map(ManifestValue::Bool),
        any::<i64>().prop_map(|number| ManifestValue::Number(number.into())),
        ".{0,16}".prop_map(ManifestValue::String),
    ];
    leaf.prop_recursive(4, 32, 6, |inner| {
        prop_oneof![
            prop::collection::vec(inner.clone(), 0..6).prop_map(ManifestValue::Array),
            prop::collection::vec(("[a-z]{0,8}", inner), 0..6)
                .prop_map(|entries| ManifestValue::Object(entries.into_iter().collect())),
        ]
    })
}

/// Assert that an estimate succeeded with exactly the modelled bytes.
fn assert_estimate(result: EstimateResult, expected: usize, message: &str) {
    assert_eq!(result.expect(message), expected, "{message}");
}

/// Assert that an estimate stopped because it could not fit its ceiling.
fn assert_exhausted(result: &EstimateResult, message: &str) {
    assert!(
        matches!(result, Err(EstimateError::Exceeded)),
        "{message}: {result:?}"
    );
}

/// Assert that an estimate reported a value it could not enumerate.
fn assert_iteration_failure(result: &EstimateResult, message: &str) {
    assert!(
        matches!(result, Err(EstimateError::Iteration(_))),
        "{message}: {result:?}"
    );
}

/// Build an iterable value that claims a sequence but yields no iterator.
fn opaque_iterable() -> Value {
    /// Models a value whose kind promises iteration the engine cannot supply.
    #[derive(Debug)]
    struct OpaqueIterable;

    impl Object for OpaqueIterable {
        fn repr(self: &Arc<Self>) -> ObjectRepr {
            ObjectRepr::Iterable
        }

        fn enumerate(self: &Arc<Self>) -> Enumerator {
            Enumerator::NonEnumerable
        }
    }

    Value::from_object(OpaqueIterable)
}

/// Build a map whose only key is an iterable the estimator cannot enumerate.
fn map_with_opaque_key() -> Value {
    /// Models a map whose key needs its own structural walk.
    #[derive(Debug)]
    struct OpaqueKeyMap;

    impl Object for OpaqueKeyMap {
        fn repr(self: &Arc<Self>) -> ObjectRepr {
            ObjectRepr::Map
        }

        fn enumerate(self: &Arc<Self>) -> Enumerator {
            Enumerator::KeyValueIter(Box::new(std::iter::once((
                opaque_iterable(),
                Value::from(1),
            ))))
        }
    }

    Value::from_object(OpaqueKeyMap)
}

#[test]
fn undefined_null_bool_and_number_charge_one_node() {
    for value in [
        Value::UNDEFINED,
        Value::from(()),
        Value::from(true),
        Value::from(7),
    ] {
        assert_estimate(
            item_value_bytes(&value, NODE_BYTES),
            NODE_BYTES,
            &format!("unexpected charge for {value:?}"),
        );
    }
}

#[test]
fn strings_and_bytes_charge_their_payload() {
    assert_estimate(
        json_value_bytes(&ManifestValue::String("abcd".into()), NODE_BYTES + 4),
        NODE_BYTES + 4,
        "a JSON string must charge its node and payload",
    );
    assert_estimate(
        item_value_bytes(&Value::from("abcd"), NODE_BYTES + 4),
        NODE_BYTES + 4,
        "a MiniJinja string must charge its node and payload",
    );
    assert_estimate(
        item_value_bytes(&Value::from_bytes(vec![0; 4]), 5 * NODE_BYTES),
        5 * NODE_BYTES,
        "bytes must charge one numeric node per byte",
    );
    assert_exhausted(
        &item_value_bytes(&Value::from_bytes(vec![0; 4]), 5 * NODE_BYTES - 1),
        "one byte below the byte charge must be refused",
    );
}

#[test]
fn non_string_keys_charge_a_key_estimate_and_a_string_node() {
    let mut map = std::collections::BTreeMap::new();
    map.insert(7i64, 9i64);
    let value = Value::from_serialize(&map);
    let expected = 4 * NODE_BYTES + size_of::<String>() + INDEX_ENTRY_OVERHEAD;

    assert_estimate(
        item_value_bytes(&value, expected),
        expected,
        "a numeric key must charge its estimate and a string node",
    );
    assert_exhausted(
        &item_value_bytes(&value, expected - 1),
        "one byte below the numeric-key charge must be refused",
    );
}

#[test]
fn source_estimates_skip_keys_expansion_removes() {
    let full: ManifestMap = serde_json::from_str(
        r#"{"name":"n","command":"echo ok","foreach":["a","b"],"when":"true"}"#,
    )
    .expect("source fixture must parse");
    let retained: ManifestMap = serde_json::from_str(r#"{"name":"n","command":"echo ok"}"#)
        .expect("retained fixture must parse");

    assert_eq!(
        source_map_bytes(&full, usize::MAX).expect("the fixture must fit an unbounded ceiling"),
        source_map_bytes(&retained, usize::MAX).expect("the fixture must fit an unbounded ceiling"),
        "foreach and when must not contribute to the retained source estimate"
    );
}

#[test]
fn traversal_stops_at_the_ceiling_for_an_endless_iterable() {
    let endless = || std::iter::repeat_with(|| Value::from(1));
    let value = Value::make_object_iterable((), move |()| Box::new(endless()));

    assert_exhausted(
        &item_value_bytes(&value, 1_000),
        "an endless iterable must stop at the ceiling",
    );
}

#[test]
fn self_referential_map_key_stops_at_the_ceiling_without_recursion() {
    // A caller-supplied overlay can build a map whose key is the map
    // itself. Walking that key must use the shared work stack, not the
    // call stack: this thread's stack is deliberately too small for the
    // recursion that the old key estimator performed.
    let slot: Arc<Mutex<Option<Value>>> = Arc::new(Mutex::new(None));
    let producer = Arc::clone(&slot);
    let value = Value::make_object_map(
        (),
        move |()| {
            let stored = producer.lock().expect("key slot lock").clone();
            Box::new(stored.into_iter())
        },
        |(), _key| None,
    );
    *slot.lock().expect("key slot lock") = Some(value.clone());

    let outcome = std::thread::Builder::new()
        .stack_size(256 * 1024)
        .spawn(move || item_value_bytes(&value, 1 << 20))
        .expect("spawn estimator thread")
        .join()
        .expect("the estimator must not overflow its thread stack");
    assert_exhausted(
        &outcome,
        "a self-referential map key must stop at the ceiling",
    );
}

#[test]
fn non_enumerable_item_reports_an_iteration_failure() {
    assert_iteration_failure(
        &item_value_bytes(&opaque_iterable(), usize::MAX),
        "an item that cannot be enumerated must not be reported as a ceiling refusal",
    );
}

#[test]
fn non_enumerable_map_key_reports_an_iteration_failure() {
    assert_iteration_failure(
        &item_value_bytes(&map_with_opaque_key(), usize::MAX),
        "a non-string key that cannot be enumerated must keep its own failure",
    );
}

proptest! {
    #[test]
    fn json_round_trip_estimate_is_at_least_the_json_estimate(
        value in json_strategy(),
    ) {
        let json_bytes = json_value_bytes(&value, usize::MAX)
            .expect("a bounded JSON value must fit an unbounded ceiling");
        let mini_value = Value::from_serialize(&value);
        let mini_bytes = item_value_bytes(&mini_value, usize::MAX)
            .expect("a bounded JSON value must fit an unbounded ceiling");
        prop_assert!(
            mini_bytes >= json_bytes,
            "MiniJinja estimate {mini_bytes} must cover JSON estimate {json_bytes}"
        );
        let reserialized = serde_json::to_value(&mini_value)
            .expect("a JSON-shaped MiniJinja value must serialize");
        let reestimate = json_value_bytes(&reserialized, usize::MAX)
            .expect("a bounded serialized value must fit an unbounded ceiling");
        prop_assert!(
            reestimate <= mini_bytes,
            "serialized re-estimate {reestimate} must not exceed the pre-charge {mini_bytes}"
        );
    }

    #[test]
    fn nested_containers_never_shrink_the_estimate(value in json_strategy()) {
        let inner = json_value_bytes(&value, usize::MAX)
            .expect("a bounded JSON value must fit an unbounded ceiling");
        let nested = json_value_bytes(&ManifestValue::Array(vec![value]), usize::MAX)
            .expect("a bounded JSON value must fit an unbounded ceiling");
        prop_assert!(nested > inner, "nesting must add the container node");
    }
}
