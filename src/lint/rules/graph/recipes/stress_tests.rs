//! Stress tests for repeated recipe lookups and delegation chains.

use super::super::tests::lowered;
use super::super::{file_outputs, primary_edge};
use super::RecipeScans;
use super::tests::look_up;

/// A long delegation chain is charged per visited rule.
#[test]
fn delegated_rule_visits_are_charged() {
    use std::fmt::Write as _;

    let depth: usize = 8;
    let mut yaml = String::from("netsuke_version: \"1.0.0\"\nrules:\n");
    for index in 0..depth {
        writeln!(yaml, "  - name: base-{index}").expect("writing to a String should succeed");
        if index == 0 {
            yaml.push_str("    command: \"true\"\n");
        } else {
            writeln!(yaml, "    rule: base-{}", index - 1)
                .expect("writing to a String should succeed");
        }
    }
    yaml.push_str(concat!(
        "  - name: first\n",
        "    description: First\n",
        "    rule: base-7\n",
        "  - name: second\n",
        "    description: Second\n",
        "    rule: base-7\n",
        "targets:\n",
        "  - name: one.txt\n",
        "    rule: first\n",
        "  - name: two.txt\n",
        "    rule: second\n",
    ));
    let (manifest, graph) = lowered(&yaml);
    let outputs = file_outputs(&graph);
    let first = primary_edge(&graph, Some(&"one.txt".to_owned()))
        .expect("the first target should lower to an edge");
    let second = primary_edge(&graph, Some(&"two.txt".to_owned()))
        .expect("the second target should lower to an edge");
    // Every name is six bytes plus its separator; add the command entry, the
    // text fingerprint and the scan of "true".
    let visit_cost = depth.saturating_mul("base-7".len().saturating_add(1));
    let limit = visit_cost
        .saturating_add(1)
        .saturating_add(4usize.saturating_mul(4));
    let mut scans = RecipeScans::new(&graph, &manifest, &outputs, limit);
    let referenced = look_up(&mut scans, first.action_id.as_str());
    assert_eq!(
        referenced.map(<[&str]>::len),
        Some(0),
        "the chain names no output, got {referenced:?}"
    );
    assert_eq!(scans.scan_count(), 1, "the first chain should be scanned");
    assert!(!scans.is_incomplete(), "the first chain should fit");
    let refused = look_up(&mut scans, second.action_id.as_str());
    assert!(
        refused.is_none(),
        "the refused lookup should return nothing, got {refused:?}"
    );
    assert!(
        scans.is_incomplete(),
        "the second chain lookup should exhaust the budget"
    );
}

/// A deep delegation chain is walked iteratively, not recursively.
#[test]
fn a_deep_delegation_chain_does_not_overflow_the_stack() {
    use std::fmt::Write as _;

    let depth: usize = 20_000;
    let mut yaml = String::from("netsuke_version: \"1.0.0\"\nrules:\n");
    for index in 0..depth {
        writeln!(yaml, "  - name: r{index}").expect("writing to a String should succeed");
        if index == 0 {
            // Naming the target's output proves the walk reached the bottom
            // command rather than stopping early.
            yaml.push_str("    command: \"touch one.txt\"\n");
        } else {
            writeln!(yaml, "    rule: r{}", index - 1).expect("writing to a String should succeed");
        }
    }
    writeln!(
        yaml,
        "targets:\n  - name: one.txt\n    rule: r{}",
        depth - 1
    )
    .expect("writing to a String should succeed");
    let (manifest, graph) = lowered(&yaml);
    let outputs = file_outputs(&graph);
    let first = primary_edge(&graph, Some(&"one.txt".to_owned()))
        .expect("the target should lower to an edge");
    let mut scans = RecipeScans::new(&graph, &manifest, &outputs, usize::MAX);
    let referenced = look_up(&mut scans, first.action_id.as_str());
    assert_eq!(
        referenced,
        Some(["one.txt"].as_slice()),
        "the walk must reach the bottom command's output, got {referenced:?}"
    );
    assert_eq!(scans.scan_count(), 1, "the deep chain should be scanned");
    assert!(
        !scans.is_incomplete(),
        "the unlimited budget should admit the walk"
    );
}

/// A long delegated name is charged before its hash-map lookup, so a refused
/// second action performs no further lookup or scan.
#[test]
fn long_delegated_names_are_charged_before_lookup() {
    let long = "x".repeat(64);
    let yaml = format!(
        concat!(
            "netsuke_version: \"1.0.0\"\n",
            "rules:\n",
            "  - name: {long}\n",
            "    command: \"true\"\n",
            "  - name: first\n",
            "    description: First\n",
            "    rule: {long}\n",
            "  - name: second\n",
            "    description: Second\n",
            "    rule: {long}\n",
            "targets:\n",
            "  - name: one.txt\n",
            "    rule: first\n",
            "  - name: two.txt\n",
            "    rule: second\n",
        ),
        long = long
    );
    let (manifest, graph) = lowered(&yaml);
    let outputs = file_outputs(&graph);
    let first = primary_edge(&graph, Some(&"one.txt".to_owned()))
        .expect("the first target should lower to an edge");
    let second = primary_edge(&graph, Some(&"two.txt".to_owned()))
        .expect("the second target should lower to an edge");
    // One name visit, one command entry, the text fingerprint and the scan of
    // "true".
    let limit = long
        .len()
        .saturating_add(1)
        .saturating_add(1)
        .saturating_add(4usize.saturating_mul(4));
    let mut scans = RecipeScans::new(&graph, &manifest, &outputs, limit);
    let referenced = look_up(&mut scans, first.action_id.as_str());
    assert_eq!(
        referenced.map(<[&str]>::len),
        Some(0),
        "the long rule names no output, got {referenced:?}"
    );
    assert_eq!(scans.scan_count(), 1, "the first action should be scanned");
    assert_eq!(
        scans.lookup_count(),
        1,
        "the first action should look up its one delegated name"
    );
    assert!(!scans.is_incomplete(), "the first action should fit");
    let refused = look_up(&mut scans, second.action_id.as_str());
    assert!(
        refused.is_none(),
        "the refused lookup should return nothing, got {refused:?}"
    );
    assert!(
        scans.is_incomplete(),
        "the second name charge should exhaust the budget"
    );
    assert_eq!(scans.scan_count(), 1, "the refused lookup should not scan");
    assert_eq!(
        scans.lookup_count(),
        1,
        "the refused second name must not reach the rule index"
    );
}
