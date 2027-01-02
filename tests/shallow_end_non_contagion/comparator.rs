//! Check the non-contagion property for one assignment of opt-ins.
//!
//! The property has five parts, stated once here so the exhaustive enumeration
//! and the property test both check the same thing: the annotated manifest
//! loads; every node that was not opted in keeps its projection; every node
//! that was opted in changed (the witness, without which a case could pass by
//! changing nothing); the node set and default targets are unchanged; and the
//! generated Ninja text is equal outside the opted-in nodes' edges and rules,
//! apart from the cases' declared global effects.
//!
//! Scope and reuse policy: local to the non-contagion test crate. It returns a
//! typed error naming the offending node so a failure reads as evidence rather
//! than a bare assertion.

use crate::annotate::{NodeKind, annotate};
use crate::bases::Base;
use crate::catalogue::FeatureCase;
use crate::projection::Projection;
use camino::{Utf8Path, Utf8PathBuf};
use netsuke::ir::BuildGraph;
use netsuke::manifest;
use std::collections::BTreeSet;

/// One opt-in applied to one node as part of an assignment.
#[derive(Debug, Clone, Copy)]
pub struct AppliedCase<'a> {
    /// The kind of node the opt-in applies to.
    pub kind: NodeKind,
    /// The node's name.
    pub node: &'a str,
    /// The catalogue case applied to it.
    pub case: &'a FeatureCase,
}

impl<'a> AppliedCase<'a> {
    /// Pair `case` with the node it applies to.
    #[must_use]
    pub const fn new(kind: NodeKind, node: &'a str, case: &'a FeatureCase) -> Self {
        Self { kind, node, case }
    }
}

/// The loaded baseline of a base manifest, reused across assignments.
#[derive(Debug)]
pub struct Baseline {
    /// The lowered baseline graph.
    graph: BuildGraph,
    /// The baseline's node projection.
    projection: Projection,
}

impl Baseline {
    /// Load `base` and project it.
    ///
    /// # Errors
    ///
    /// Returns a [`ContagionError::Load`] when the base manifest does not load.
    pub fn load(base: &Base) -> Result<Self, ContagionError> {
        let graph = load(base.yaml, base.id)?;
        let projection = Projection::of(&graph);
        Ok(Self { graph, projection })
    }
}

/// The claim one annotation makes, and the outcome of checking it.
#[derive(Debug, PartialEq, Eq)]
pub enum ContagionError {
    /// The annotated manifest did not load; the case's own declaration is wrong.
    Load {
        /// The assignment being checked.
        node: String,
        /// The loader's message.
        message: String,
    },
    /// A node that was never opted in changed, which is contagion.
    NeighbourChanged {
        /// The opted-in node or assignment.
        annotated: String,
        /// The neighbour whose projection changed.
        neighbour: Utf8PathBuf,
    },
    /// A node that was opted in did not change, so the case proves nothing.
    WitnessUnchanged {
        /// The node the case annotated.
        node: String,
    },
    /// The generated Ninja text outside the opted-in nodes changed unexpectedly.
    TextChanged {
        /// The assignment being checked.
        annotated: String,
        /// The first line that differed.
        line: String,
    },
    /// A generated dyndep sidecar changed outside the declared state paths.
    SidecarChanged {
        /// The assignment being checked.
        annotated: String,
        /// The sidecar path that changed.
        path: String,
    },
    /// The set of nodes or the default targets changed globally.
    GlobalChanged {
        /// The assignment being checked.
        annotated: String,
        /// What changed.
        detail: String,
    },
}

impl std::fmt::Display for ContagionError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Load { node, message } => {
                write!(f, "annotating {node} should load, but: {message}")
            }
            Self::NeighbourChanged {
                annotated,
                neighbour,
            } => write!(
                f,
                "annotating {annotated} changed the neighbour {neighbour}, which was not opted in"
            ),
            Self::WitnessUnchanged { node } => write!(
                f,
                "annotating {node} changed nothing, so the case proves no locality"
            ),
            Self::TextChanged { annotated, line } => write!(
                f,
                "annotating {annotated} changed unexpected generated Ninja text: {line:?}"
            ),
            Self::SidecarChanged { annotated, path } => write!(
                f,
                "annotating {annotated} changed undeclared generated sidecar {path:?}"
            ),
            Self::GlobalChanged { annotated, detail } => {
                write!(f, "annotating {annotated} changed global state: {detail}")
            }
        }
    }
}

impl std::error::Error for ContagionError {}

/// Check the non-contagion property for one `(base, node, case)` case.
///
/// # Errors
///
/// Returns a [`ContagionError`] naming the node that broke the property, or the
/// loader message when the manifest did not load.
pub fn check(
    base: &Base,
    kind: NodeKind,
    node: &str,
    case: &FeatureCase,
) -> Result<(), ContagionError> {
    let baseline = Baseline::load(base)?;
    let assignment = [AppliedCase { kind, node, case }];
    check_assignment(base, &baseline, &assignment)
}

