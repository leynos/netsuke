//! Compare generated Ninja text outside the opted-in nodes and rules.
//!
//! The projection comparison proves per-node edges are local; this comparison
//! proves the *generated text* is local too, catching a change that reorders,
//! renames or adds global text without touching another node's projection.
//! Lines belonging to an opted-in node are removed with their indented bindings,
//! and a rule is removed only when no unannotated build statement references it.
//! Declared global effects — header lines and generated-runtime-state paths —
//! are the only global differences permitted.
//!
//! Scope and reuse policy: local to the non-contagion test crate. It compares
//! text the caller generated; it never decides which cases are valid.

use crate::annotate::OptIn;
use crate::comparator::{AppliedCase, ContagionError};
use camino::Utf8PathBuf;
use netsuke::ir::BuildGraph;
use netsuke::ninja_gen;
use std::collections::BTreeSet;

/// Require the generated Ninja text to be equal outside the opted-in nodes.
pub(crate) fn check_text(
    label: &str,
    baseline: &BuildGraph,
    annotated: &BuildGraph,
    assignment: &[AppliedCase<'_>],
) -> Result<(), ContagionError> {
    let annotated_nodes: BTreeSet<Utf8PathBuf> = assignment
        .iter()
        .map(|applied| Utf8PathBuf::from(applied.node))
        .collect();
    let baseline_text = generate_text(baseline, assignment, label)?;
    let annotated_text = generate_text(annotated, assignment, label)?;
    let baseline_lines = significant_lines(&baseline_text, &annotated_nodes, assignment);
    let annotated_lines = significant_lines(&annotated_text, &annotated_nodes, assignment);
    if baseline_lines == annotated_lines {
        return Ok(());
    }
    let differing = first_difference(&baseline_lines, &annotated_lines);
    Err(ContagionError::TextChanged {
        annotated: label.to_owned(),
        line: differing,
    })
}

/// Generate the build text, using the bundle generator when the case needs it.
///
/// A `dependency_order: serial` assignment is compared through the bundle
/// generator for *both* the baseline and the annotated graph, even when the
/// baseline has no dyndep work: the comparison must be apples-to-apples, and
/// generating the pair through one path is what makes a genuine byte difference
/// show.
fn generate_text(
    graph: &BuildGraph,
    assignment: &[AppliedCase<'_>],
    label: &str,
) -> Result<String, ContagionError> {
    let fail = |message: String| ContagionError::Load {
        node: label.to_owned(),
        message,
    };
    let uses_serial = assignment
        .iter()
        .any(|applied| applied.case.opt_in == OptIn::DependencyOrderSerial);
    if uses_serial {
        ninja_gen::generate_bundle(graph)
            .map(|bundle| bundle.build_file().to_owned())
            .map_err(|error| fail(format!("{error}")))
    } else {
        ninja_gen::generate(graph).map_err(|error| fail(format!("{error}")))
    }
}

/// Return the lines of `text` outside the opted-in nodes and declared effects.
///
/// A build statement for an opted-in node is removed with its indented
/// bindings, and a rule is removed only when no build statement for an
/// unannotated node references it. Declared header lines and build statements
/// whose outputs lie under a declared generated-runtime-state path are removed
/// too, because the case declares them as its legitimate global effects.
fn significant_lines(
    text: &str,
    annotated_nodes: &BTreeSet<Utf8PathBuf>,
    assignment: &[AppliedCase<'_>],
) -> Vec<String> {
    let lines: Vec<Line<'_>> = text.lines().map(|line| Line { text: line }).collect();
    let excluded_nodes = expanded_annotated_nodes(&lines, annotated_nodes);
    let excluded = NodeFilter::from_assignment(&excluded_nodes, assignment);
    let kept_rules = kept_rule_names(&lines, &excluded);
    let mut filter = TextFilter::from_assignment(assignment);
    lines
        .iter()
        .copied()
        .filter(|line| filter.keeps(*line, &excluded, &kept_rules))
        .map(|line| line.text.to_owned())
        .collect()
}

/// One generated Ninja text line, viewed through parsing helpers.
#[derive(Debug, Clone, Copy)]
struct Line<'a> {
    /// The raw line text without its line terminator.
    text: &'a str,
}

impl<'a> Line<'a> {
    /// Report whether the line is empty or whitespace only.
    fn is_blank(self) -> bool {
        self.text.trim().is_empty()
    }

    /// Report whether the line is indented as a binding.
    fn is_indented(self) -> bool {
        self.text.starts_with("  ")
    }

    /// Split a `build` statement into its output text and rule name.
    fn build_statement(self) -> Option<BuildStatement<'a>> {
        let rest = self.text.trim_start().strip_prefix("build ")?;
        let (outputs, tail) = rest.split_once(':')?;
        let mut tokens = tail.split_whitespace();
        let rule = tokens.next()?;
        Some(BuildStatement {
            outputs,
            rule,
            first_dependency: tokens.next(),
        })
    }

    /// Return the rule name of a `rule <name>` line.
    fn rule_name(self) -> Option<&'a str> {
        self.text.trim_start().strip_prefix("rule ")
    }
}

