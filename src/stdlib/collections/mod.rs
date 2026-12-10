//! Collection filters available in the `MiniJinja` standard library.
//!
//! [`register_filters`] is the only caller that may expose these filters to a
//! template environment, and every registration path — full manifest
//! rendering, discovery, and the manifest-query surface — goes through it.
//! The `flatten` traversal and its resource allowance live in the [`flatten`]
//! child module, and the collection-key walk and its allowance live in the
//! [`key`] child module, so each bound has one owner; the remaining filters
//! stay here.

use indexmap::{IndexMap, IndexSet};
use std::sync::Arc;

use minijinja::{
    Environment, Error, ErrorKind,
    value::{Enumerator, Object, ObjectExt, ObjectRepr, Value, ValueKind},
};

use crate::localization::{self, keys};
use crate::manifest::CollectionAllowance;

mod flatten;
mod key;

use self::key::{CollectionFilter, KeyBudget, KeyLimits};

#[cfg(test)]
mod tests;

/// Register the collection filters (`uniq`, `flatten`, `compact`, `group_by`)
/// on an environment.
///
/// One [`flatten::FlattenBudget`] is created here and captured by the
/// `flatten` filter, so every call on this environment draws from the same
/// allowance. An environment is built once per manifest load, which is the
/// scope the manifest budget uses. The `compact` allowance arrives from that
/// same manifest budget, so both filters charge the load's shared counters.
/// The `uniq` and `group_by` key ceilings are fixed per call instead, so each
/// call creates its own [`KeyBudget`].
pub(crate) fn register_filters(
    env: &mut Environment<'_>,
    collection_allowance: &CollectionAllowance,
) {
    register_filters_with_limits(
        env,
        flatten::FlattenLimits::DEFAULT,
        KeyLimits::DEFAULT,
        collection_allowance,
    );
}

/// Register the collection filters under explicit flatten and key ceilings.
///
/// This is the single registration implementation; [`register_filters`] passes
/// the production ceilings. The extra parameters let the sibling `tests`
/// module drive the *registration* path — not just a filter — with ceilings
/// small enough that a breach is reached in a few calls.
fn register_filters_with_limits(
    env: &mut Environment<'_>,
    limits: flatten::FlattenLimits,
    key_limits: KeyLimits,
    collection_allowance: &CollectionAllowance,
) {
    let flatten_budget = Arc::new(flatten::FlattenBudget::new(limits));
    let compact_allowance = collection_allowance.clone();
    env.add_filter("uniq", move |values: Value| {
        uniq_filter(&values, key_limits)
    });
    env.add_filter("flatten", move |values: Value| {
        flatten::flatten_filter(&values, &flatten_budget)
    });
    env.add_filter("compact", move |values: Value| {
        compact_filter(&values, &compact_allowance)
    });
    env.add_filter("group_by", move |values: Value, attr: String| {
        group_by_filter(&values, &attr, key_limits)
    });
}

/// Object exposing grouped filter results to templates as a map keyed by the
/// original group keys.
///
/// Callers that need the refusal error use [`GroupedValues::try_lookup`];
/// [`Object::get_value`] is only the adapter for the engine's infallible item
/// access.
#[derive(Debug)]
struct GroupedValues {
    /// Groups keyed by their original `Value` keys, each already a sequence.
    groups: IndexMap<Value, Value>,
    /// String labels mapped directly to their group value for attribute access.
    string_groups: IndexMap<String, Value>,
    /// Key ceilings applied to a caller-supplied lookup key.
    key_limits: KeyLimits,
}

impl GroupedValues {
    /// Construct the object, materializing each group as a sequence value and
    /// indexing string labels for attribute access while preserving the
    /// original key types.
    fn new(groups: IndexMap<Value, Vec<Value>>, key_limits: KeyLimits) -> Self {
        let mut stored = IndexMap::with_capacity(groups.len());
        let mut string_groups = IndexMap::new();
        // POLONIUS-REFUSED(miss-dominant): group labels are unique, so this
        // first-wins registration almost always inserts; the owned-key
        // `entry` form pays nothing on the rare duplicate-label hit and a
        // borrow-returning accessor would buy nothing here.
        for (key, items) in groups {
            let group = Value::from_serialize(items);
            if let Some(label) = key.as_str() {
                string_groups
                    .entry(label.to_owned())
                    .or_insert_with(|| group.clone());
            }
            stored.insert(key, group);
        }
        Self {
            groups: stored,
            string_groups,
            key_limits,
        }
    }

