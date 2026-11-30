//! Prerequisite-cycle detection for the selection model.
//!
//! The model finds a cycle by repeatedly removing entries that nothing still
//! waits on, where production uses a depth-first search. That difference is the
//! point: a detector written from the production traversal would agree with it
//! by construction and could not corroborate it.

use super::{ModelEntry, ModelManifest};

/// A prerequisite cycle, if the graph has one.
///
/// Repeatedly removes entries whose outputs no unresolved entry still waits on;
/// whatever remains is a cycle. The reported path starts at the smallest member
/// of the remaining set and follows declared prerequisites until it returns to
/// that member.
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
    entry.prereqs.iter().any(|prereq| {
        produced.contains(&prereq.as_str())
            && unresolved
                .iter()
                .any(|other| other.outputs.iter().any(|output| output == prereq))
    })
}

/// Follow declared prerequisites from the smallest remaining output.
fn cycle_path(manifest: &ModelManifest, remaining: &[&ModelEntry]) -> Option<Vec<String>> {
    let mut members: Vec<&str> = remaining
        .iter()
        .flat_map(|entry| entry.outputs.iter().map(String::as_str))
        .collect();
    members.sort_unstable();
    let start = *members.first()?;
    let mut path = vec![start.to_owned()];
    let mut current = start.to_owned();
    for _ in 0..=members.len() {
        let entry = manifest
            .entries()
            .find(|entry| entry.outputs.iter().any(|output| *output == current))?;
        let next = entry
            .prereqs
            .iter()
            .find(|prereq| members.contains(&prereq.as_str()))?
            .clone();
        path.push(next.clone());
        if next == start {
            return Some(path);
        }
        current = next;
    }
    Some(path)
}
