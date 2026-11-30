//! Pin the structural estimator's model and its early-termination bounds.

use super::*;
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

#[test]
fn undefined_null_bool_and_number_charge_one_node() {
    for value in [
        Value::UNDEFINED,
        Value::from(()),
        Value::from(true),
        Value::from(7),
    ] {
        assert_eq!(
            item_value_bytes(&value, NODE_BYTES),
            Some(NODE_BYTES),
            "unexpected charge for {value:?}"
        );
    }
}

#[test]
fn strings_and_bytes_charge_their_payload() {
    assert_eq!(
        json_value_bytes(&ManifestValue::String("abcd".into()), NODE_BYTES + 4),
        Some(NODE_BYTES + 4),
        "a JSON string must charge its node and payload"
    );
    assert_eq!(
        item_value_bytes(&Value::from("abcd"), NODE_BYTES + 4),
        Some(NODE_BYTES + 4),
        "a MiniJinja string must charge its node and payload"
    );
    assert_eq!(
        item_value_bytes(&Value::from_bytes(vec![0; 4]), 5 * NODE_BYTES),
        Some(5 * NODE_BYTES),
        "bytes must charge one numeric node per byte"
    );
    assert_eq!(
        item_value_bytes(&Value::from_bytes(vec![0; 4]), 5 * NODE_BYTES - 1),
        None,
        "one byte below the byte charge must be refused"
    );
}

#[test]
fn non_string_keys_charge_a_key_estimate_and_a_string_node() {
    let mut map = std::collections::BTreeMap::new();
    map.insert(7i64, 9i64);
    let value = Value::from_serialize(&map);
    let expected = 4 * NODE_BYTES + size_of::<String>() + INDEX_ENTRY_OVERHEAD;

    assert_eq!(
        item_value_bytes(&value, expected),
        Some(expected),
        "a numeric key must charge its estimate and a string node"
    );
    assert_eq!(
        item_value_bytes(&value, expected - 1),
        None,
        "one byte below the numeric-key charge must be refused"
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
        source_map_bytes(&full, usize::MAX),
        source_map_bytes(&retained, usize::MAX),
        "foreach and when must not contribute to the retained source estimate"
    );
}

#[test]
fn traversal_stops_at_the_ceiling_for_an_endless_iterable() {
    let endless = || std::iter::repeat_with(|| Value::from(1));
    let value = Value::make_object_iterable((), move |()| Box::new(endless()));

    assert_eq!(
        item_value_bytes(&value, 1_000),
        None,
        "an endless iterable must stop at the ceiling"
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
    assert_eq!(
        outcome, None,
        "a self-referential map key must stop at the ceiling"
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
