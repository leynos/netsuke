//! Model the bytes retained by cloning one expanded manifest entry.
//!
//! The model is a structural estimate, not a heap measurement and not a
//! serialized size. Each visited node is charged as one [`ManifestValue`]
//! slot, each string adds its byte length, and each order-preserving map entry
//! adds a key header, an index slot, a control byte, and the key length. A
//! source mapping and an iterator item are therefore charged before expansion
//! clones them, using checked arithmetic and an explicit work stack so that a
//! hostile document cannot turn the estimate itself into unbounded recursion
//! or allocation.
//!
//! The estimate deliberately over-approximates ordinary JSON-shaped values.
//! It cannot see allocator overhead, an order-preserving map's growth
//! capacity, or memory held by a custom object behind a template-engine
//! iterator. A lazy iterator is consumed while it is estimated; the engine may
//! present a fresh iterator for a later serialization, so a one-shot custom
//! iterator is outside what this model can promise.
//!
//! This module is domain accounting, so it never names a template-engine type.
//! An engine value is presented through [`RetainedNode`], which the expansion
//! adapter implements. Failures stay distinguishable:
//! [`EstimateError::Exceeded`] is a budget outcome, while
//! [`EstimateError::Unreadable`] reports a value the adapter could not
//! enumerate, keeping the adapter's error as its source. The expansion boundary
//! maps each variant to its own diagnostic instead of reporting every failure
//! as budget exhaustion.

use crate::manifest::{ManifestMap, ManifestValue};
use std::mem::size_of;

/// Report why a retained-size estimate could not be completed.
#[derive(Debug, thiserror::Error)]
pub(crate) enum EstimateError {
    /// The running total passed the ceiling or overflowed `usize`.
    #[error("retained-size estimate exceeded its ceiling")]
    Exceeded,
    /// A node could not be enumerated, so its retained size is unknown.
    #[error("retained-size estimate could not enumerate a value")]
    Unreadable {
        /// Holds the adapter error that stopped the enumeration.
        #[source]
        reason: Box<dyn std::error::Error + Send + Sync>,
    },
}

impl EstimateError {
    /// Convert one adapter enumeration failure into its estimate failure.
    fn from_unreadable(error: UnreadableNode) -> Self {
        Self::Unreadable {
            reason: error.into_source(),
        }
    }
}

/// Result of one retained-size estimation.
pub(crate) type EstimateResult = std::result::Result<usize, EstimateError>;

/// A lazily produced sequence of child nodes.
pub(crate) type ChildNodes = Box<dyn Iterator<Item = Box<dyn RetainedNode>>>;

/// A lazily produced sequence of key and value nodes.
pub(crate) type EntryNodes =
    Box<dyn Iterator<Item = (Box<dyn RetainedNode>, Box<dyn RetainedNode>)>>;

/// Present one template-engine value to the domain estimator.
///
/// The adapter that owns the engine type implements this trait, so the
/// domain's traversal can charge an opaque item without importing the engine.
/// Children are returned lazily: an endless iterable must stop at the ceiling
/// instead of being materialised first.
pub(crate) trait RetainedNode {
    /// Return the string payload length, or `None` for another kind.
    fn string_len(&self) -> Option<usize> {
        None
    }

    /// Return the string payload length when this node can key a mapping.
    fn string_key_len(&self) -> Option<usize> {
        None
    }

    /// Return the byte payload length, or `None` for another kind.
    fn bytes_len(&self) -> Option<usize> {
        None
    }

    /// Return the child values of a sequence or iterable, or `None` otherwise.
    ///
    /// # Errors
    ///
    /// Returns [`UnreadableNode`] when the adapter cannot start an enumeration.
    fn iter_children(&self) -> std::result::Result<Option<ChildNodes>, UnreadableNode> {
        Ok(None)
    }

    /// Return the key and value nodes of a mapping, or `None` otherwise.
    ///
    /// # Errors
    ///
    /// Returns [`UnreadableNode`] when the adapter cannot start an enumeration.
    fn map_entries(&self) -> std::result::Result<Option<EntryNodes>, UnreadableNode> {
        Ok(None)
    }
}

/// Report that an adapter could not enumerate one node.
#[derive(Debug, thiserror::Error)]
#[error("a value could not be enumerated")]
pub(crate) struct UnreadableNode {
    /// Holds the adapter error that stopped the enumeration.
    #[source]
    source: Box<dyn std::error::Error + Send + Sync>,
}

impl UnreadableNode {
    /// Build the failure from the adapter error that caused it.
    pub(crate) fn new(source: impl std::error::Error + Send + Sync + 'static) -> Self {
        Self {
            source: Box::new(source),
        }
    }

    /// Return the adapter error for the estimate to carry as its source.
    fn into_source(self) -> Box<dyn std::error::Error + Send + Sync> {
        self.source
    }
}

