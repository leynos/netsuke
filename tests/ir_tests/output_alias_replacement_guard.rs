//! Regression tests for `BuildGraph::replace_edge_for_output` alias guards.
//!
//! The production guard rejects a replacement when either its explicit or its
//! implicit output aliases differ from the stored edge. These cases pin each
//! half of that disjunction independently, so the `||` cannot weaken to `&&`
//! without a failure.

use std::collections::{BTreeMap, BTreeSet};

use anyhow::{Context, Result, ensure};
use camino::{Utf8Path, Utf8PathBuf};
use netsuke::ir::{BuildEdge, BuildGraph, DependencyOrder, EdgeId, EdgeOutputVisibility};
use rstest::{fixture, rstest};

/// Every output alias owned by the fixture's target edge.
const TARGET_ALIASES: [&str; 4] = ["out", "out.extra", "out.d", "out.log"];
/// Explicit alias a changed case substitutes for the stored `out.extra`.
const RENAMED_EXPLICIT_ALIAS: &str = "out.renamed";
/// Implicit alias a changed case substitutes for the stored `out.log`.
const RENAMED_IMPLICIT_ALIAS: &str = "out.renamed.log";

/// Fixture graph plus the identities of its target and unrelated edges.
type AliasGraph = (BuildGraph, EdgeId, EdgeId);

/// Alias identity, stored key, and resolved edge recorded for one alias.
type AliasState = (EdgeId, Utf8PathBuf, BuildEdge);

/// Every observable graph fact captured before a replacement attempt.
#[derive(Debug, PartialEq)]
struct GraphSnapshot {
    /// Canonical edges in arena insertion order.
    edges: Vec<BuildEdge>,
    /// Per-alias index state, including each resolved edge.
    aliases: BTreeMap<Utf8PathBuf, AliasState>,
    /// Every indexed output alias.
    alias_set: BTreeSet<Utf8PathBuf>,
    /// Number of canonical edges.
    edge_count: usize,
    /// Number of output aliases.
    output_count: usize,
}

/// Convert string aliases into owned path buffers for a fixture edge.
fn path_bufs(names: &[&str]) -> Vec<Utf8PathBuf> {
    names.iter().map(|name| Utf8PathBuf::from(*name)).collect()
}

/// Build a graph whose target edge owns two explicit and two implicit aliases.
#[fixture]
fn alias_graph() -> AliasGraph {
    let target = BuildEdge {
        action_id: "target".into(),
        inputs: path_bufs(&["in"]),
        implicit_deps: Vec::new(),
        dependency_order: DependencyOrder::Parallel,
        explicit_outputs: path_bufs(&["out", "out.extra"]),
        implicit_outputs: path_bufs(&["out.d", "out.log"]),
        order_only_deps: Vec::new(),
        progress_label: None,
        phony: false,
        always: false,
        output_visibility: EdgeOutputVisibility::Buffered,
    };
    let other = BuildEdge {
        action_id: "other".into(),
        explicit_outputs: path_bufs(&["other"]),
        implicit_outputs: Vec::new(),
        ..target.clone()
    };
    let mut graph = BuildGraph::default();
    let target_edge_id = match graph.insert_edge(target) {
        Ok(edge_id) => edge_id,
        Err(error) => panic!("fixture target aliases must be unique: {error}"),
    };
    let other_edge_id = match graph.insert_edge(other) {
        Ok(edge_id) => edge_id,
        Err(error) => panic!("fixture unrelated alias must be unique: {error}"),
    };
    (graph, target_edge_id, other_edge_id)
}

/// Capture edges, alias identities, stored keys, resolved edges, and counts.
///
/// # Errors
///
/// Returns an error when an indexed alias does not resolve to its edge.
fn snapshot_graph(graph: &BuildGraph) -> Result<GraphSnapshot> {
    let mut aliases = BTreeMap::new();
    for alias in graph.output_paths() {
        let (stored_key, edge) = graph
            .target_for_output(alias.as_path())
            .with_context(|| format!("indexed alias {alias} must resolve"))?;
        let edge_id = graph
            .edge_id_for_output(alias.as_path())
            .with_context(|| format!("indexed alias {alias} must have an identity"))?;
        aliases.insert(
            alias.clone(),
            (edge_id, stored_key.to_owned(), edge.clone()),
        );
    }
    Ok(GraphSnapshot {
        edges: graph.edges().cloned().collect(),
        aliases,
        alias_set: graph.output_paths().cloned().collect(),
        edge_count: graph.edge_count(),
        output_count: graph.output_count(),
    })
}

/// Build the case's replacement, changing only the requested alias collection.
fn replacement_for(stored: &BuildEdge, change_explicit: bool, change_implicit: bool) -> BuildEdge {
    let mut replacement = stored.clone();
    replacement.always = true;
    if change_explicit {
        replacement.explicit_outputs = path_bufs(&["out", RENAMED_EXPLICIT_ALIAS]);
    }
    if change_implicit {
        replacement.implicit_outputs = path_bufs(&["out.d", RENAMED_IMPLICIT_ALIAS]);
    }
    replacement
}

/// List the aliases a case introduces beyond those the fixture indexed.
fn fresh_aliases(change_explicit: bool, change_implicit: bool) -> Vec<Utf8PathBuf> {
    let mut aliases = Vec::new();
    if change_explicit {
        aliases.push(Utf8PathBuf::from(RENAMED_EXPLICIT_ALIAS));
    }
    if change_implicit {
        aliases.push(Utf8PathBuf::from(RENAMED_IMPLICIT_ALIAS));
    }
    aliases
}