/// The outputs and rule name parsed from a `build` statement line.
struct BuildStatement<'a> {
    /// The output text before the colon.
    outputs: &'a str,
    /// The rule name immediately after the colon.
    rule: &'a str,
    /// The first dependency token after the rule, when present.
    first_dependency: Option<&'a str>,
}

impl<'a> BuildStatement<'a> {
    /// Return the hidden output of an ADR-0084 `phony` alias statement.
    fn phony_alias_hidden_output(&self) -> Option<&'a str> {
        if self.rule != "phony" {
            return None;
        }
        self.first_dependency
            .filter(|dependency| dependency.starts_with(".netsuke/phony/"))
    }

    /// Report whether the statement belongs to an opted-in node or declared
    /// generated-runtime-state path.
    fn is_excluded(&self, excluded: &NodeFilter<'_>) -> bool {
        let first_is_annotated = self
            .outputs
            .split_whitespace()
            .next()
            .is_some_and(|first| excluded.annotated_nodes.contains(&Utf8PathBuf::from(first)));
        if first_is_annotated {
            return true;
        }
        self.outputs.split_whitespace().any(|output| {
            excluded
                .state_paths
                .iter()
                .any(|prefix| output.starts_with(prefix))
        })
    }
}

/// The opted-in nodes and declared runtime-state paths removed from text.
struct NodeFilter<'a> {
    /// The output paths belonging to opted-in nodes.
    annotated_nodes: &'a BTreeSet<Utf8PathBuf>,
    /// The declared prefixes for generated runtime state.
    state_paths: Vec<&'static str>,
}