    /// Resolve `key` to its group, validating the lookup against the key
    /// allowance.
    ///
    /// This is the fallible query that [`Object::get_value`] cannot expose:
    /// the engine's item access returns only `Option`, so that adapter keeps
    /// the established missing-key behaviour for a refused lookup. Callers
    /// that need the refusal itself use this method.
    ///
    /// # Errors
    ///
    /// Returns the structural key refusal when `key` exceeds the allowance.
    fn try_lookup(&self, key: &Value) -> Result<Option<Value>, Error> {
        let mut budget = KeyBudget::new(self.key_limits, CollectionFilter::GroupBy);
        budget.admit(key)?;
        if let Some(name) = key.as_str()
            && let Some(group) = self.string_groups.get(name)
        {
            return Ok(Some(group.clone()));
        }
        Ok(self.groups.get(key).cloned())
    }
}

impl Object for GroupedValues {
    fn repr(self: &Arc<Self>) -> ObjectRepr {
        ObjectRepr::Map
    }

    fn enumerate(self: &Arc<Self>) -> Enumerator {
        self.mapped_key_value_enumerator(|this| {
            Box::new(
                this.groups
                    .iter()
                    .map(|(key, group)| (key.clone(), group.clone())),
            )
        })
    }

    fn enumerator_len(self: &Arc<Self>) -> Option<usize> {
        Some(self.groups.len())
    }

    fn get_value(self: &Arc<Self>, key: &Value) -> Option<Value> {
        // `MiniJinja` item access returns only `Option`, so a refused lookup
        // keeps the established missing-key behaviour at this boundary;
        // `try_lookup` carries the fallible query.
        self.try_lookup(key).ok().flatten()
    }
}

/// Deduplicate sequence items, preserving first-seen order.
///
/// Every candidate is validated against `key_limits` before insertion, so the
/// native hash work that follows is bounded by the same allowance. Equality
/// comparisons between distinct keys that collide remain outside it, as the
/// collision residual documents. A duplicate is validated too: the allowance
/// covers the work the insertion attempt would perform, whether or not it adds
/// a member.
///
/// # Errors
///
/// Returns an error when a non-sequence value cannot be iterated, or when a
/// candidate key exceeds the structural key allowance.
fn uniq_filter(values: &Value, key_limits: KeyLimits) -> Result<Value, Error> {
    let iter = values.try_iter()?;
    let mut budget = KeyBudget::new(key_limits, CollectionFilter::Uniq);
    let mut uniques: IndexSet<Value> = IndexSet::new();

    for item in iter {
        budget.admit(&item)?;
        uniques.insert(item);
    }

    let items: Vec<_> = uniques.into_iter().collect();
    Ok(Value::from_serialize(items))
}

/// Report whether a member is dropped by `compact`.
///
/// Only `none`, undefined, and the empty string are blank. `0`, `false`, `[]`,
/// `{}`, and a whitespace-only string are values and are retained; naming the
/// predicate keeps that asymmetry visible to the next reader.
///
/// The empty-string arm tests [`ValueKind::String`] rather than asking
/// `Value::as_str`. That method answers for well-formed UTF-8 *bytes* too, so
/// `Value::from_bytes(vec![])` would report an empty string and be dropped —
/// silently discarding a byte array on the strength of a text rule that does
/// not apply to it. Nothing in Netsuke constructs such a value today
/// ([`crate::stdlib::value_from_bytes`] normalises empty bytes to a string),
/// but the predicate now states the rule it actually means.
fn is_blank(value: &Value) -> bool {
    value.is_none()
        || value.is_undefined()
        || (value.kind() == ValueKind::String && value.as_str().is_some_and(str::is_empty))
}

