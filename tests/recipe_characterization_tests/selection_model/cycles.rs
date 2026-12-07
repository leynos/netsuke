//! Prerequisite-cycle detection for the selection model.
//!
//! The model finds a cycle by repeatedly removing entries that nothing still
//! waits on, where production uses a depth-first search. That difference is the
//! point: a detector written from the production traversal would agree with it
//! by construction and could not corroborate it.
//!
//! Once no entry can be removed, the remainder is a set of nodes that each
//! wait, directly or through others, on another. [`cycle_path`] then walks from
//! the smallest member until a node repeats, which is a genuine cycle rather
//! than the path that led into it, and rotates that cycle so its own smallest
//! member comes first — the same statement `POL-CYCLES` makes.

use std::collections::BTreeSet;

use super::{ModelEntry, ModelManifest, same_output};

/// A prerequisite cycle, if the graph has one.
pub(super) fn cycle(manifest: &ModelManifest) -> Option<Vec<String>> {
    let produced: Vec<&str> = manifest
        .entries()
        .flat_map(|entry| entry.outputs.iter().map(String::as_str))
        .collect();
    let mut unresolved: Vec<&ModelEntry> = manifest.entries().collect();
    loop {
        let remaining: Vec<&ModelEntry> = unresolved
            .iter()
            .copied()
            .filter(|entry| entry_still_blocked(entry, &produced, &unresolved))
            .collect();
        if remaining.len() == unresolved.len() {
            break;
        }
        unresolved = remaining;
    }
    if unresolved.is_empty() {
        return None;
    }
    cycle_path(manifest, &unresolved)
}

/// Whether one entry still waits on an output some unresolved entry produces.
fn entry_still_blocked(entry: &ModelEntry, produced: &[&str], unresolved: &[&ModelEntry]) -> bool {
    // Prerequisites are compared as output paths, not as raw strings, so a
    // prerequisite written `./out` is the same edge as `out` — the same
    // relation `AXIOM-PATH-EQ` gives production.
    entry.prereqs.iter().any(|prereq| {
        produced.iter().any(|output| same_output(output, prereq))
            && unresolved.iter().any(|other| {
                other
                    .outputs
                    .iter()
                    .any(|output| same_output(output, prereq))
            })
    })
}

/// Walk from the smallest remaining output until a node repeats, and report
/// that cycle rotated to its own smallest member.
fn cycle_path(manifest: &ModelManifest, remaining: &[&ModelEntry]) -> Option<Vec<String>> {
    let members: BTreeSet<&str> = remaining
        .iter()
        .flat_map(|entry| entry.outputs.iter().map(String::as_str))
        .collect();
    let start = *members.iter().next()?;
    let mut path = vec![start.to_owned()];
    let mut current = start.to_owned();
    loop {
        let next = next_member_prereq(manifest, &members, &current)?;
        if let Some(position) = path.iter().position(|node| *node == next) {
            return path.get(position..).map(close_cycle);
        }
        path.push(next.clone());
        current = next;
    }
}

/// The first prerequisite of `current` that the remaining set produces.
fn next_member_prereq(
    manifest: &ModelManifest,
    members: &BTreeSet<&str>,
    current: &str,
) -> Option<String> {
    manifest
        .entries()
        .find(|entry| {
            entry
                .outputs
                .iter()
                .any(|output| same_output(output, current))
        })?
        .prereqs
        .iter()
        .find(|prereq| members.iter().any(|member| same_output(member, prereq)))
        .cloned()
}

/// Rotate a cycle so its smallest member comes first and close it.
fn close_cycle(cycle: &[String]) -> Vec<String> {
    let smallest = cycle
        .iter()
        .enumerate()
        .min_by(|left, right| left.1.cmp(right.1))
        .map_or(0, |(index, _)| index);
    let (head, tail) = cycle.split_at(smallest);
    let mut rotated: Vec<String> = tail.iter().chain(head).cloned().collect();
    if let Some(first) = rotated.first().cloned() {
        rotated.push(first);
    }
    rotated
}
