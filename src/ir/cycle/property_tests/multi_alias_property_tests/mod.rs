//! Generated multi-alias graphs keep analysis proportional to the manifest.
//!
//! Every generated edge declares two or three explicit aliases and up to two
//! implicit aliases, carries at least one absent dependency, and may gain one
//! forward back arc that closes a cycle. The properties compare the detector's
//! scan count and missing-record count with the declared dependency entries,
//! check that each witness pair is a real dependency of its producer, and
//! compare cycle presence with the independent edge-level oracle.

mod graph;

use std::collections::HashMap;

use camino::{Utf8Path, Utf8PathBuf};
use proptest::prelude::*;

use self::graph::{
    AliasCounts, BackArcKind, BackArcSpec, build_graph, declared_entries, graph_strategy,
};
use super::super::super::graph::{BuildEdge, BuildGraph};
use super::super::analyse;
use super::super::scan_counter::dependency_scans;
use super::edge_oracle::edge_graph_has_cycle;

/// Describe every invariant the analysis of `graph` violates.
fn analysis_violations(graph: &BuildGraph) -> Vec<String> {
    let declared = declared_entries(graph);
    let report = analyse(graph);
    let mut violations = Vec::new();

    if report.missing_dependencies.len() > declared {
        violations.push(format!(
            "{} missing records exceed {declared} declared entries",
            report.missing_dependencies.len(),
        ));
    }
    if dependency_scans() > declared {
        violations.push(format!(
            "{} dependency scans exceed {declared} declared entries",
            dependency_scans(),
        ));
    }
    if let Some(cycle) = report.cycle.as_ref() {
        violations.extend(witness_violations(cycle, graph));
    }
    if report.cycle.is_some() != edge_graph_has_cycle(graph) {
        violations.push("cycle presence disagrees with the edge-level oracle".to_owned());
    }
    if report.cycle.is_none() {
        violations.extend(missing_record_violations(
            &report.missing_dependencies,
            graph,
        ));
    }
    violations
}

/// Describe every place `cycle` fails to be a real, closed alias path.
fn witness_violations(cycle: &[Utf8PathBuf], graph: &BuildGraph) -> Vec<String> {
    let mut violations = Vec::new();
    if cycle.len() < 2 || cycle.first() != cycle.last() {
        violations.push(format!("cycle {cycle:?} is not closed"));
    }
    for pair in cycle.windows(2) {
        let [left, right] = pair else {
            continue;
        };
        let Some((_, edge)) = graph.target_for_output(left.as_path()) else {
            violations.push(format!("cycle node {left} has no producing edge"));
            continue;
        };
        if !declares_dependency(edge, right) {
            violations.push(format!(
                "cycle arc {left} -> {right} is not a declared dependency",
            ));
        }
    }
    violations
}

/// Describe every place retained records fail the exact per-entry contract.
///
/// Only an acyclic report is exact: a detected cycle stops traversal, so later
/// absent entries are legitimately unreported.
fn missing_record_violations(
    records: &[(Utf8PathBuf, Utf8PathBuf)],
    graph: &BuildGraph,
) -> Vec<String> {
    let mut violations = Vec::new();
    let expected = expected_absent_entries(graph);
    let actual = collect_record_counts(records, graph, &mut violations);
    compare_record_counts(&expected, &actual, &mut violations);
    violations
}

/// Count the absent dependency entries the graph declares.
fn expected_absent_entries(graph: &BuildGraph) -> HashMap<&Utf8Path, usize> {
    let mut expected = HashMap::new();
    for edge in graph.edges() {
        for dependency in declared_dependencies(edge) {
            if graph.target_for_output(dependency.as_path()).is_none() {
                *expected.entry(dependency.as_path()).or_default() += 1;
            }
        }
    }
    expected
}

/// Count the retained records and report records that name no declaring edge.
fn collect_record_counts<'records>(
    records: &'records [(Utf8PathBuf, Utf8PathBuf)],
    graph: &BuildGraph,
    violations: &mut Vec<String>,
) -> HashMap<&'records Utf8Path, usize> {
    let mut actual = HashMap::new();
    for (alias, dependency) in records {
        *actual.entry(dependency.as_path()).or_default() += 1;
        let Some((_, owner)) = graph.target_for_output(alias.as_path()) else {
            violations.push(format!("record alias {alias} has no producing edge"));
            continue;
        };
        if !declares_dependency(owner, dependency) {
            violations.push(format!(
                "record ({alias}, {dependency}) names an edge that does not declare it",
            ));
        }
    }
    actual
}

/// Compare the declared absent entries with the retained record counts.
fn compare_record_counts(
    expected: &HashMap<&Utf8Path, usize>,
    actual: &HashMap<&Utf8Path, usize>,
    violations: &mut Vec<String>,
) {
    compare_expected_counts(expected, actual, violations);
    compare_unexpected_counts(expected, actual, violations);
}

/// Report declared absent entries whose record count is wrong.
fn compare_expected_counts(
    expected: &HashMap<&Utf8Path, usize>,
    actual: &HashMap<&Utf8Path, usize>,
    violations: &mut Vec<String>,
) {
    for (dependency, count) in expected {
        let seen = actual.get(dependency).copied().unwrap_or(0);
        if seen != *count {
            violations.push(format!(
                "missing dependency {dependency} has {seen} records, expected {count}",
            ));
        }
    }
}

