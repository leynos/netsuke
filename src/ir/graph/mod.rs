//! Build graph data structures for the intermediate representation (IR).
//!
//! Defines the core IR types: [`BuildGraph`] (the complete static build
//! graph), [`BuildEdge`] (a single target with its `inputs`, `implicit_deps`,
//! and `order_only_deps`), and [`Action`] (a deduplicated build rule plus
//! recipe).  `implicit_deps` mirror Ninja's `|` syntax — they trigger
//! rebuilds but are not passed to `{{ ins }}`. Consumed by [`crate::ninja_gen`]
//! for Ninja file emission and by [`super::cycle`] for cycle detection.

#[cfg(not(kani))]
use crate::localization::{self, keys};
use camino::{Utf8Path, Utf8PathBuf};
use serde::Serialize;
#[cfg(not(kani))]
use std::collections::{HashMap, HashSet};

use crate::ast::Recipe;

#[cfg(kani)]
mod kani_map;

#[cfg(kani)]
pub use kani_map::{IrHashMap, IrVec};

/// Map used by the IR graph.
#[cfg(not(kani))]
pub type IrHashMap<K, V> = HashMap<K, V>;

/// Arena used to own canonical build edges.
#[cfg(kani)]
pub type EdgeArena<T> = IrVec<T>;

/// Arena used to own canonical build edges.
#[cfg(not(kani))]
pub type EdgeArena<T> = Vec<T>;

/// The complete, static build graph.
#[derive(Debug, Default, Clone)]
pub struct BuildGraph {
    /// All unique actions in the build keyed by their stable identifier.
    ///
    /// Manifest lowering keys each action by a lowercase SHA-256 hash. An
    /// executable action's key is also its Ninja rule name; a dependency-only
    /// action is omitted from the rule list, so its edges use the built-in
    /// `phony` rule instead. A programmatic caller must therefore supply a
    /// non-empty key using only ASCII letters, digits, `_`, `.` and `-`; the
    /// Ninja generator rejects any other key with
    /// [`NinjaGenError::InvalidActionId`](crate::ninja_gen::NinjaGenError::InvalidActionId)
    /// before writing output.
    pub actions: IrHashMap<String, Action>,
    /// Canonical build edges, each owned exactly once.
    edges: EdgeArena<BuildEdge>,
    /// Output aliases indexed to their canonical producing edge.
    targets: IrHashMap<Utf8PathBuf, EdgeId>,
    /// Targets built when no explicit target is requested.
    pub default_targets: Vec<Utf8PathBuf>,
}

/// Identifies one canonical [`BuildEdge`] in a [`BuildGraph`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct EdgeId(usize);

impl BuildGraph {
    /// Store `edge` once when every output alias is unique before mutation.
    ///
    /// # Errors
    ///
    /// Returns [`IrGenError::DuplicateOutput`] without changing the arena or
    /// output index when an explicit or implicit output collides with another
    /// alias on the edge or in this graph.
    #[cfg(not(kani))]
    pub fn insert_edge(&mut self, edge: BuildEdge) -> Result<EdgeId, IrGenError> {
        if let Some(output) = self.duplicate_output(&edge) {
            return Err(IrGenError::DuplicateOutput {
                message: localization::message(keys::IR_DUPLICATE_OUTPUTS)
                    .with_arg("outputs", output.as_str()),
                outputs: vec![output.as_str().to_owned()],
            });
        }
        Ok(self.insert_canonical_edge(edge))
    }

    /// Store `edge` once in Kani's bounded graph model.
    ///
    /// Skipped by `cargo-mutants`: this implementation exists only under
    /// `cfg(kani)`, so it is absent from the binaries the ordinary test lane
    /// runs and no mutation of it could ever fail a test there. Its
    /// `cfg(not(kani))` counterpart above stays selected. Proof-only behaviour
    /// is verified by the Kani lane, which judges it by proving harnesses
    /// rather than by running tests.
    #[cfg(kani)]
    #[mutants::skip]
    pub fn insert_edge(&mut self, edge: BuildEdge) -> EdgeId {
        self.insert_canonical_edge(edge)
    }