impl<'a> NodeFilter<'a> {
    /// Collect the node filter for `assignment`.
    fn from_assignment(
        annotated_nodes: &'a BTreeSet<Utf8PathBuf>,
        assignment: &[AppliedCase<'_>],
    ) -> Self {
        let state_paths = assignment
            .iter()
            .flat_map(|applied| applied.case.declared_state_paths.iter().copied())
            .collect();
        Self {
            annotated_nodes,
            state_paths,
        }
    }
}

/// Stateful filter that removes opted-in nodes and declared global effects.
struct TextFilter {
    /// Header lines each case declares as permitted global effects.
    headers: BTreeSet<&'static str>,
    /// Whether the filter is skipping an excluded build statement.
    skip_build: bool,
    /// Whether the filter is skipping an unkept rule definition.
    skip_rule: bool,
    /// Whether the filter is dropping the blank line after a header.
    skip_header_blank: bool,
}

impl TextFilter {
    /// Build a filter for `assignment`'s declared header lines.
    fn from_assignment(assignment: &[AppliedCase<'_>]) -> Self {
        let headers = assignment
            .iter()
            .flat_map(|applied| applied.case.declared_header_lines.iter().copied())
            .collect();
        Self {
            headers,
            skip_build: false,
            skip_rule: false,
            skip_header_blank: false,
        }
    }

    /// Report whether the line survives the filter.
    fn keeps(
        &mut self,
        line: Line<'_>,
        excluded: &NodeFilter<'_>,
        kept_rules: &BTreeSet<String>,
    ) -> bool {
        if self.clear_finished_blocks(line) {
            return false;
        }
        if self.is_skipping_block() {
            return false;
        }
        if self.drop_header(line) {
            return false;
        }
        if self.drop_excluded_build(line, excluded) {
            return false;
        }
        if self.drop_unreferenced_rule(line, kept_rules) {
            return false;
        }
        true
    }

    /// Clear one-shot skip states when the line ends their skipped constructs.
    fn clear_finished_blocks(&mut self, line: Line<'_>) -> bool {
        let indented = line.is_indented();
        let header = clear_skip(&mut self.skip_header_blank, true, line);
        if header {
            return true;
        }
        let build = clear_skip(&mut self.skip_build, !indented, line);
        if build {
            return true;
        }
        clear_skip(&mut self.skip_rule, !indented, line)
    }

    /// Report whether a block skip remains active for the current line.
    fn is_skipping_block(&self) -> bool {
        if self.skip_build {
            return true;
        }
        self.skip_rule
    }

    /// Drop a declared header line and remember to skip a following blank line.
    fn drop_header(&mut self, line: Line<'_>) -> bool {
        let should_drop = self.headers.contains(line.text.trim_end());
        record_drop(&mut self.skip_header_blank, should_drop)
    }

    /// Drop a build statement for an opted-in node or declared state path.
    fn drop_excluded_build(&mut self, line: Line<'_>, excluded: &NodeFilter<'_>) -> bool {
        let should_drop = line
            .build_statement()
            .is_some_and(|statement| statement.is_excluded(excluded));
        record_drop(&mut self.skip_build, should_drop)
    }

    /// Drop a rule definition no unannotated build statement references.
    fn drop_unreferenced_rule(&mut self, line: Line<'_>, kept_rules: &BTreeSet<String>) -> bool {
        let should_drop = line
            .rule_name()
            .is_some_and(|rule| !kept_rules.contains(rule));
        record_drop(&mut self.skip_rule, should_drop)
    }
}

/// Mark a skip flag when `should_drop`, returning whether the line is dropped.
fn record_drop(flag: &mut bool, should_drop: bool) -> bool {
    if should_drop {
        *flag = true;
    }
    should_drop
}

/// Clear a skip flag when `block_ended`, returning whether `line` is dropped.
fn clear_skip(active: &mut bool, block_ended: bool, line: Line<'_>) -> bool {
    if !*active {
        return false;
    }
    if !block_ended {
        return false;
    }
    *active = false;
    line.is_blank()
}

/// Return the annotated nodes plus hidden outputs of their ADR-0084 phony
/// aliases.
///
/// An executable `actions` entry is lowered to a hidden output statement and a
/// `phony` alias that publishes the manifest name. Both statements belong to
/// the annotated node, so excluding only the alias would leave the hidden
/// statement's bindings, such as an `order_only_deps` tail, in the compared
/// text.
fn expanded_annotated_nodes(
    lines: &[Line<'_>],
    annotated_nodes: &BTreeSet<Utf8PathBuf>,
) -> BTreeSet<Utf8PathBuf> {
    let mut expanded = annotated_nodes.clone();
    for line in lines {
        let Some(statement) = line.build_statement() else {
            continue;
        };
        let aliases_annotated = statement
            .outputs
            .split_whitespace()
            .any(|output| annotated_nodes.contains(&Utf8PathBuf::from(output)));
        if !aliases_annotated {
            continue;
        }
        let Some(hidden) = statement.phony_alias_hidden_output() else {
            continue;
        };
        expanded.insert(Utf8PathBuf::from(hidden));
    }
    expanded
}

/// Return the rule names referenced by at least one unannotated build statement.
fn kept_rule_names(lines: &[Line<'_>], excluded: &NodeFilter<'_>) -> BTreeSet<String> {
    lines
        .iter()
        .filter_map(|line| line.build_statement())
        .filter(|statement| !statement.is_excluded(excluded))
        .map(|statement| statement.rule.to_owned())
        .collect()
}

/// Return the first line present in one sequence and not the other.
fn first_difference(left: &[String], right: &[String]) -> String {
    for (index, line) in left.iter().enumerate() {
        match right.get(index) {
            Some(other) if other == line => {}
            Some(other) => return format!("expected {line:?}, got {other:?}"),
            None => return format!("unexpected trailing line {line:?}"),
        }
    }
    right
        .get(left.len())
        .cloned()
        .unwrap_or_else(|| "<line count differs>".to_owned())
}
