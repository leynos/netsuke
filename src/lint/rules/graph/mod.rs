//! Rules about the lowered build graph.
//!
//! These bind to the graph stage because they need the resolved edge set: the
//! recipe text after interpolation, the outputs every edge claims, and
//! reachability from the manifest's defaults. None of that exists before
//! lowering.

use std::collections::BTreeSet;

use camino::{Utf8Path, Utf8PathBuf};

use crate::ir::{BuildEdge, BuildGraph};
use crate::lint::document::Span;
use crate::lint::registry::Registered;
use crate::lint::resolve::{self, Provenance};
use crate::lint::rule::{
    Category, FindingSink, GraphContext, GraphRule, RuleMeta, RuleReport, ScanOutcome, Stage,
};
use crate::lint::severity::{DefaultSeverity, Severity};

mod recipes;

use recipes::{RecipeScans, SCAN_WORK_LIMIT};

#[cfg(test)]
std::thread_local! {
    /// Test-only scan-budget override, set by [`with_scan_limit`].
    static SCAN_LIMIT_OVERRIDE: std::cell::Cell<Option<usize>> =
        const { std::cell::Cell::new(None) };
}

/// Register this module's rules.
#[must_use]
pub fn rules() -> Vec<Registered> {
    vec![
        Registered::Graph(&UndeclaredTargetInput),
        Registered::Graph(&UnreachableTarget),
    ]
}

/// Detects a recipe consuming an output it has not declared a dependency on.
pub struct UndeclaredTargetInput;

/// Metadata for [`UndeclaredTargetInput`].
static UNDECLARED_TARGET_INPUT: RuleMeta = RuleMeta {
    name: "undeclared-target-input",
    category: Category::Correctness,
    stage: Stage::Graph,
    default_severity: DefaultSeverity::On(Severity::Warning),
    summary: "recipe names another target's output without depending on it",
    rationale: concat!(
        "Ninja schedules edges concurrently unless a dependency orders them. A ",
        "recipe that reads a path another target produces, without declaring ",
        "that path as a dependency, races: it succeeds whenever the producer ",
        "happened to run first, and fails or reads stale content when it did ",
        "not. Serial local builds hide this; a parallel or clean build does not."
    ),
    remediation: "Declare the path under `sources` if the recipe reads it, or under `deps` if it only needs it to exist.",
};

impl GraphRule for UndeclaredTargetInput {
    fn meta(&self) -> &'static RuleMeta {
        &UNDECLARED_TARGET_INPUT
    }

    /// Only paths the graph itself declares as outputs are searched for, and
    /// only on word boundaries, so ordinary command text cannot match.
    fn check(&self, ctx: &GraphContext<'_>, sink: &mut FindingSink<'_>) {
        // A direct call reports findings only. The engine drives the rule
        // through `check_reporting`, which also hands the outcome to the
        // telemetry adapter.
        check_with_limit(scan_limit(), ctx, sink);
    }

    /// Run the scan and report an incomplete analysis to the adapter.
    ///
    /// The rule never emits tracing or metrics itself; the engine passes the
    /// report to `crate::lint::telemetry`, which owns that vocabulary.
    fn check_reporting(
        &self,
        ctx: &GraphContext<'_>,
        sink: &mut FindingSink<'_>,
    ) -> Option<RuleReport> {
        let outcome = check_with_limit(scan_limit(), ctx, sink);
        outcome
            .incomplete
            .then_some(RuleReport::ScanIncomplete(outcome))
    }
}

/// The scan budget for this invocation.
///
/// Production code passes [`SCAN_WORK_LIMIT`].
#[cfg(not(test))]
const fn scan_limit() -> usize {
    SCAN_WORK_LIMIT
}

/// The scan budget for this invocation, honouring the test override.
///
/// Tests may override the budget through [`with_scan_limit`].
#[cfg(test)]
fn scan_limit() -> usize {
    SCAN_LIMIT_OVERRIDE
        .with(std::cell::Cell::get)
        .unwrap_or(SCAN_WORK_LIMIT)
}

/// Run `action` with `limit` as the rule's scan budget.
///
/// The previous override is restored when `action` returns and also when it
/// panics, so a failing test cannot leak the override into a later one.
#[cfg(test)]
pub(crate) fn with_scan_limit<T>(limit: usize, action: impl FnOnce() -> T) -> T {
    /// Restore the previous override when the guarded call ends.
    struct Restore {
        /// The override in force before the guarded call.
        previous: Option<usize>,
    }

    impl Drop for Restore {
        fn drop(&mut self) {
            SCAN_LIMIT_OVERRIDE.with(|cell| cell.set(self.previous));
        }
    }

    let previous = SCAN_LIMIT_OVERRIDE.with(|cell| cell.replace(Some(limit)));
    let _restore = Restore { previous };
    action()
}

