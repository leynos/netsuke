//! Generation tests for the hidden-output reference on an executable `phony`
//! edge.
//!
//! The reference reaches a recipe only through an edge-level `command`
//! override, so these tests pin where that binding appears, what it carries for
//! each transport, and which edges are refused. Real-Ninja execution lives in
//! `tests/ninja_phony_depfile_tests.rs`; PowerShell is not installed on the
//! gate host, so its coverage stops at decoding the emitted payload.
//!
//! The fixtures and text readers below are shared by the two submodules: one
//! pins the emitted shapes, the other pins the eligibility refusals.

use super::super::test_support::power_shell_interpreter;
use crate::ast::{CommandIsolation, Recipe, StringOrList};
use crate::ir::{Action, BuildEdge, BuildGraph, DependencyOrder};
use crate::ninja_gen::HIDDEN_OUTPUT_VARIABLE;
use anyhow::{Context, Result, ensure};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use camino::Utf8PathBuf;

/// Prefix of the hidden output Ninja runs an executable `phony` edge against.
const HIDDEN_PREFIX: &str = ".netsuke/phony/edge-";

/// Generated Ninja text under inspection.
#[derive(Clone, Copy)]
struct Ninja<'a>(&'a str);

impl<'a> Ninja<'a> {
    /// Wrap generated text for inspection.
    const fn new(text: &'a str) -> Self {
        Self(text)
    }

    /// Borrow the underlying text.
    const fn as_str(self) -> &'a str {
        self.0
    }
}

/// One action identifier, as a fixture names it.
#[derive(Clone, Copy)]
struct ActionId<'a>(&'a str);

/// One output path, as a fixture declares it.
#[derive(Clone, Copy)]
struct Output<'a>(&'a str);

impl std::fmt::Display for ActionId<'_> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(self.0)
    }
}

impl std::fmt::Display for Output<'_> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(self.0)
    }
}

/// Build an executable action whose recipe optionally names its hidden output.
fn action_naming(command: &str, names_hidden_output: bool) -> Action {
    Action {
        recipe: Recipe::Command {
            command: StringOrList::String(command.to_owned()),
            isolation: CommandIsolation::Shared,
        },
        description: None,
        depfile: Some("deps.d".to_owned()),
        deps_format: None,
        pool: None,
        restat: false,
        names_hidden_output,
    }
}

/// Insert one edge naming a single output under `action_id`.
fn insert_edge(graph: &mut BuildGraph, action_id: ActionId<'_>, output: Output<'_>, phony: bool) {
    graph
        .insert_edge(BuildEdge {
            action_id: action_id.to_string(),
            inputs: Vec::new(),
            implicit_deps: Vec::new(),
            dependency_order: DependencyOrder::Parallel,
            explicit_outputs: vec![Utf8PathBuf::from(output.to_string())],
            implicit_outputs: Vec::new(),
            order_only_deps: Vec::new(),
            progress_label: None,
            phony,
            always: false,
            output_visibility: crate::ir::EdgeOutputVisibility::default(),
        })
        .expect("fixture outputs are unique");
}

/// Build one opted-in action behind one executable `phony` edge.
fn opted_in_graph(command: &str) -> BuildGraph {
    let mut graph = BuildGraph::default();
    graph
        .actions
        .insert("publish".to_owned(), action_naming(command, true));
    insert_edge(&mut graph, ActionId("publish"), Output("result.txt"), true);
    graph.default_targets.push(Utf8PathBuf::from("result.txt"));
    graph
}

/// Return the statement prefix that only the hidden executable line carries.
///
/// The public alias names the hidden output as its dependency, so a substring
/// search would match it too; the expected output position is what separates
/// the two statements.
fn hidden_statement_prefix() -> String {
    format!("build {HIDDEN_PREFIX}")
}

/// Return the generated line naming the hidden output of `graph`.
///
/// # Errors
///
/// Returns an error when the text does not name exactly one hidden output.
fn hidden_line(ninja: Ninja<'_>) -> Result<String> {
    let prefix = hidden_statement_prefix();
    let lines: Vec<&str> = ninja
        .as_str()
        .lines()
        .filter(|line| line.starts_with(&prefix))
        .collect();
    ensure!(
        lines.len() == 1,
        "the generated text must name one hidden statement:\n{}",
        ninja.as_str()
    );
    lines
        .first()
        .map(|line| (*line).to_owned())
        .context("the hidden statement must be present")
}