/// Assert a refusal left every edge, alias, key, and count unchanged.
///
/// # Errors
///
/// Returns an error when any observable graph fact changed.
fn assert_rejected_replacement_unchanged(
    case_label: &str,
    graph: &BuildGraph,
    before: &GraphSnapshot,
    fresh_aliases: &[Utf8PathBuf],
) -> Result<()> {
    let after = snapshot_graph(graph)?;
    ensure!(
        after == *before,
        "case {case_label}: a rejected replacement must leave the graph unchanged"
    );
    for alias in fresh_aliases {
        ensure!(
            graph.edge_id_for_output(alias.as_path()).is_none(),
            "case {case_label}: rejected alias {alias} must not enter the output index"
        );
    }
    let stored = graph
        .edges()
        .next()
        .context("fixture must retain its target edge after a rejection")?;
    ensure!(
        !stored.always,
        "case {case_label}: a rejected replacement must not replace the stored edge"
    );
    Ok(())
}

/// Assert an accepted replacement swapped the edge and preserved every alias.
///
/// # Errors
///
/// Returns an error when an alias identity, resolution, or count changed.
fn assert_alias_preserving_replacement(
    case_label: &str,
    graph: &BuildGraph,
    before: &GraphSnapshot,
    expected_replacement: &BuildEdge,
) -> Result<()> {
    let after = snapshot_graph(graph)?;
    ensure!(
        after.alias_set == before.alias_set,
        "case {case_label}: replacement must retain every output alias"
    );
    ensure!(
        after.edge_count == before.edge_count,
        "case {case_label}: replacement must not add a canonical edge"
    );
    ensure!(
        after.output_count == before.output_count,
        "case {case_label}: replacement must not add an output alias"
    );

    let first_edge = graph
        .edges()
        .next()
        .context("fixture must retain its target edge after replacement")?;
    ensure!(
        first_edge == expected_replacement,
        "case {case_label}: the canonical edge must be the replacement"
    );

    for alias_name in TARGET_ALIASES {
        let alias = Utf8Path::new(alias_name);
        let recorded = before
            .aliases
            .get(alias)
            .with_context(|| format!("case {case_label}: snapshot must contain alias {alias}"))?;
        ensure!(
            graph.edge_id_for_output(alias) == Some(recorded.0),
            "case {case_label}: target alias {alias} must keep its edge identity"
        );
        let (_, resolved) = graph
            .target_for_output(alias)
            .with_context(|| format!("case {case_label}: alias {alias} must stay indexed"))?;
        ensure!(
            resolved == expected_replacement,
            "case {case_label}: target alias {alias} must resolve to the replacement"
        );
        ensure!(
            std::ptr::eq(resolved, first_edge),
            "case {case_label}: target alias {alias} must resolve to the canonical edge"
        );
    }

    let other = Utf8Path::new("other");
    let recorded_other = before
        .aliases
        .get(other)
        .context("snapshot must contain the unrelated alias")?;
    ensure!(
        graph.edge_id_for_output(other) == Some(recorded_other.0),
        "case {case_label}: the unrelated edge must keep its identity"
    );
    let (_, resolved_other) = graph
        .target_for_output(other)
        .context("the unrelated alias must stay indexed")?;
    ensure!(
        resolved_other == &recorded_other.2,
        "case {case_label}: the unrelated edge must remain unchanged"
    );
    Ok(())
}

/// Name a case from its alias-change flags for assertion diagnostics.
const fn case_label(change_explicit: bool, change_implicit: bool) -> &'static str {
    match (change_explicit, change_implicit) {
        (false, false) => "both_unchanged",
        (true, false) => "explicit_changed",
        (false, true) => "implicit_changed",
        (true, true) => "both_changed",
    }
}

#[rstest]
#[case::both_unchanged(false, false, true)]
#[case::explicit_changed(true, false, false)]
#[case::implicit_changed(false, true, false)]
#[case::both_changed(true, true, false)]
fn replace_edge_for_output_guard(
    alias_graph: AliasGraph,
    #[case] change_explicit: bool,
    #[case] change_implicit: bool,
    #[case] expected: bool,
) -> Result<()> {
    let case_name = case_label(change_explicit, change_implicit);
    let (mut graph, target_edge_id, other_edge_id) = alias_graph;
    ensure!(
        graph.edge_id_for_output(Utf8Path::new("out")) == Some(target_edge_id),
        "fixture must index the target edge under out"
    );
    ensure!(
        graph.edge_id_for_output(Utf8Path::new("other")) == Some(other_edge_id),
        "fixture must index the unrelated edge under other"
    );
    let stored = graph
        .target_for_output(Utf8Path::new("out"))
        .context("fixture must index the out alias")?
        .1
        .clone();
    let replacement = replacement_for(&stored, change_explicit, change_implicit);
    let expected_replacement = replacement.clone();
    let rejected_aliases = fresh_aliases(change_explicit, change_implicit);
    let before = snapshot_graph(&graph)?;

    let replaced = graph.replace_edge_for_output(Utf8Path::new("out"), replacement);

    ensure!(
        replaced == expected,
        "case {case_name}: replace_edge_for_output must return {expected}"
    );

    if expected {
        assert_alias_preserving_replacement(case_name, &graph, &before, &expected_replacement)
    } else {
        assert_rejected_replacement_unchanged(case_name, &graph, &before, &rejected_aliases)
    }
}