/// Run the rule's analysis under a cumulative scanning budget.
///
/// Production code passes [`SCAN_WORK_LIMIT`]; the parameter exists so tests
/// can drive an exhausted budget without building a pathological manifest.
/// Once the budget refuses work, later targets are not visited; findings from
/// the targets already analysed are kept. The returned outcome is the only
/// signalling channel: the rule neither logs nor records metrics itself.
fn check_with_limit(
    limit: usize,
    ctx: &GraphContext<'_>,
    sink: &mut FindingSink<'_>,
) -> ScanOutcome {
    let outputs = file_outputs(ctx.graph);
    let mut scans = RecipeScans::new(ctx.graph, ctx.manifest, &outputs, limit);
    check_targets(&mut scans, ctx, sink)
}

/// Visit targets until the scanning budget refuses further work.
fn check_targets<'graph>(
    scans: &mut RecipeScans<'graph>,
    ctx: &GraphContext<'graph>,
    sink: &mut FindingSink<'_>,
) -> ScanOutcome {
    let provenance = Provenance::new(ctx.document, ctx.manifest);
    let mut visited = 0usize;
    for (index, target) in ctx.manifest.targets.iter().enumerate() {
        if scans.is_incomplete() {
            break;
        }
        visited = visited.saturating_add(1);
        let Some(edge) = primary_edge(ctx.graph, target.name.to_string_vec().first()) else {
            continue;
        };
        let Some(analysis) = scans.scan_action(edge.action_id.as_str()) else {
            continue;
        };
        if !scans.replay(analysis) {
            continue;
        }
        let Some(referenced) = scans.referenced(analysis) else {
            continue;
        };
        let declared = dependency_closure(ctx.graph, edge);
        let paths: Vec<&str> = referenced
            .iter()
            .filter(|path| !declared.contains(*path))
            .copied()
            .collect();
        TargetReport {
            scans: &mut *scans,
            sink: &mut *sink,
            span: resolve::node_span(provenance.target(index)),
            label: format!("target `{}`", target.name.to_string_vec().join(", ")),
            paths,
        }
        .report();
    }
    let outcome = ScanOutcome {
        limit: scans.limit(),
        charged_bytes: scans.spent(),
        targets_visited: visited,
        incomplete: scans.is_incomplete(),
    };
    if outcome.incomplete {
        // Anchor at the document start so the report limit cannot drop the
        // notice behind later findings; a detached finding would sort last.
        // As a global finding it is also exempt from node-scoped suppression.
        sink.at_global(
            Span::new(0, 0),
            concat!(
                "recipe analysis stopped at the lint scan budget; targets not ",
                "yet analysed may hide undeclared inputs"
            ),
        );
    }
    outcome
}

/// One target's undeclared paths, ready to report.
struct TargetReport<'scan, 'graph, 'sink> {
    /// The scan cache and budget.
    scans: &'scan mut RecipeScans<'graph>,
    /// Where findings accumulate.
    sink: &'scan mut FindingSink<'sink>,
    /// The target's source span, when one resolves.
    span: Option<Span>,
    /// The finding label naming the target.
    label: String,
    /// The paths the target names but does not declare.
    paths: Vec<&'graph str>,
}

impl TargetReport<'_, '_, '_> {
    /// Emit findings until the budget refuses a diagnostic.
    fn report(self) {
        for path in self.paths {
            let message = format!(
                "recipe names `{path}`, which is built by another target, \
                 without declaring it as a dependency"
            );
            let cost = self.label.len().saturating_add(message.len());
            if !self.scans.charge_output(cost) {
                break;
            }
            self.sink
                .at_or_detached(self.span, self.label.clone(), message);
        }
    }
}

/// Collect the graph outputs a recipe could plausibly read.
///
/// Phony outputs are excluded because they name no file: an action called
/// `test` or `install` would otherwise make every recipe that runs `test -f`
/// or `install -m` look like it consumed one. Very short names are excluded
/// for the same reason, since they match too much ordinary command text.
fn file_outputs(graph: &BuildGraph) -> Vec<&str> {
    graph
        .output_paths()
        .filter(|path| {
            graph
                .target_for_output(path)
                .is_some_and(|(_, edge)| !edge.phony)
        })
        .map(path_str)
        .filter(|path| path.len() >= 3)
        .collect()
}