/// Return the hidden output of the edge that runs `action_id`.
///
/// A staged serial bundle lowers each dependency to its own hidden statement,
/// so the rule name is what identifies the one under test.
///
/// # Errors
///
/// Returns an error when no statement runs that rule against a hidden output.
fn hidden_output_for(ninja: Ninja<'_>, action_id: ActionId<'_>) -> Result<String> {
    let marker = format!(": {action_id} ");
    let line = ninja
        .as_str()
        .lines()
        .find(|line| line.starts_with(&hidden_statement_prefix()) && line.contains(&marker))
        .with_context(|| {
            format!(
                "the text must run {action_id} against a hidden output:\n{}",
                ninja.as_str()
            )
        })?;
    line.strip_prefix("build ")
        .and_then(|rest| rest.split_once(marker.as_str()))
        .map(|(outputs, _)| outputs.to_owned())
        .context("the hidden statement must separate outputs from its rule")
}

/// Return the hidden output path from the generated text.
///
/// # Errors
///
/// Returns an error when no hidden output is named.
fn hidden_output(ninja: Ninja<'_>) -> Result<String> {
    let line = hidden_line(ninja)?;
    let outputs = line
        .strip_prefix("build ")
        .and_then(|rest| rest.split_once(": "))
        .map(|(outputs, _)| outputs)
        .context("the hidden statement must separate outputs from its rule")?;
    Ok(outputs.to_owned())
}

/// Return one binding indented under the hidden statement.
///
/// # Errors
///
/// Returns an error when the hidden statement does not carry `key`.
fn hidden_binding(ninja: Ninja<'_>, key: &str) -> Result<String> {
    let prefix = hidden_statement_prefix();
    let binding = format!("  {key} = ");
    let mut lines = ninja.as_str().lines();
    lines
        .find(|line| line.starts_with(&prefix))
        .with_context(|| {
            format!(
                "the generated text must name one hidden statement:\n{}",
                ninja.as_str()
            )
        })?;
    lines
        .take_while(|line| !line.is_empty())
        .find(|line| line.starts_with(&binding))
        .map(str::to_owned)
        .with_context(|| format!("the hidden statement must carry a `{key}` binding"))
}

/// Return the `command` binding indented under the hidden statement.
///
/// # Errors
///
/// Returns an error when the hidden statement carries no command binding.
fn hidden_command_line(ninja: Ninja<'_>) -> Result<String> {
    hidden_binding(ninja, "command")
}

/// Return the public alias's statement and its indented bindings.
///
/// The `build` line alone cannot show an indented `command`, so the bindings
/// beneath it are part of what a "bare phony statement" claim must cover.
///
/// # Errors
///
/// Returns an error when the text names no public alias.
fn alias_statement(ninja: Ninja<'_>) -> Result<Vec<String>> {
    let mut lines = ninja.as_str().lines();
    let build_line = lines
        .find(|line| line.starts_with("build result.txt: phony"))
        .context("the public alias must exist")?;
    let bindings = lines.take_while(|line| !line.is_empty()).map(str::to_owned);
    Ok(std::iter::once(build_line.to_owned())
        .chain(bindings)
        .collect())
}

/// Decode UTF-16LE bytes into text.
///
/// # Errors
///
/// Returns an error when the bytes do not hold whole code units or are not
/// UTF-16 text.
#[expect(
    clippy::little_endian_bytes,
    reason = "PowerShell -EncodedCommand encodes UTF-16LE"
)]
fn utf16le_text(bytes: &[u8]) -> Result<String> {
    let (pairs, remainder) = bytes.as_chunks::<2>();
    ensure!(
        remainder.is_empty(),
        "a UTF-16LE payload must hold whole code units"
    );
    let units: Vec<u16> = pairs.iter().map(|pair| u16::from_le_bytes(*pair)).collect();
    String::from_utf16(&units).context("the payload must be UTF-16LE text")
}

/// Decode one raw Base64 UTF-16LE payload.
///
/// # Errors
///
/// Returns an error when the payload is not Base64 or not UTF-16LE text.
fn decode_base64_payload(payload: &str) -> Result<String> {
    let bytes = STANDARD
        .decode(payload.trim())
        .context("the payload must be Base64")?;
    utf16le_text(&bytes)
}

/// Decode the UTF-16LE Base64 payload of one encoded PowerShell command.
///
/// # Errors
///
/// Returns an error when the command carries no payload or the payload is not
/// Base64 encoded UTF-16LE text.
fn decode_power_shell(command: &str) -> Result<String> {
    let payload = command
        .split_once("-EncodedCommand ")
        .map(|(_, payload)| payload.trim())
        .context("an encoded PowerShell command must carry a payload")?;
    decode_base64_payload(payload)
}

mod eligibility;
mod emission;
