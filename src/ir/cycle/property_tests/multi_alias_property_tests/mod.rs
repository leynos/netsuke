//! Generated multi-alias graphs keep analysis proportional to the manifest.
//!
//! Every generated edge declares two or three explicit aliases and up to two
//! implicit aliases, carries at least one absent dependency, and may gain one
//! forward back arc that closes a cycle. The properties compare the detector's
//! scan count and missing-record count with the declared dependency entries,
//! check that each witness pair is a real dependency of its producer, and
//! compare cycle presence with the independent edge-level oracle.

mod graph;

use camino::Utf8PathBuf;
use proptest::prelude::*;

use self::graph::{
    AliasCounts, BackArcKind, BackArcSpec, build_graph, declared_entries, graph_strategy,
};
use super::super::super::graph::{BuildEdge, BuildGraph};
use super::super::analyse;
use super::super::scan_counter::dependency_scans;
use super::edge_oracle::{edge_graph_has_cycle, expected_missing_records};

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
        violations.extend(record_comparison_violations(graph, &report));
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

/// Compare an acyclic report with the independent walk, honouring truncation.
fn record_comparison_violations(
    graph: &BuildGraph,
    report: &super::super::CycleDetectionReport,
) -> Vec<String> {
    let Some(expected) = expected_missing_records(graph) else {
        return vec![
            "acyclic report disagreed with the independent walk, which found a cycle".to_owned(),
        ];
    };
    if !report.truncated {
        return if expected == report.missing_dependencies {
            Vec::new()
        } else {
            vec![format!(
                "missing records {:?} differ from the independent expectation {expected:?}",
                report.missing_dependencies,
            )]
        };
    }
    let retained = report.missing_dependencies.len();
    let Some(prefix) = expected.get(..retained) else {
        return vec![format!(
            "truncated report retained {retained} records but only {} are expected",
            expected.len(),
        )];
    };
    let mut violations = Vec::new();
    if prefix != report.missing_dependencies.as_slice() {
        violations.push(format!(
            "truncated records {:?} are not the independent prefix {prefix:?}",
            report.missing_dependencies,
        ));
    }
    if retained >= expected.len() {
        violations.push("a truncated report must drop at least one expected record".to_owned());
    }
    violations
}

/// Build a test edge from its output and dependency lists.
fn test_edge(
    outputs: &[&str],
    inputs: &[&str],
    implicit: &[&str],
    order_only: &[&str],
) -> BuildEdge {
    BuildEdge {
        action_id: "test".into(),
        progress_label: None,
        inputs: inputs.iter().map(Utf8PathBuf::from).collect(),
        implicit_deps: implicit.iter().map(Utf8PathBuf::from).collect(),
        dependency_order: crate::ir::DependencyOrder::Parallel,
        explicit_outputs: outputs.iter().map(Utf8PathBuf::from).collect(),
        implicit_outputs: Vec::new(),
        order_only_deps: order_only.iter().map(Utf8PathBuf::from).collect(),
        phony: false,
        always: false,
        output_visibility: crate::ir::EdgeOutputVisibility::default(),
    }
}

/// The independent walk distinguishes entry aliases and per-edge multiplicity.
#[test]
fn missing_oracle_distinguishes_entry_aliases_and_per_edge_multiplicity() {
    let mut graph = BuildGraph::default();
    graph
        .insert_edge(test_edge(&["n0a0", "n0a1"], &["shared"], &[], &[]))
        .expect("test graph output aliases must be unique");
    graph
        .insert_edge(test_edge(&["n1a0"], &["shared"], &[], &[]))
        .expect("test graph output aliases must be unique");

    let expected = expected_missing_records(&graph).expect("the graph is acyclic");

    assert_eq!(
        expected,
        vec![
            (Utf8PathBuf::from("n0a0"), Utf8PathBuf::from("shared")),
            (Utf8PathBuf::from("n1a0"), Utf8PathBuf::from("shared")),
        ],
        "each edge records the shared absent entry under its own entry alias",
    );
    assert_ne!(
        expected,
        vec![
            (Utf8PathBuf::from("n0a0"), Utf8PathBuf::from("shared")),
            (Utf8PathBuf::from("n0a0"), Utf8PathBuf::from("shared")),
        ],
        "aggregating both records under one alias must be rejected",
    );
    assert!(
        analysis_violations(&graph).is_empty(),
        "the detector must agree with the independent walk",
    );
}

/// The independent walk covers absent order-only entries.
#[test]
fn missing_oracle_covers_order_only_entries() {
    let mut graph = BuildGraph::default();
    graph
        .insert_edge(test_edge(&["n0a0"], &[], &[], &["absent-order-only"]))
        .expect("test graph output aliases must be unique");

    let expected = expected_missing_records(&graph).expect("the graph is acyclic");

    assert_eq!(
        expected,
        vec![(
            Utf8PathBuf::from("n0a0"),
            Utf8PathBuf::from("absent-order-only"),
        )],
        "the absent order-only entry must be recorded",
    );
    assert!(
        analysis_violations(&graph).is_empty(),
        "the detector must agree with the independent walk",
    );
}

/// The independent walk returns no complete record set for a cyclic graph.
#[test]
fn missing_oracle_reports_cycles_as_unknown() {
    let mut graph = BuildGraph::default();
    graph
        .insert_edge(test_edge(&["a"], &["b"], &[], &[]))
        .expect("test graph output aliases must be unique");
    graph
        .insert_edge(test_edge(&["b"], &["a"], &[], &[]))
        .expect("test graph output aliases must be unique");

    assert!(
        expected_missing_records(&graph).is_none(),
        "a cyclic graph has no complete record set",
    );
}

/// A truncated report is a proper prefix of the independent walk.
#[test]
fn truncated_report_matches_the_independent_prefix() {
    let alias = "a".repeat(4_096);
    let dependencies = (0..256)
        .map(|index| format!("dependency{index:04}"))
        .collect::<Vec<_>>();
    let inputs = dependencies.iter().map(String::as_str).collect::<Vec<_>>();
    let mut graph = BuildGraph::default();
    graph
        .insert_edge(test_edge(&[alias.as_str()], &inputs, &[], &[]))
        .expect("test graph output aliases must be unique");

    let expected = expected_missing_records(&graph).expect("the graph is acyclic");
    let report = analyse(&graph);

    assert!(report.truncated, "the long alias must truncate the report");
    assert!(
        report.missing_dependencies.len() < expected.len(),
        "a truncated report must drop at least one record",
    );
    let prefix = expected
        .get(..report.missing_dependencies.len())
        .expect("a truncated report retains no more records than the walk");
    assert_eq!(
        report.missing_dependencies.as_slice(),
        prefix,
        "the retained records must be the independent prefix",
    );
    let declared_bytes = alias.len() + dependencies.iter().map(String::len).sum::<usize>();
    let retained_bytes: usize = report
        .missing_dependencies
        .iter()
        .map(|(dependent, dependency)| dependent.as_str().len() + dependency.as_str().len())
        .sum();
    assert!(
        retained_bytes <= super::super::diagnostics::budget_for(declared_bytes),
        "retained {retained_bytes} bytes must stay within the budget",
    );
}