/// Borrow the edge that produces a target's first output.
fn primary_edge<'a>(graph: &'a BuildGraph, name: Option<&String>) -> Option<&'a BuildEdge> {
    producing_edge(graph, name?)
}

/// Borrow the edge that produces `output`, when the graph declares it.
///
/// A multi-output edge is stored once, so every one of its outputs resolves to
/// the same edge.
fn producing_edge<'a>(graph: &'a BuildGraph, output: &str) -> Option<&'a BuildEdge> {
    graph
        .target_for_output(Utf8Path::new(output))
        .map(|(_, producer)| producer)
}

/// Collect every path an edge is ordered after, transitively.
///
/// Transitivity matters: a recipe that names a path produced two edges away is
/// already ordered after it, so reporting it would be a false positive. The
/// edge's own outputs are included because naming them is what `{{ outs }}`
/// lowers to.
fn dependency_closure<'graph>(
    graph: &'graph BuildGraph,
    edge: &'graph BuildEdge,
) -> BTreeSet<&'graph str> {
    let mut reached: BTreeSet<&str> = edge
        .explicit_outputs
        .iter()
        .chain(&edge.implicit_outputs)
        .map(path_str)
        .collect();
    let mut queue: Vec<&str> = direct_dependencies(edge).collect();
    while let Some(path) = queue.pop() {
        if !reached.insert(path) {
            continue;
        }
        let Some(next) = producing_edge(graph, path) else {
            continue;
        };
        queue.extend(direct_dependencies(next));
    }
    reached
}

/// Iterate the paths an edge depends on directly, under any dependency key.
fn direct_dependencies(edge: &BuildEdge) -> impl Iterator<Item = &str> {
    edge.inputs
        .iter()
        .chain(&edge.implicit_deps)
        .chain(&edge.order_only_deps)
        .map(path_str)
}

/// Detects targets nothing reaches.
pub struct UnreachableTarget;

/// Metadata for [`UnreachableTarget`].
static UNREACHABLE_TARGET: RuleMeta = RuleMeta {
    name: "unreachable-target",
    category: Category::Clarity,
    stage: Stage::Graph,
    default_severity: DefaultSeverity::Off,
    summary: "target reachable from no default and no other target",
    rationale: concat!(
        "A target that no default lists and nothing depends on is only built ",
        "when someone names it on the command line. That is a legitimate ",
        "workflow, so this rule is off by default; a project that expects every ",
        "target to be reachable can enable it to catch the ones left behind by ",
        "a removed dependency."
    ),
    remediation: "Add the target to `defaults`, depend on it from a target that is reachable, or delete it.",
};

impl GraphRule for UnreachableTarget {
    /// This rule is off by default: building a target by name without
    /// declaring it a default is a supported workflow, so reachability is a
    /// project convention rather than a defect.
    fn meta(&self) -> &'static RuleMeta {
        &UNREACHABLE_TARGET
    }

    fn check(&self, ctx: &GraphContext<'_>, sink: &mut FindingSink<'_>) {
        let reachable = reachable_outputs(ctx.graph);
        let provenance = Provenance::new(ctx.document, ctx.manifest);
        for (index, target) in ctx.manifest.targets.iter().enumerate() {
            let outputs = target.name.to_string_vec();
            if outputs.is_empty() || outputs.iter().any(|name| reachable.contains(name.as_str())) {
                continue;
            }
            sink.at_or_detached(
                resolve::field_span(provenance.target(index), "name"),
                format!("target `{}`", outputs.join(", ")),
                "target is reachable from nothing".to_owned(),
            );
        }
    }
}

/// Collect every output reachable from the graph's defaults.
///
/// A graph with no defaults treats every output as reachable, because
/// `netsuke build` then requires an explicit target and every target is an
/// entry point.
fn reachable_outputs(graph: &BuildGraph) -> BTreeSet<&str> {
    let mut reachable: BTreeSet<&str> = BTreeSet::new();
    if graph.default_targets.is_empty() {
        return graph.output_paths().map(path_str).collect();
    }
    let mut queue: Vec<&str> = graph.default_targets.iter().map(path_str).collect();
    while let Some(path) = queue.pop() {
        if !reachable.insert(path) {
            continue;
        }
        let Some(edge) = producing_edge(graph, path) else {
            continue;
        };
        queue.extend(
            edge.inputs
                .iter()
                .chain(&edge.implicit_deps)
                .chain(&edge.order_only_deps)
                .map(path_str),
        );
    }
    reachable
}

/// Borrow a graph path as a string slice.
fn path_str(path: &Utf8PathBuf) -> &str {
    path.as_str()
}

#[cfg(test)]
mod tests;