    /// Store one canonical edge and index its output aliases.
    fn insert_canonical_edge(&mut self, edge: BuildEdge) -> EdgeId {
        let edge_id = EdgeId(self.edges.len());
        self.edges.push(edge);
        self.index_output_aliases(edge_id);
        edge_id
    }

    /// Index every output alias owned by the canonical edge at `edge_id`.
    ///
    /// Explicit and implicit outputs are walked with two plain slice loops
    /// rather than a chained iterator; the chained form stalled CBMC in the
    /// `kani-ir` cycle harnesses, where two loops verify in seconds.
    fn index_output_aliases(&mut self, edge_id: EdgeId) {
        if let Some(stored_edge) = self.edges.get(edge_id.0) {
            for output in &stored_edge.explicit_outputs {
                Self::index_output(&mut self.targets, output, edge_id);
            }
            for output in &stored_edge.implicit_outputs {
                Self::index_output(&mut self.targets, output, edge_id);
            }
        }
    }

    /// Index one output alias under `edge_id` in the graph's output index.
    ///
    /// The bounded path keys compare one byte at a time, so under Kani an
    /// alias longer than one byte would enter the index yet never match a
    /// lookup. Reject it there rather than let a harness silently prove
    /// nothing; production lookups are unbounded and need no such guard.
    fn index_output(
        targets: &mut IrHashMap<Utf8PathBuf, EdgeId>,
        output: &Utf8PathBuf,
        edge_id: EdgeId,
    ) {
        #[cfg(kani)]
        assert!(
            output.as_str().len() == 1,
            "Kani path keys are one-byte identifiers",
        );
        targets.insert(output.clone(), edge_id);
    }

    /// Return the number of canonical build edges in the arena.
    #[must_use]
    pub const fn edge_count(&self) -> usize {
        self.edges.len()
    }

    /// Return the number of output aliases in the index.
    #[must_use]
    pub fn output_count(&self) -> usize {
        self.targets.len()
    }

    /// Return the bounded output index for Kani lowering harnesses.
    ///
    /// Skipped by `cargo-mutants` for the same reason as
    /// [`Self::insert_edge`]: this accessor is compiled only under `cfg(kani)`,
    /// so the ordinary test lane never links it and cannot observe a mutation.
    #[cfg(kani)]
    #[mutants::skip]
    pub(super) fn output_index(&self) -> &IrHashMap<Utf8PathBuf, EdgeId> {
        &self.targets
    }

    /// Return the canonical edge identity for `output`, when indexed.
    #[must_use]
    pub fn edge_id_for_output(&self, output: &Utf8Path) -> Option<EdgeId> {
        self.stored_output(output).map(|(_, edge_id)| edge_id)
    }

    /// Probe the output index for `output`'s stored alias and edge identity.
    ///
    /// Kani's bounded map matches one-byte path keys through
    /// `get_key_value_path`; production uses the hash map's own probe.
    fn stored_output(&self, output: &Utf8Path) -> Option<(&Utf8PathBuf, EdgeId)> {
        #[cfg(not(kani))]
        {
            self.targets
                .get_key_value(output)
                .map(|(stored_output, edge_id)| (stored_output, *edge_id))
        }
        #[cfg(kani)]
        {
            self.targets
                .get_key_value_path(output)
                .map(|(stored_output, edge_id)| (stored_output, *edge_id))
        }
    }

    /// Replace the edge for `output` while preserving its output aliases.
    ///
    /// Returns `false` when `output` is absent, the arena is inconsistent, or
    /// `replacement` would change either explicit or implicit output aliases.
    pub fn replace_edge_for_output(&mut self, output: &Utf8Path, replacement: BuildEdge) -> bool {
        let Some(edge_id) = self.edge_id_for_output(output) else {
            return false;
        };
        let Some(existing) = self.edges.get_mut(edge_id.0) else {
            return false;
        };
        if existing.explicit_outputs != replacement.explicit_outputs
            || existing.implicit_outputs != replacement.implicit_outputs
        {
            return false;
        }
        *existing = replacement;
        true
    }