/// Model each retained node as one JSON value slot.
pub(crate) const NODE_BYTES: usize = size_of::<ManifestValue>();
/// Model one order-preserving map entry's index slot and control byte.
pub(crate) const INDEX_ENTRY_OVERHEAD: usize = size_of::<usize>() + 1;
/// Keys that expansion consumes rather than retaining in the expanded entry.
const EXPANSION_LOCAL_KEYS: [&str; 2] = ["foreach", "when"];

/// Report whether expansion removes a key instead of retaining it.
pub(crate) fn is_expansion_local_key(key: &str) -> bool {
    EXPANSION_LOCAL_KEYS.contains(&key)
}

/// Return the modelled bytes retained by cloning one source entry.
///
/// `foreach` and `when` are skipped because the clone drops them.
///
/// # Errors
///
/// Returns [`EstimateError::Exceeded`] when the running total would exceed
/// `ceiling` or overflow `usize`.
pub(crate) fn source_map_bytes(map: &ManifestMap, ceiling: usize) -> EstimateResult {
    let mut total = add(0, NODE_BYTES, ceiling)?;
    for (key, value) in map {
        if is_expansion_local_key(key) {
            continue;
        }
        total = add(total, map_entry_bytes(key), ceiling)?;
        total = add(total, json_value_bytes(value, ceiling - total)?, ceiling)?;
    }
    Ok(total)
}

/// Return the modelled bytes retained by cloning one iterator item.
///
/// Bytes are charged as one numeric node per byte because serialization
/// expands them into a number sequence. Undefined and null share one node, and
/// unknown plain objects charge one node with no interior.
///
/// # Errors
///
/// Returns [`EstimateError::Exceeded`] when the running total would exceed
/// `ceiling` or overflow `usize`, and [`EstimateError::Unreadable`] when a node
/// cannot be enumerated.
pub(crate) fn item_value_bytes(root: Box<dyn RetainedNode>, ceiling: usize) -> EstimateResult {
    walk(Work::Item(root), ceiling)
}

/// Return the modelled bytes retained by one serialized JSON value.
///
/// # Errors
///
/// Returns [`EstimateError::Exceeded`] when the running total would exceed
/// `ceiling` or overflow `usize`.
pub(crate) fn json_value_bytes(root: &ManifestValue, ceiling: usize) -> EstimateResult {
    walk(Work::Json(root), ceiling)
}

/// Walk one retained value graph with an explicit work stack.
///
/// Both value families share this traversal so the ceiling and arithmetic
/// policy cannot drift between them.
fn walk(root: Work<'_>, ceiling: usize) -> EstimateResult {
    let mut total = 0usize;
    let mut stack = vec![root];
    while let Some(work) = stack.pop() {
        total = match work {
            Work::Item(node) => charge_item_node(&*node, total, ceiling, &mut stack)?,
            Work::Json(value) => charge_json_node(value, total, ceiling, &mut stack)?,
            Work::Items(items) => {
                push_next(items, Work::Items, &mut stack);
                total
            }
            Work::Pairs(pairs) => advance_pairs(pairs, total, ceiling, &mut stack)?,
            Work::KeyClose => add(total, nested_key_overhead(), ceiling)?,
        };
    }
    Ok(total)
}

/// Charge one item node and queue its children for the same traversal.
fn charge_item_node<'a>(
    node: &dyn RetainedNode,
    total: usize,
    ceiling: usize,
    stack: &mut Vec<Work<'a>>,
) -> EstimateResult {
    let charged = add(total, NODE_BYTES, ceiling)?;
    if let Some(len) = node.string_len() {
        return add(charged, len, ceiling);
    }
    if let Some(bytes) = node.bytes_len() {
        let scaled = bytes
            .checked_mul(NODE_BYTES)
            .ok_or(EstimateError::Exceeded)?;
        return add(charged, scaled, ceiling);
    }
    if let Some(children) = node
        .iter_children()
        .map_err(EstimateError::from_unreadable)?
    {
        let items: BoxedWork<'a> = Box::new(children.map(Work::Item));
        stack.push(Work::Items(items));
        return Ok(charged);
    }
    if let Some(entries) = node.map_entries().map_err(EstimateError::from_unreadable)? {
        let pairs: BoxedPairs<'a> =
            Box::new(entries.map(|(key, value)| (pair_key(key), Work::Item(value))));
        stack.push(Work::Pairs(pairs));
    }
    Ok(charged)
}

