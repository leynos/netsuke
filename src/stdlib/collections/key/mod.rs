//! Bounded structural validation for collection hash keys.
//!
//! `uniq` inserts collection members into an `IndexSet<Value>`, and `group_by`
//! inserts each resolved attribute value into an `IndexMap<Value, Vec<Value>>`.
//! `MiniJinja`'s `Value` hash walks an object through its pair enumeration and
//! recursively hashes both members of every yielded pair, so a value that
//! shares a descendant between parents is visited once per occurrence. A
//! depth-15 two-child chain is a few host objects but over 131,000 occurrences,
//! and each further level multiplies that work; hashing such a graph inside one
//! native filter is unbounded CPU work, because `MiniJinja` fuel does not meter
//! a native callback.
//!
//! [`KeyBudget`] walks a candidate key before the native hash table sees it.
//! The walk mirrors `Value`'s hash traversal exactly: it uses the object pair
//! enumeration, so a sequence contributes its synthetic indices as well as its
//! items, and it visits a map's keys and values. Every visit is charged one
//! occurrence, every string or byte payload is charged its length, and each
//! value is checked against a nesting ceiling. A key that exhausts a ceiling
//! is refused with a localized error, so the structural hash work that follows
//! is bounded by the same allowance. Equality comparisons between distinct keys
//! that share a hash are not counted by it: `MiniJinja` hashes empty sequences
//! and empty maps identically, so such collisions are constructible. Admitted
//! keys keep `MiniJinja`'s equality and hashing, and therefore the filters'
//! order and typed-key behaviour.
//!
//! A budget serves one filter call. The walk charges every candidate,
//! including duplicates, so many individually small keys cannot multiply the
//! work. It assumes stable host enumeration between validation and hashing and
//! cannot interrupt work inside an iterator factory or a single `next` call.
//! The occurrence allowance also does not bound the equality comparisons a
//! native table performs when distinct keys collide; a family of equal-length
//! sequences built from empty sequences and maps shares one structural hash,
//! so that comparison work remains a documented residual limitation. These
//! residuals are recorded with the other collection bounds.

use minijinja::{
    Error, ErrorKind,
    value::{Value, ValueKind},
};

use crate::localization::{self, keys};
use crate::stdlib::resource_bounds::{
    MATCH_COUNT_CEILING, NESTING_DEPTH_CEILING, OUTPUT_BYTES_CEILING,
};

/// Structural ceilings applied to the keys of one filter call.
///
/// Each field is a maximum. The `max_` prefix states that it is a ceiling
/// rather than the count it bounds, so it stays legible at every use site.
#[expect(
    clippy::struct_field_names,
    reason = "Each field is a ceiling, and the `max_` prefix keeps a limit \
              distinct from the count it bounds at every use site."
)]
#[derive(Clone, Copy, Debug)]
pub(super) struct KeyLimits {
    /// Maximum value occurrences, counted once per visit.
    pub(super) max_occurrences: u64,
    /// Maximum nesting depth below the key root.
    pub(super) max_depth: u32,
    /// Maximum bytes of string and byte payloads.
    pub(super) max_bytes: u64,
}

impl KeyLimits {
    /// The fixed production ceilings.
    ///
    /// The numbers are the shared standard-library materialization ceilings,
    /// not new collection policy: a structural hash walk is a counted stream of
    /// occurrences and bytes in the same sense as the other consumers.
    pub(super) const DEFAULT: Self = Self {
        max_occurrences: MATCH_COUNT_CEILING,
        max_depth: NESTING_DEPTH_CEILING,
        max_bytes: OUTPUT_BYTES_CEILING,
    };

    /// Build a small allowance for an exact-threshold test.
    ///
    /// The seam exists only for the sibling tests module. Production code
    /// always takes [`Self::DEFAULT`], so a manifest cannot choose its own
    /// ceilings.
    #[cfg(test)]
    pub(super) const fn for_test(max_occurrences: u64, max_depth: u32, max_bytes: u64) -> Self {
        Self {
            max_occurrences,
            max_depth,
            max_bytes,
        }
    }
}

/// The filter whose key allowance is being charged.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum CollectionFilter {
    /// The `uniq` filter.
    Uniq,
    /// The `group_by` filter.
    GroupBy,
}

impl CollectionFilter {
    /// Return the template-visible filter name used in a refusal.
    const fn name(self) -> &'static str {
        match self {
            Self::Uniq => "uniq",
            Self::GroupBy => "group_by",
        }
    }
}

/// Which checked counter one charge is applied to.
#[derive(Clone, Copy, Debug)]
enum Meter {
    /// One visited occurrence.
    Occurrence,
    /// One byte of string or byte payload.
    Byte,
}

/// Occurrence, byte, and depth accounting for the keys of one filter call.
#[derive(Debug)]
pub(super) struct KeyBudget {
    /// Ceilings this budget enforces.
    limits: KeyLimits,
    /// Filter named by a refusal.
    filter: CollectionFilter,
    /// Occurrences charged so far.
    occurrences: u64,
    /// String and byte payload charged so far.
    bytes: u64,
}