    /// Resolve `output` to its canonical stored key and producing edge.
    #[must_use]
    pub fn target_for_output(&self, output: &Utf8Path) -> Option<(&Utf8Path, &BuildEdge)> {
        self.edge_entry_for_output(output)
            .map(|(stored_output, _, edge)| (stored_output, edge))
    }

    /// Resolve `output` to its stored alias, canonical identity, and edge.
    ///
    /// Cycle analysis keys traversal by edge identity but reports the alias
    /// that entered the edge, so it needs both from one index probe.
    #[must_use]
    pub(super) fn edge_entry_for_output(
        &self,
        output: &Utf8Path,
    ) -> Option<(&Utf8Path, EdgeId, &BuildEdge)> {
        let (stored_output, edge_id) = self.stored_output(output)?;
        self.edges
            .get(edge_id.0)
            .map(|edge| (stored_output.as_path(), edge_id, edge))
    }

    /// Iterate the graph's canonical build edges in arena insertion order.
    pub fn edges(&self) -> impl Iterator<Item = &BuildEdge> {
        self.edges.iter()
    }

    /// Iterate every explicit or implicit output alias in the output index.
    pub fn output_paths(&self) -> impl Iterator<Item = &Utf8PathBuf> {
        self.targets.keys()
    }

    /// Return the first output alias that would duplicate an alias in `edge`.
    ///
    /// A hash set keeps the scan linear in the edge's own output count; a
    /// vector would make a single wide edge quadratic.
    #[cfg(not(kani))]
    fn duplicate_output<'edge>(&self, edge: &'edge BuildEdge) -> Option<&'edge Utf8PathBuf> {
        let mut seen: HashSet<&Utf8PathBuf> = HashSet::new();
        edge.explicit_outputs
            .iter()
            .chain(&edge.implicit_outputs)
            .find(|&output| self.targets.contains_key(output) || !seen.insert(output))
    }
}

/// Dependency scheduling policy carried by the domain build graph.
///
/// This IR type deliberately has no serialization responsibility. Manifest
/// spelling and Serde behaviour belong to [`crate::ast::DependencyOrder`] and
/// are converted explicitly while lowering the manifest into the graph.
///
/// ```compile_fail
/// use netsuke::ir::DependencyOrder;
///
/// // Serialize the manifest AST policy, not its lowered domain counterpart.
/// serde_json::to_string(&DependencyOrder::Parallel)?;
/// # Ok::<(), serde_json::Error>(())
/// ```
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum DependencyOrder {
    /// Dependencies may run in any order allowed by the build scheduler.
    #[default]
    Parallel,
    /// Dependencies run in declaration order, one after another.
    Serial,
}

/// A reusable command analogous to a Ninja rule.

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Action {
    /// Recipe invoked by Ninja when this action is referenced.
    pub recipe: Recipe,
    #[serde(skip_serializing_if = "Option::is_none")]
    /// Optional human-readable description used by Ninja's `description` flag.
    pub description: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    /// Optional depfile path provided to Ninja's `depfile` attribute.
    pub depfile: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    /// Optional dependency format (`deps`) such as `gcc`.
    pub deps_format: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    /// Optional Ninja pool to throttle concurrent execution.
    pub pool: Option<String>,
    /// Flag mirroring Ninja's `restat` behaviour for timestamp stability.
    pub restat: bool,
    /// Whether this action's recipe names its edge's hidden executable output.
    ///
    /// An executable `phony` edge runs its recipe against a hidden output
    /// beneath `.netsuke/phony`, and the declared names become a native Ninja
    /// `phony` alias. Ninja compares every output fact about that edge —
    /// including a Makefile-style depfile's primary target — against the hidden
    /// path, which no recipe can spell: `{{ outs }}` is lowered from the
    /// declared names, and a recipe dollar stays a literal shell dollar.
    ///
    /// An action that sets this flag receives the hidden path in the reserved
    /// [`HIDDEN_OUTPUT_VARIABLE`] environment variable instead. Only a
    /// programmatic caller can set it, because the manifest loader always uses
    /// the default. An eligible edge overrides its rule's command to export the
    /// variable, so the recipe reads it as an ordinary shell variable.
    ///
    /// A graph that attaches an opted-in action to an edge without a hidden
    /// output is refused before any Ninja text is written.
    #[serde(default, skip_serializing_if = "is_false")]
    pub names_hidden_output: bool,
}