/// Charge one JSON node and queue its children for the same traversal.
fn charge_json_node<'a>(
    value: &'a ManifestValue,
    total: usize,
    ceiling: usize,
    stack: &mut Vec<Work<'a>>,
) -> EstimateResult {
    let charged = add(total, NODE_BYTES, ceiling)?;
    match value {
        ManifestValue::String(text) => add(charged, text.len(), ceiling),
        ManifestValue::Array(items) => {
            let work: BoxedWork<'a> = Box::new(items.iter().map(Work::Json));
            stack.push(Work::Items(work));
            Ok(charged)
        }
        ManifestValue::Object(map) => {
            let entries: BoxedPairs<'a> = Box::new(
                map.iter()
                    .map(|(key, entry)| (PairKey::Known(map_entry_bytes(key)), Work::Json(entry))),
            );
            stack.push(Work::Pairs(entries));
            Ok(charged)
        }
        _ => Ok(charged),
    }
}

/// Queue the next sequence item, stopping at exhaustion.
fn push_next<'a>(
    mut items: BoxedWork<'a>,
    resume: fn(BoxedWork<'a>) -> Work<'a>,
    stack: &mut Vec<Work<'a>>,
) {
    if let Some(work) = items.next() {
        stack.push(resume(items));
        stack.push(work);
    }
}

/// Charge one map key and queue its value, stopping at exhaustion.
fn advance_pairs<'a>(
    mut pairs: BoxedPairs<'a>,
    total: usize,
    ceiling: usize,
    stack: &mut Vec<Work<'a>>,
) -> EstimateResult {
    pairs.next().map_or(Ok(total), |(key, work)| {
        stack.push(Work::Pairs(pairs));
        match key {
            PairKey::Known(bytes) => {
                let charged = add(total, bytes, ceiling)?;
                stack.push(work);
                Ok(charged)
            }
            PairKey::Nested(nested) => {
                // Walk the key on the shared stack, then close its key charge
                // and visit the value. No call-stack recursion remains.
                stack.push(work);
                stack.push(Work::KeyClose);
                stack.push(Work::Item(nested));
                Ok(total)
            }
        }
    })
}

/// Return the modelled overhead of the keys `foreach` injects into an entry.
///
/// Every retained expansion receives `vars.item` and `vars.index`; a
/// conditional entry also receives `conditional`. The source may already
/// supply `vars`, so all four keys are charged to stay conservative.
pub(crate) const fn iteration_overhead() -> usize {
    map_entry_bytes_const("item")
        + map_entry_bytes_const("index")
        + map_entry_bytes_const("vars")
        + map_entry_bytes_const("conditional")
        + 4 * NODE_BYTES
}

/// A sequence of pending child nodes.
type BoxedWork<'a> = Box<dyn Iterator<Item = Work<'a>> + 'a>;

/// A sequence of pending map pairs, each with its key charge.
type BoxedPairs<'a> = Box<dyn Iterator<Item = (PairKey, Work<'a>)> + 'a>;

/// The charge for one map key.
enum PairKey {
    /// Charge these modelled bytes immediately for a string key.
    Known(usize),
    /// Walk this non-string key on the shared stack, then add its overhead.
    Nested(Box<dyn RetainedNode>),
}

/// One pending node in a retained-value traversal.
enum Work<'a> {
    /// Visit one template-engine item through its adapter.
    Item(Box<dyn RetainedNode>),
    /// Visit one borrowed JSON value.
    Json(&'a ManifestValue),
    /// Continue a sequence of child nodes.
    Items(BoxedWork<'a>),
    /// Continue a map of keys and child nodes.
    Pairs(BoxedPairs<'a>),
    /// Close a nested key walk by adding its string header and node.
    KeyClose,
}

/// Add one modelled amount, refusing values beyond the ceiling.
const fn add(total: usize, amount: usize, ceiling: usize) -> EstimateResult {
    match total.checked_add(amount) {
        Some(next) if next <= ceiling => Ok(next),
        _ => Err(EstimateError::Exceeded),
    }
}

/// Classify one adapter key by how its charge is obtained.
fn pair_key(key: Box<dyn RetainedNode>) -> PairKey {
    key.string_key_len().map_or_else(
        || PairKey::Nested(key),
        |len| PairKey::Known(map_entry_bytes_len(len)),
    )
}

/// Return the modelled retained bytes of one JSON map entry key.
const fn map_entry_bytes_const(key: &str) -> usize {
    map_entry_bytes_len(key.len())
}

/// Return the modelled retained bytes of a key with `len` payload bytes.
const fn map_entry_bytes_len(len: usize) -> usize {
    size_of::<String>() + INDEX_ENTRY_OVERHEAD + len
}

/// Return the modelled retained bytes of one JSON map entry key.
const fn map_entry_bytes(key: &str) -> usize {
    map_entry_bytes_const(key)
}

/// Return the modelled overhead of one non-string map key.
///
/// The key's own structure is walked separately; this adds the key's string
/// header, index slot, and the string node a JSON object key needs.
const fn nested_key_overhead() -> usize {
    size_of::<String>() + INDEX_ENTRY_OVERHEAD + NODE_BYTES
}

#[cfg(test)]
mod tests;