/// Report retained records whose dependency is not an absent declared entry.
fn compare_unexpected_counts(
    expected: &HashMap<&Utf8Path, usize>,
    actual: &HashMap<&Utf8Path, usize>,
    violations: &mut Vec<String>,
) {
    for dependency in actual.keys() {
        if !expected.contains_key(dependency) {
            violations.push(format!(
                "missing dependency {dependency} is not an absent declared entry",
            ));
        }
    }
}

/// Iterate every dependency entry an edge declares.
fn declared_dependencies(edge: &BuildEdge) -> impl Iterator<Item = &Utf8PathBuf> {
    edge.inputs
        .iter()
        .chain(&edge.implicit_deps)
        .chain(&edge.order_only_deps)
}

/// Return whether `edge` declares `dependency` in any dependency class.
fn declares_dependency(edge: &BuildEdge, dependency: &Utf8PathBuf) -> bool {
    declared_dependencies(edge).any(|declared| declared == dependency)
}

/// Build a two-edge graph whose only cycle closes through an implicit alias.
fn representative_cyclic_graph() -> BuildGraph {
    let counts = [
        AliasCounts {
            explicit: 2,
            implicit: 1,
        },
        AliasCounts {
            explicit: 2,
            implicit: 1,
        },
    ];
    let extras = [Vec::new(), Vec::new()];
    let back_arc = BackArcSpec {
        kind: BackArcKind::ImplicitOutput,
        from: 0,
        to: 1,
        alias: 0,
    };
    build_graph(&counts, &extras, back_arc)
}

proptest! {
    /// Generated multi-alias graphs keep analysis within the declared bounds
    /// and report only real alias paths.
    #[test]
    fn analysis_stays_within_declared_bounds(
        (alias_counts, extra_deps, back_arc) in graph_strategy()
    ) {
        let graph = build_graph(&alias_counts, &extra_deps, back_arc);
        let violations = analysis_violations(&graph);
        prop_assert!(
            violations.is_empty(),
            "graph violated cycle-analysis invariants: {violations:?}",
        );
    }
}

/// The generated shapes are reachable: an acyclic graph with missing records
/// and a cyclic graph closed through a non-first alias both satisfy the
/// invariants.
#[test]
fn representative_generated_shapes_satisfy_the_invariants() {
    let counts = [
        AliasCounts {
            explicit: 2,
            implicit: 1,
        },
        AliasCounts {
            explicit: 2,
            implicit: 0,
        },
    ];
    let acyclic = build_graph(
        &counts,
        &[Vec::new(), Vec::new()],
        BackArcSpec {
            kind: BackArcKind::None,
            from: 0,
            to: 1,
            alias: 0,
        },
    );
    let cyclic = representative_cyclic_graph();

    let acyclic_violations = analysis_violations(&acyclic);
    assert!(
        acyclic_violations.is_empty(),
        "acyclic representative violated invariants: {acyclic_violations:?}",
    );
    let cyclic_violations = analysis_violations(&cyclic);
    assert!(
        cyclic_violations.is_empty(),
        "cyclic representative violated invariants: {cyclic_violations:?}",
    );
    assert!(
        analyse(&acyclic).cycle.is_none(),
        "the acyclic representative must stay acyclic",
    );
    let cyclic_witness = analyse(&cyclic)
        .cycle
        .expect("the cyclic representative must report a cycle");
    assert!(
        cyclic_witness.contains(&Utf8PathBuf::from("n1i0")),
        "the witness must close through the implicit alias: {cyclic_witness:?}",
    );
    assert!(
        declared_entries(&acyclic) > 0,
        "the missing-record bound must be exercised",
    );
}

/// The exact-record checker rejects wrong aliases and resolved dependencies.
#[test]
fn missing_record_checker_rejects_invalid_records() {
    let counts = [
        AliasCounts {
            explicit: 2,
            implicit: 1,
        },
        AliasCounts {
            explicit: 2,
            implicit: 1,
        },
    ];
    let graph = build_graph(
        &counts,
        &[Vec::new(), Vec::new()],
        BackArcSpec {
            kind: BackArcKind::None,
            from: 0,
            to: 1,
            alias: 0,
        },
    );
    let absent = Utf8PathBuf::from("absent-0-0");
    let wrong_owner = vec![(Utf8PathBuf::from("n1a0"), absent)];
    assert!(
        !missing_record_violations(&wrong_owner, &graph).is_empty(),
        "a record must name the edge that declares the dependency",
    );
    let resolved = vec![(Utf8PathBuf::from("n0a0"), Utf8PathBuf::from("n1a0"))];
    assert!(
        !missing_record_violations(&resolved, &graph).is_empty(),
        "a resolved dependency must not be recorded as missing",
    );
}

/// An absent order-only entry is checked like every other dependency class.
#[test]
fn missing_record_check_covers_order_only_entries() {
    let counts = [
        AliasCounts {
            explicit: 2,
            implicit: 1,
        },
        AliasCounts {
            explicit: 2,
            implicit: 1,
        },
    ];
    let mut graph = build_graph(
        &counts,
        &[Vec::new(), Vec::new()],
        BackArcSpec {
            kind: BackArcKind::None,
            from: 0,
            to: 1,
            alias: 0,
        },
    );
    let mut edge = graph
        .edges()
        .next()
        .cloned()
        .expect("the generated graph has an edge");
    edge.order_only_deps
        .push(Utf8PathBuf::from("absent-order-only"));
    assert!(
        graph.replace_edge_for_output(Utf8PathBuf::from("n0a0").as_path(), edge),
        "the generated graph contains the edge's first alias",
    );

    let violations = analysis_violations(&graph);

    assert!(
        violations.is_empty(),
        "the order-only record must satisfy the exact-record contract: {violations:?}",
    );
}
