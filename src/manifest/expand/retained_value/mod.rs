//! Present `MiniJinja` values to the domain retained-size estimator.
//!
//! The budget domain owns the charge model and must not name a template-engine
//! type. This module is the adapter half: it implements
//! [`RetainedNode`](crate::manifest::budget::retained_size::RetainedNode) for
//! [`Value`], translating engine iteration failures into the domain's
//! unreadable-node failure and keeping the engine error as the source.

use crate::manifest::budget::retained_size::{
    self, ChildNodes, EntryNodes, EstimateResult, RetainedNode, UnreadableNode,
};
use minijinja::value::{Value, ValueKind};

/// Return the modelled bytes retained by cloning one `foreach` item.
///
/// # Errors
///
/// Returns a ceiling or enumeration failure from the domain estimator.
pub(crate) fn item_value_bytes(value: &Value, ceiling: usize) -> EstimateResult {
    retained_size::item_value_bytes(Box::new(OwnedValue::new(value.clone())), ceiling)
}

/// Adapt one `MiniJinja` value for the retained-size estimator.
struct RetainedValue<'a> {
    /// Holds the borrowed engine value to describe.
    value: &'a Value,
}

impl<'a> RetainedValue<'a> {
    /// Borrow one engine value for structural estimation.
    const fn new(value: &'a Value) -> Self {
        Self { value }
    }
}

impl RetainedNode for RetainedValue<'_> {
    fn string_len(&self) -> Option<usize> {
        // `Value::as_str` also succeeds for byte payloads that happen to be
        // UTF-8, so the kind decides which charge applies.
        match self.value.kind() {
            ValueKind::String => self.value.as_str().map(str::len),
            _ => None,
        }
    }

    fn string_key_len(&self) -> Option<usize> {
        self.string_len()
    }

    fn bytes_len(&self) -> Option<usize> {
        match self.value.kind() {
            ValueKind::Bytes => self.value.as_bytes().map(<[u8]>::len),
            _ => None,
        }
    }

    fn iter_children(&self) -> Result<Option<ChildNodes>, UnreadableNode> {
        match self.value.kind() {
            ValueKind::Seq | ValueKind::Iterable => {
                let iter = self.value.try_iter().map_err(UnreadableNode::new)?;
                let children: ChildNodes = Box::new(
                    iter.map(|item| Box::new(OwnedValue::new(item)) as Box<dyn RetainedNode>),
                );
                Ok(Some(children))
            }
            _ => Ok(None),
        }
    }

    fn map_entries(&self) -> Result<Option<EntryNodes>, UnreadableNode> {
        if self.value.kind() != ValueKind::Map {
            return Ok(None);
        }
        let object = self
            .value
            .as_object()
            .ok_or_else(|| UnreadableNode::new(UnreadableMap))?;
        let pairs = object
            .try_iter_pairs()
            .ok_or_else(|| UnreadableNode::new(UnreadableMap))?;
        Ok(Some(Box::new(pairs.map(|(key, value)| {
            (
                Box::new(OwnedValue::new(key)) as Box<dyn RetainedNode>,
                Box::new(OwnedValue::new(value)) as Box<dyn RetainedNode>,
            )
        }))))
    }
}

/// Report a map value whose entries the engine would not enumerate.
#[derive(Debug, thiserror::Error)]
#[error("a map value could not be enumerated")]
struct UnreadableMap;

/// Adapt one owned `MiniJinja` value for the estimator.
///
/// An iterator item is owned for as long as its traversal needs it, so this
/// adapter owns the value rather than borrowing one.
struct OwnedValue {
    /// Holds the engine value to describe.
    value: Value,
}

impl OwnedValue {
    /// Take ownership of one engine value for estimation.
    const fn new(value: Value) -> Self {
        Self { value }
    }
}

impl RetainedNode for OwnedValue {
    fn string_len(&self) -> Option<usize> {
        RetainedValue::new(&self.value).string_len()
    }

    fn string_key_len(&self) -> Option<usize> {
        RetainedValue::new(&self.value).string_key_len()
    }

    fn bytes_len(&self) -> Option<usize> {
        RetainedValue::new(&self.value).bytes_len()
    }

    fn iter_children(&self) -> Result<Option<ChildNodes>, UnreadableNode> {
        // `Value::try_iter` yields owned values, so the child adapters outlive
        // the borrow of `self.value` and need no collection here.
        RetainedValue::new(&self.value).iter_children()
    }

    fn map_entries(&self) -> Result<Option<EntryNodes>, UnreadableNode> {
        RetainedValue::new(&self.value).map_entries()
    }
}

#[cfg(test)]
mod tests;