/// Drop blank members from a sequence, preserving order.
///
/// Each member is charged to the collection allowance before the blank check
/// and before any append. A call therefore examines at most `limit + 1`
/// members — the last pull is the one that discovers exhaustion — and retains
/// at most `limit`. The retained vector is built without a second
/// serialization pass, and it is never preallocated from the subject's size
/// hint.
///
/// The allowance bounds members the subject yields. Work `MiniJinja` performs
/// inside its own iterator methods — construction, `skip`, the scan a
/// repetition of an empty sequence performs in one `next()`, and the
/// materialization a reverse slice performs — happens before any member is
/// available, so it is outside this bound. ADR-0050 Addendum H records those
/// engine-level constraints, including why the size hint cannot be trusted to
/// detect an empty repetition: the engine computes it with unchecked
/// multiplication.
///
/// # Errors
///
/// Returns an error naming the received kind when the subject is not a
/// sequence. See decision D8: `Value::try_iter()` is not a sequence check — it
/// accepts a map (yielding its keys) and a string (yielding its characters), so
/// `{{ my_map | compact }}` would quietly return the map's keys.
///
/// Returns a resource-limit error when the call or manifest collection
/// allowance is exhausted.
fn compact_filter(values: &Value, allowance: &CollectionAllowance) -> Result<Value, Error> {
    let kind = values.kind();
    if !matches!(kind, ValueKind::Seq | ValueKind::Iterable) {
        return Err(Error::new(
            ErrorKind::InvalidOperation,
            localization::message(keys::STDLIB_COLLECTIONS_COMPACT_NOT_SEQUENCE)
                .with_arg("kind", kind.to_string())
                .to_string(),
        ));
    }

    // No `size_hint` preallocation: a lazy repetition reports `len * n`, and
    // reserving against it would reintroduce the allocation hazard this bound
    // exists to prevent. The hint is also unchecked upstream, so it cannot be
    // trusted to prove that an iterator is empty.
    let mut kept = Vec::new();
    for (index, item) in values.try_iter()?.enumerate() {
        allowance.charge_member(index)?;
        if !is_blank(&item) {
            kept.push(item);
        }
    }
    Ok(Value::from_iter(kept))
}

/// Cluster items of `values` by the resolved value of `attr`, preserving
/// first-key-seen order.
///
/// The key is resolved before it is validated, so an empty or unresolved
/// attribute keeps its existing diagnostic precedence. Every resolved key is
/// charged to one per-call allowance, including a duplicate key.
///
/// # Errors
///
/// Returns an error when `attr` is empty, an item has no resolvable value for
/// it, or a resolved key exceeds the structural key allowance.
fn group_by_filter(values: &Value, attr: &str, key_limits: KeyLimits) -> Result<Value, Error> {
    if attr.trim().is_empty() {
        return Err(Error::new(
            ErrorKind::InvalidOperation,
            localization::message(keys::STDLIB_COLLECTIONS_GROUP_BY_EMPTY_ATTR).to_string(),
        ));
    }

    let mut groups: IndexMap<Value, Vec<Value>> = IndexMap::new();
    let mut budget = KeyBudget::new(key_limits, CollectionFilter::GroupBy);
    let iter = values.try_iter()?;

    for item in iter {
        let key_value = resolve_group_key(&item, attr)?;
        budget.admit(&key_value)?;
        groups.entry(key_value).or_default().push(item);
    }

    Ok(Value::from_object(GroupedValues::new(groups, key_limits)))
}

/// Resolve the grouping key for an item, trying attribute access and
/// falling back to item access.
///
/// # Errors
///
/// Returns an error when neither attribute nor item access resolves a value
/// for the key, or when the resolved value is undefined.
fn resolve_group_key(item: &Value, attr: &str) -> Result<Value, Error> {
    match item.get_attr(attr) {
        Ok(value) => ensure_resolved(value, attr, item),
        Err(err) if err.kind() == ErrorKind::InvalidOperation => {
            let key = item.get_item(&Value::from(attr))?;
            ensure_resolved(key, attr, item)
        }
        Err(err) => Err(err),
    }
}

/// Return `value` when defined, otherwise raise an unresolved-key error for
/// `item`.
fn ensure_resolved(value: Value, attr: &str, item: &Value) -> Result<Value, Error> {
    if value.is_undefined() {
        Err(Error::new(
            ErrorKind::InvalidOperation,
            localization::message(keys::STDLIB_COLLECTIONS_GROUP_BY_UNRESOLVED)
                .with_arg("attr", attr)
                .with_arg("kind", item.kind().to_string())
                .to_string(),
        ))
    } else {
        Ok(value)
    }
}
