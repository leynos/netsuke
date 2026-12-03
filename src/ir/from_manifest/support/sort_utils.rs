//! Deterministic sorting, membership, and comparison helpers.
//!
//! Kept separate from [`super::super`]'s manifest-lowering modules so the
//! duplicate-output and rule-resolution paths stay within the repository's
//! 400-line cap. Production duplicate detection uses a hash set and the
//! standard stable sort; the Kani build keeps bounded, dependency-free shapes
//! so its harnesses can verify the orderings with symbolic input.

#[cfg(all(test, not(kani)))]
use std::cell::Cell;
#[cfg(not(kani))]
use std::collections::HashSet;
#[cfg(not(kani))]
use std::hash::{BuildHasher, Hash};

#[cfg(kani)]
use camino::Utf8PathBuf;

#[cfg(kani)]
use super::super::super::cycle::support::first_byte_cmp;
#[cfg(kani)]
use super::super::super::cycle::support::path_eq;

/// Collect outputs that collide with the graph or with an earlier sibling.
///
/// `is_indexed` reports whether the graph already claims an output, so a
/// colliding occurrence is recorded without entering the sibling set.
/// `compare` orders the collected occurrences for deterministic diagnostics.
/// `hasher` seeds the sibling set; production passes [`RandomState`] so the
/// keyed hasher resists manifest hash-flooding, while tests inject a
/// deterministic hasher to make operation counts reproducible.
///
/// Returns `None` when no output collides.
///
/// [`RandomState`]: std::collections::hash_map::RandomState
#[cfg(not(kani))]
pub(super) fn collect_colliding_outputs<T, IsIndexed, Compare, S>(
    outputs: &[T],
    is_indexed: IsIndexed,
    compare: Compare,
    hasher: S,
) -> Option<Vec<T>>
where
    T: Clone + Eq + Hash,
    IsIndexed: Fn(&T) -> bool,
    Compare: Fn(&T, &T) -> std::cmp::Ordering,
    S: BuildHasher,
{
    let mut seen: HashSet<&T, S> = HashSet::with_hasher(hasher);
    let mut collisions = Vec::new();
    for output in outputs {
        // The indexed predicate runs first so a colliding occurrence never
        // enters the set; `insert` then reports sibling membership in
        // expected constant time.
        if is_indexed(output) || !seen.insert(output) {
            collisions.push(output.clone());
        }
    }
    if collisions.is_empty() {
        return None;
    }
    if collisions.len() > 1 {
        collisions.sort_by(compare);
    }
    Some(collisions)
}

/// How many rule names a multi-name rejection reports before summarising.
///
/// The diagnostic exists to tell a manifest author which selector went wrong,
/// not to echo a selector back. A cap keeps the message useful and the
/// rejection's cost linear in the selector's length, however large the list.
pub(super) const MAX_REPORTED_RULE_SELECTORS: usize = 8;

/// Select the `limit` lexically smallest names, in ascending order.
///
/// The result is the stable ascending order of the retained names, so a
/// selector small enough to report in full renders exactly as a full sort
/// would, duplicates and their relative order included. Only retained names
/// are cloned: at most `limit` of them, after one pass that makes at most
/// `names.len() * limit` comparisons.
pub(super) fn smallest_names(names: &[String], limit: usize) -> Vec<String> {
    let capacity = if names.len() < limit {
        names.len()
    } else {
        limit
    };
    let mut kept: Vec<&str> = Vec::with_capacity(capacity);
    let mut index = 0;
    // Indexed iteration keeps the Kani harnesses in
    // `crate::ir::from_manifest::verification` tractable; an iterator chain
    // here defeats their loop unwinding bounds.
    while let Some(name) = names.get(index) {
        insert_bounded(&mut kept, name.as_str(), limit);
        index += 1;
    }
    let mut selected = Vec::with_capacity(kept.len());
    let mut position = 0;
    while let Some(name) = kept.get(position) {
        selected.push((*name).to_owned());
        position += 1;
    }
    selected
}

/// Insert `name` into the bounded ascending prefix `kept`.
///
/// The scan stops at the first entry `name` sorts before, so equal names keep
/// their input order. A full prefix drops its largest entry only when `name`
/// sorts before it; otherwise `name` is discarded without being cloned.
fn insert_bounded<'a>(kept: &mut Vec<&'a str>, name: &'a str, limit: usize) {
    let mut position = 0;
    while let Some(candidate) = kept.get(position) {
        if string_cmp(name, candidate) == std::cmp::Ordering::Less {
            break;
        }
        position += 1;
    }
    if kept.len() < limit {
        kept.insert(position, name);
    } else if position < limit {
        kept.pop();
        kept.insert(position, name);
    }
}

/// Order two strings for deterministic rule-name sorting.
#[cfg(not(kani))]
fn string_cmp(left: &str, right: &str) -> std::cmp::Ordering {
    record_string_comparison();
    left.cmp(right)
}

/// Order two strings for deterministic rule-name sorting.
///
/// The Kani build compares only first bytes, matching the harnesses'
/// single-byte symbolic names.
#[cfg(kani)]
fn string_cmp(left: &str, right: &str) -> std::cmp::Ordering {
    first_byte_cmp(left, right)
}

#[cfg(all(test, not(kani)))]
thread_local! {
    /// Rule-name comparisons made by the current thread.
    static STRING_COMPARISONS: Cell<usize> = const { Cell::new(0) };
}

/// Count one rule-name comparison in test builds.
#[cfg(all(test, not(kani)))]
fn record_string_comparison() {
    STRING_COMPARISONS.with(|count| count.set(count.get() + 1));
}

/// Skip rule-name comparison counting outside test builds.
///
/// No Kani twin: the Kani `string_cmp` compares only first bytes and never
/// records, so nothing in that build would call this.
#[cfg(all(not(test), not(kani)))]
const fn record_string_comparison() {}

/// Reset the test-only rule-name comparison count on this thread.
///
/// Sorting tests read a difference, so a count left over from an earlier test
/// on the same thread would make the measurement meaningless.
#[cfg(all(test, not(kani)))]
pub(super) fn reset_string_comparisons() {
    STRING_COMPARISONS.with(|count| count.set(0));
}

/// Report how many rule-name comparisons this thread has made.
#[cfg(all(test, not(kani)))]
pub(super) fn string_comparisons() -> usize {
    STRING_COMPARISONS.with(Cell::get)
}

/// Sort duplicate output paths in place.
///
/// A no-op in the Kani build.
#[cfg(kani)]
pub(super) fn sort_paths(_paths: &mut [Utf8PathBuf]) {}

/// Report whether `output` already appears in the seen-output slice.
#[cfg(kani)]
pub(super) fn has_seen_output(seen: &[&Utf8PathBuf], output: &Utf8PathBuf) -> bool {
    let mut index = 0;
    while index < seen.len() {
        if let Some(candidate) = seen.get(index)
            && path_eq(candidate.as_path(), output.as_path())
        {
            return true;
        }
        index += 1;
    }
    false
}