/// Check the non-contagion property for a whole assignment of opt-ins.
///
/// `assignment` may contain several nodes and several features per node, which
/// is what lets the enumeration and the property test share one oracle.
///
/// # Errors
///
/// Returns a [`ContagionError`] naming the node or generated line that broke
/// the property, or the loader message when the manifest did not load.
pub fn check_assignment(
    base: &Base,
    baseline: &Baseline,
    assignment: &[AppliedCase<'_>],
) -> Result<(), ContagionError> {
    let label = describe_assignment(assignment);
    let annotated_yaml = apply_assignment(base.yaml, assignment, &label)?;
    let annotated = load(&annotated_yaml, &label)?;

    let after = Projection::of(&annotated);
    check_global_shape(&label, &baseline.projection, &after)?;
    let annotated_nodes: BTreeSet<Utf8PathBuf> = assignment
        .iter()
        .map(|applied| Utf8PathBuf::from(applied.node))
        .collect();
    check_neighbours_for(&label, &annotated_nodes, &baseline.projection, &after)?;
    check_witnesses(assignment, &baseline.projection, &after)?;
    crate::ninja_text::check_text(&label, &baseline.graph, &annotated, assignment)
}

/// Apply every case in `assignment` to `yaml`, returning the new manifest text.
fn apply_assignment(
    yaml: &str,
    assignment: &[AppliedCase<'_>],
    label: &str,
) -> Result<String, ContagionError> {
    let mut annotated = yaml.to_owned();
    for applied in assignment {
        annotated = annotate(&annotated, applied.kind, applied.node, applied.case.opt_in).map_err(
            |error| ContagionError::Load {
                node: label.to_owned(),
                message: error.to_string(),
            },
        )?;
    }
    Ok(annotated)
}

/// Describe an assignment for error messages.
fn describe_assignment(assignment: &[AppliedCase<'_>]) -> String {
    if assignment.is_empty() {
        return "<empty assignment>".to_owned();
    }
    assignment
        .iter()
        .map(|applied| {
            let case_id = applied.case.case_id;
            let node = applied.node;
            format!("{case_id}@{node}")
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// Load a manifest string and lower it to a build graph.
fn load(yaml: &str, label: &str) -> Result<BuildGraph, ContagionError> {
    let fail = |message: String| ContagionError::Load {
        node: label.to_owned(),
        message,
    };
    let manifest = manifest::from_str(yaml).map_err(|error| fail(format!("{error:#}")))?;
    BuildGraph::from_manifest(&manifest).map_err(|error| fail(format!("{error:#}")))
}

/// Require the node set and default targets to be unchanged.
///
/// Exposed so a negative control can drive the global-shape guard with a graph
/// whose node set or default targets differ from the baseline.
///
/// # Errors
///
/// Returns [`ContagionError::GlobalChanged`] naming the scope that changed.
pub fn check_global_shape(
    label: &str,
    before: &Projection,
    after: &Projection,
) -> Result<(), ContagionError> {
    let before_nodes = before.node_paths();
    let after_nodes = after.node_paths();
    if before_nodes != after_nodes {
        return Err(ContagionError::GlobalChanged {
            annotated: label.to_owned(),
            detail: format!("node set changed from {before_nodes:?} to {after_nodes:?}"),
        });
    }
    if before.default_targets != after.default_targets {
        return Err(ContagionError::GlobalChanged {
            annotated: label.to_owned(),
            detail: format!(
                "default targets changed from {:?} to {:?}",
                before.default_targets, after.default_targets
            ),
        });
    }
    Ok(())
}

/// Require every node except the opted-in ones to be unchanged.
///
/// Exposed so a seeded fault can call it directly against a graph the fault
/// itself corrupted, which is what proves the comparator rejects contagion
/// rather than only accepting clean cases.
///
/// # Errors
///
/// Returns [`ContagionError::NeighbourChanged`] naming the first neighbour whose
/// projection differs.
pub fn check_neighbours(
    node: &str,
    annotated_node: &Utf8Path,
    before: &Projection,
    after: &Projection,
) -> Result<(), ContagionError> {
    let annotated = BTreeSet::from([annotated_node.to_path_buf()]);
    check_neighbours_for(node, &annotated, before, after)
}

/// Require every node outside `annotated_nodes` to be unchanged.
fn check_neighbours_for(
    label: &str,
    annotated_nodes: &BTreeSet<Utf8PathBuf>,
    before: &Projection,
    after: &Projection,
) -> Result<(), ContagionError> {
    for differing in before.differing_nodes(after) {
        if !annotated_nodes.contains(&differing) {
            return Err(ContagionError::NeighbourChanged {
                annotated: label.to_owned(),
                neighbour: differing,
            });
        }
    }
    Ok(())
}

/// Require every opted-in node to differ from the baseline.
fn check_witnesses(
    assignment: &[AppliedCase<'_>],
    before: &Projection,
    after: &Projection,
) -> Result<(), ContagionError> {
    for applied in assignment {
        let node = Utf8PathBuf::from(applied.node);
        check_witness(applied.node, &node, before, after)?;
    }
    Ok(())
}

/// Require the opted-in node to have changed.
///
/// Exposed so a test can show the witness branch rejects an annotation that
/// changed nothing.
///
/// # Errors
///
/// Returns [`ContagionError::WitnessUnchanged`] when the node's projection is the
/// same before and after.
pub fn check_witness(
    node: &str,
    annotated_node: &Utf8Path,
    before: &Projection,
    after: &Projection,
) -> Result<(), ContagionError> {
    if before.node(annotated_node) == after.node(annotated_node) {
        return Err(ContagionError::WitnessUnchanged {
            node: node.to_owned(),
        });
    }
    Ok(())
}
