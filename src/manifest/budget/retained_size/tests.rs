//! Pin the structural estimator's model and its early-termination bounds.
//!
//! These cases exercise the domain traversal directly: JSON values, and a
//! stand-in node adapter for the engine-independent paths. Engine-specific
//! behaviour lives with the `MiniJinja` adapter that implements
//! [`RetainedNode`].

use super::*;
use proptest::prelude::*;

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
fn assert_unreadable(result: &EstimateResult, message: &str) {
    assert!(
        matches!(result, Err(EstimateError::Unreadable { .. })),
        "{message}: {result:?}"
    );
}

/// A node whose children are supplied directly, without a template engine.
struct FakeNode {
    /// Holds the child nodes produced for a sequence.
    children: Option<Vec<Box<dyn RetainedNode>>>,
    /// Holds whether enumeration should fail instead of yielding children.
    unreadable: bool,
}

impl FakeNode {
    /// Build a leaf node with no interior structure.
    fn leaf() -> Box<dyn RetainedNode> {
        Box::new(Self {
            children: None,
            unreadable: false,
        })
    }

    /// Build a sequence node over the supplied children.
    fn sequence(children: Vec<Box<dyn RetainedNode>>) -> Box<dyn RetainedNode> {
        Box::new(Self {
            children: Some(children),
            unreadable: false,
        })
    }

    /// Build a sequence node whose enumeration always fails.
    fn unreadable() -> Box<dyn RetainedNode> {
        Box::new(Self {
            children: None,
            unreadable: true,
        })
    }
}

/// Report the fake node's fixed kind for diagnostics.
#[derive(Debug)]
struct FakeReason;

impl std::fmt::Display for FakeReason {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("fake node cannot be enumerated")
    }
}

impl std::error::Error for FakeReason {}

impl RetainedNode for FakeNode {
    fn iter_children(&self) -> std::result::Result<Option<ChildNodes>, UnreadableNode> {
        if self.unreadable {
            return Err(UnreadableNode::new(FakeReason));
        }
        let count = self.children.as_ref().map(Vec::len);
        Ok(count.map(|total| Box::new((0..total).map(|_| Self::leaf())) as ChildNodes))
    }
}

#[test]
fn a_leaf_node_charges_one_node() {
    assert_estimate(
        item_value_bytes(FakeNode::leaf(), NODE_BYTES),
        NODE_BYTES,
        "a leaf item must charge exactly one node",
    );
}

#[test]
fn strings_charge_their_payload() {
    assert_estimate(
        json_value_bytes(&ManifestValue::String("abcd".into()), NODE_BYTES + 4),
        NODE_BYTES + 4,
        "a JSON string must charge its node and payload",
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
fn traversal_stops_at_the_ceiling_for_an_endless_sequence() {
    let children = (0..4).map(|_| FakeNode::leaf()).collect();
    assert_exhausted(
        &item_value_bytes(FakeNode::sequence(children), NODE_BYTES * 2),
        "a sequence that cannot fit must stop at the ceiling",
    );
}

#[test]
fn unreadable_node_reports_its_own_failure() {
    assert_unreadable(
        &item_value_bytes(FakeNode::unreadable(), usize::MAX),
        "a node that cannot be enumerated must not be reported as a ceiling refusal",
    );
}

proptest! {
    #[test]
    fn nested_containers_never_shrink_the_estimate(value in json_strategy()) {
        let inner = json_value_bytes(&value, usize::MAX)
            .expect("a bounded JSON value must fit an unbounded ceiling");
        let nested = json_value_bytes(&ManifestValue::Array(vec![value]), usize::MAX)
            .expect("a bounded JSON value must fit an unbounded ceiling");
        prop_assert!(nested > inner, "nesting must add the container node");
    }
}
