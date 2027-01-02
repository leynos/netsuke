//! Enumerate assignments of at most one applicable opt-in per node.
//!
//! The deterministic half of the non-contagion property visits every assignment
//! over two bases. This module owns the pair filtering and recursive walk so the
//! test crate root stays small and the same applicability rule feeds both the
//! enumeration and the property strategy.
//!
//! Scope and reuse policy: local to the non-contagion test crate. It calls the
//! catalogue and annotator; it never decides whether an assignment is valid.

use crate::annotate::{self, NodeKind};
use crate::bases::Base;
use crate::catalogue::{self, FeatureCase};
use crate::comparator::{AppliedCase, Baseline, check_assignment};
use anyhow::Result;

/// A property-test pair: a node and one catalogue case that applies to it.
#[derive(Debug, Clone)]
pub struct Pair {
    /// The kind of node the opt-in applies to.
    pub kind: NodeKind,
    /// The node's name.
    pub node: &'static str,
    /// The catalogue case that applies to the node.
    pub case: &'static FeatureCase,
}

/// Return every `(node, case)` pair of `base` whose case applies to the node.
///
/// # Errors
///
/// Returns an error when a base manifest cannot be parsed or lacks a node.
pub fn pairs_for(base: &Base) -> Result<Vec<Pair>> {
    let mut pairs = Vec::new();
    for (kind, node) in base.nodes() {
        for case in catalogue::cases_for(kind) {
            if annotate::applies_to(base.yaml, kind, node, case.opt_in)? {
                pairs.push(Pair { kind, node, case });
            }
        }
    }
    Ok(pairs)
}

/// Enumerate every assignment from `options`, checking each through the oracle.
///
/// The walker owns the current assignment and the count so the recursive step
/// takes only the remaining nodes and their choices.
pub struct Enumerator<'a> {
    /// The base manifest being annotated.
    base: &'a Base,
    /// The loaded baseline projection and graph.
    baseline: &'a Baseline,
    /// The assignment built on the current recursion branch.
    current: Vec<AppliedCase<'static>>,
    /// How many complete assignments have been checked.
    checked: usize,
}

impl<'a> Enumerator<'a> {
    /// Create an enumerator for `base` against `baseline`.
    #[must_use]
    pub const fn new(base: &'a Base, baseline: &'a Baseline) -> Self {
        Self {
            base,
            baseline,
            current: Vec::new(),
            checked: 0,
        }
    }

    /// Enumerate every assignment and return how many were checked.
    ///
    /// # Errors
    ///
    /// Returns an error when an assignment breaks the non-contagion property, or
    /// when an inline annotation cannot be applied.
    pub fn run(
        mut self,
        nodes: &[(NodeKind, &'static str)],
        options: &[Vec<Option<&'static FeatureCase>>],
    ) -> Result<usize> {
        self.walk(nodes, options)?;
        Ok(self.checked)
    }

    /// Visit one node and recurse through every applicable choice.
    ///
    /// # Errors
    ///
    /// Propagates a failure from any complete assignment reached below this
    /// level.
    fn walk(
        &mut self,
        nodes: &[(NodeKind, &'static str)],
        options: &[Vec<Option<&'static FeatureCase>>],
    ) -> Result<()> {
        let (Some((&(kind, node), rest_nodes)), Some((choices, rest_options))) =
            (nodes.split_first(), options.split_first())
        else {
            return self.check_leaf();
        };
        for option in choices {
            let previous = self.current.len();
            if let Some(case) = option {
                self.current.push(AppliedCase::new(kind, node, case));
            }
            self.walk(rest_nodes, rest_options)?;
            self.current.truncate(previous);
        }
        Ok(())
    }

    /// Check the complete assignment built on this recursion branch.
    ///
    /// # Errors
    ///
    /// Returns an error when the assignment breaks the non-contagion property,
    /// naming every applied case.
    fn check_leaf(&mut self) -> Result<()> {
        check_assignment(self.base, self.baseline, &self.current).map_err(|error| {
            let described = self
                .current
                .iter()
                .map(|applied| {
                    let case_id = applied.case.case_id;
                    let node = applied.node;
                    format!("{case_id}@{node}")
                })
                .collect::<Vec<_>>()
                .join(", ");
            anyhow::anyhow!("assignment [{described}] should stay local: {error}")
        })?;
        self.checked += 1;
        Ok(())
    }
}