impl KeyBudget {
    /// Start a budget for one filter call.
    pub(super) const fn new(limits: KeyLimits, filter: CollectionFilter) -> Self {
        Self {
            limits,
            filter,
            occurrences: 0,
            bytes: 0,
        }
    }

    /// Return the occurrences charged so far.
    #[cfg(test)]
    pub(super) const fn occurrences(&self) -> u64 {
        self.occurrences
    }

    /// Return the string and byte payload charged so far.
    #[cfg(test)]
    pub(super) const fn bytes(&self) -> u64 {
        self.bytes
    }

    /// Validate `value` before a native hash operation reads it.
    ///
    /// # Errors
    ///
    /// Returns a localized `InvalidOperation` error when the walk would exceed
    /// the occurrence, byte, or depth ceiling.
    pub(super) fn admit(&mut self, value: &Value) -> Result<(), Error> {
        walk(value, 0, self)
    }

    /// Refuse a value the engine marked invalid.
    ///
    /// `MiniJinja` hashes an invalid value's error kind and detail without
    /// exposing either through the public `Value` API, so the walk cannot
    /// charge those bytes. The value carries an engine failure rather than
    /// manifest data, so refusing it is the bounded response.
    fn refuse_invalid(&self) -> Error {
        Error::new(
            ErrorKind::InvalidOperation,
            localization::message(keys::STDLIB_COLLECTIONS_KEY_INVALID_VALUE)
                .with_arg("filter", self.filter.name())
                .to_string(),
        )
    }

    /// Refuse a value nested beyond the depth ceiling.
    fn check_depth(&self, depth: u32) -> Result<(), Error> {
        if depth <= self.limits.max_depth {
            return Ok(());
        }
        Err(self.refusal(
            keys::STDLIB_COLLECTIONS_KEY_DEPTH_LIMIT,
            u64::from(self.limits.max_depth),
        ))
    }

    /// Charge one visited occurrence.
    fn charge_occurrence(&mut self) -> Result<(), Error> {
        self.charge(Meter::Occurrence, 1)
    }

    /// Charge the payload bytes a string or byte value would hash.
    fn charge_payload(&mut self, value: &Value) -> Result<(), Error> {
        let Some(payload) = value.as_bytes() else {
            return Ok(());
        };
        let Ok(amount) = u64::try_from(payload.len()) else {
            return Err(self.refusal(
                keys::STDLIB_COLLECTIONS_KEY_BYTE_LIMIT,
                self.limits.max_bytes,
            ));
        };
        self.charge(Meter::Byte, amount)
    }

    /// Add `amount` to one counter, refusing without changing it when the
    /// checked total would exceed that counter's ceiling.
    fn charge(&mut self, meter: Meter, amount: u64) -> Result<(), Error> {
        let (used, limit, key) = match meter {
            Meter::Occurrence => (
                self.occurrences,
                self.limits.max_occurrences,
                keys::STDLIB_COLLECTIONS_KEY_OCCURRENCE_LIMIT,
            ),
            Meter::Byte => (
                self.bytes,
                self.limits.max_bytes,
                keys::STDLIB_COLLECTIONS_KEY_BYTE_LIMIT,
            ),
        };
        let Some(next) = used.checked_add(amount) else {
            return Err(self.refusal(key, limit));
        };
        if next > limit {
            return Err(self.refusal(key, limit));
        }
        match meter {
            Meter::Occurrence => self.occurrences = next,
            Meter::Byte => self.bytes = next,
        }
        Ok(())
    }

    /// Build a localized refusal naming the filter and the ceiling.
    ///
    /// The limit is attached as a count so Fluent treats it as a number and a
    /// catalogue can select a plural form. A limit wider than `usize` is not
    /// representable in the message but is still refused rather than admitted.
    fn refusal(&self, key: &'static str, limit: u64) -> Error {
        let numeric_limit = usize::try_from(limit).unwrap_or(usize::MAX);
        Error::new(
            ErrorKind::InvalidOperation,
            localization::message(key)
                .with_arg("filter", self.filter.name())
                .with_count("limit", numeric_limit)
                .to_string(),
        )
    }
}

/// Walk `value` exactly as `MiniJinja`'s hash implementation does.
///
/// The root sits at depth zero. Each pair yielded by the object enumeration
/// contributes both its key and its value: for a map that is the member pair,
/// and for a sequence it is the synthetic index and the item. The walk charges
/// both before descending, so a repeated descendant is counted once per
/// occurrence rather than once per host object.
fn walk(value: &Value, depth: u32, budget: &mut KeyBudget) -> Result<(), Error> {
    if value.kind() == ValueKind::Invalid {
        return Err(budget.refuse_invalid());
    }
    budget.check_depth(depth)?;
    budget.charge_occurrence()?;
    budget.charge_payload(value)?;
    let Some(object) = value.as_object() else {
        return Ok(());
    };
    let Some(pairs) = object.try_iter_pairs() else {
        return Ok(());
    };
    let child_depth = depth.saturating_add(1);
    for (key, item) in pairs {
        walk(&key, child_depth, budget)?;
        walk(&item, child_depth, budget)?;
    }
    Ok(())
}

#[cfg(test)]
mod proptests;

#[cfg(test)]
mod tests;