/// Return whether a flag still holds its default, so Serde can omit it.
///
/// Omitting the default keeps every action digest and every generated file
/// byte-identical for callers that do not opt in.
#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "Serde skip_serializing_if predicates receive a borrowed field"
)]
const fn is_false(value: &bool) -> bool {
    !*value
}

/// Reserved environment variable carrying an executable `phony` hidden output.
///
/// The generator assigns this variable in a prelude prepended to the recipe of
/// an edge whose action sets [`Action::names_hidden_output`], and exports it
/// before the recipe runs. POSIX and Bash recipes read `"$NETSUKE_PHONY_OUT"`;
/// PowerShell recipes read `$env:NETSUKE_PHONY_OUT`. The variable is reserved
/// for this purpose, so a recipe must not expect an inherited value of its own
/// to survive.
///
/// # Examples
///
/// ```
/// use netsuke::ir::HIDDEN_OUTPUT_VARIABLE;
///
/// assert_eq!(HIDDEN_OUTPUT_VARIABLE, "NETSUKE_PHONY_OUT");
/// ```
pub const HIDDEN_OUTPUT_VARIABLE: &str = "NETSUKE_PHONY_OUT";

/// Desired visibility for output produced by one build edge.
///
/// Backends translate this domain request into their own scheduling and
/// forwarding mechanisms. `Immediate` asks that output become visible as the
/// action produces it; `Buffered` keeps the backend's normal behaviour.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum EdgeOutputVisibility {
    /// Use the backend's normal output buffering behaviour.
    #[default]
    Buffered,
    /// Make output visible while the action is still running.
    Immediate,
}

/// A single build statement connecting inputs to outputs.
#[derive(Debug, Clone, PartialEq)]
pub struct BuildEdge {
    /// Identifier of the [`Action`] used for this edge.
    ///
    /// This value becomes a Ninja rule reference for an executable action. A
    /// dependency-only action emits no rule, so its edge selects the built-in
    /// `phony` rule instead. The identifier must be non-empty and match
    /// Ninja's `[a-zA-Z0-9_.-]+` rule-name grammar; the generator rejects any
    /// other identifier with
    /// [`NinjaGenError::InvalidActionId`](crate::ninja_gen::NinjaGenError::InvalidActionId)
    /// before writing output.
    pub action_id: String,
    /// Raw first declared output name for an inline recipe's progress label.
    ///
    /// This edge-local provenance keeps deduplicated actions independent of
    /// target names and discovery descriptions.
    pub progress_label: Option<String>,
    /// Explicit inputs that trigger a rebuild when changed.
    pub inputs: Vec<Utf8PathBuf>,
    /// Implicit dependencies that trigger a rebuild without entering recipes.
    pub implicit_deps: Vec<Utf8PathBuf>,
    /// Ordering policy applied to `implicit_deps` when they come from a
    /// manifest `deps` list. Parallel is the default; serial dependencies are
    /// lowered into staged Ninja dyndep gates by the generator.
    pub dependency_order: DependencyOrder,
    /// Outputs explicitly generated by the command.
    pub explicit_outputs: Vec<Utf8PathBuf>,
    /// Outputs implicitly generated by the command (Ninja `|`).
    pub implicit_outputs: Vec<Utf8PathBuf>,
    /// Order-only dependencies that do not trigger rebuilds (Ninja `||`).
    pub order_only_deps: Vec<Utf8PathBuf>,
    /// Output does not correspond to a real file.
    pub phony: bool,
    /// Run the command on every invocation regardless of timestamps.
    pub always: bool,
    /// Output visibility requested for this edge.
    ///
    /// Keeping the request on the edge lets targets share one action while
    /// selecting different output behaviour.
    pub output_visibility: EdgeOutputVisibility,
}

mod error;

#[cfg(test)]
mod property_tests;

pub use error::IrGenError;
