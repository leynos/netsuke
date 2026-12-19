//! Annotate a manifest's YAML tree for the non-contagion enumeration.
//!
//! The enumeration needs to add one opt-in to one node and leave everything else
//! untouched, then reload the result through the real loader so the loader — not
//! this helper — decides whether the annotated manifest is valid. Editing the
//! parsed YAML tree, rather than the text, is what makes "one declaration on one
//! node" a fact the test can rely on.
//!
//! Scope and reuse policy: local to the non-contagion test crate. It mutates a
//! `serde_yaml::Value` in memory and serializes it back; it does not judge
//! whether the result loads.

use anyhow::{Context, Result, bail};
use serde_yaml::{Mapping, Value};

/// The kind of node an opt-in applies to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum NodeKind {
    /// A `targets:` entry.
    Target,
    /// An `actions:` entry.
    Action,
}

impl NodeKind {
    /// Return the manifest key this kind of node lives under.
    #[must_use]
    pub const fn section(self) -> &'static str {
        match self {
            Self::Target => "targets",
            Self::Action => "actions",
        }
    }
}

/// One per-node opt-in declaration.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum OptIn {
    /// `console: true`.
    Console,
    /// `always: true`.
    Always,
    /// `order_only_deps: [order-only.sentinel]`.
    OrderOnlyDeps,
    /// `dependency_order: serial`.
    DependencyOrderSerial,
    /// `command_isolation: isolated`, which requires a command list.
    CommandIsolationIsolated,
}

/// The path an order-only opt-in adds as the edge's order-only dependency.
///
/// It is not a declared node, so adding it changes only the opted-in edge's
/// `||` list and cannot introduce a cycle when several nodes are annotated at
/// once.
pub const ORDER_ONLY_SENTINEL: &str = "order-only.sentinel";

impl OptIn {
    /// Return every opt-in a target may take, in catalogue order.
    #[must_use]
    pub const fn all() -> [Self; 5] {
        [
            Self::Console,
            Self::Always,
            Self::OrderOnlyDeps,
            Self::DependencyOrderSerial,
            Self::CommandIsolationIsolated,
        ]
    }

    /// Return the YAML key this opt-in sets.
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::Console => "console",
            Self::Always => "always",
            Self::OrderOnlyDeps => "order_only_deps",
            Self::DependencyOrderSerial => "dependency_order",
            Self::CommandIsolationIsolated => "command_isolation",
        }
    }

    /// Return the value this opt-in sets.
    #[must_use]
    pub fn value(self) -> Value {
        match self {
            Self::Console | Self::Always => Value::Bool(true),
            Self::OrderOnlyDeps => {
                Value::Sequence(vec![Value::String(ORDER_ONLY_SENTINEL.to_owned())])
            }
            Self::DependencyOrderSerial => Value::String("serial".to_owned()),
            Self::CommandIsolationIsolated => Value::String("isolated".to_owned()),
        }
    }

    /// Return the opt-in's stable catalogue identifier.
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::Console => "console",
            Self::Always => "always",
            Self::OrderOnlyDeps => "order-only-deps",
            Self::DependencyOrderSerial => "dependency-order-serial",
            Self::CommandIsolationIsolated => "command-isolation-isolated",
        }
    }
}

/// Annotate `yaml` by adding `opt_in` to the node named `node`.
///
/// Targets and actions are matched by their `name` field.
/// `CommandIsolationIsolated` rewrites a scalar `command` into a one-element
/// list, because isolated mode is only valid on a command list; that rewrite is
/// the opt-in's own declaration, not a change to a neighbour.
///
/// # Errors
///
/// Returns an error when the YAML does not parse, the named node is absent, or
/// the opt-in cannot be applied to that node.
pub fn annotate(yaml: &str, kind: NodeKind, node: &str, opt_in: OptIn) -> Result<String> {
    let mut document: Value = serde_yaml::from_str(yaml).context("parse the base manifest")?;
    let section = section_mut(&mut document, kind)?;
    let entry = find_entry(section, node)
        .with_context(|| format!("base manifest should contain the node {node}"))?;
    let mapping = entry
        .as_mapping_mut()
        .with_context(|| format!("the node {node} should be a mapping"))?;
    if opt_in == OptIn::CommandIsolationIsolated {
        wrap_scalar_command(mapping)
            .with_context(|| format!("command_isolation should apply to the node {node}"))?;
    }
    mapping.insert(Value::String(opt_in.key().to_owned()), opt_in.value());
    serde_yaml::to_string(&document).context("serialize the annotated manifest")
}

/// Report whether `opt_in` applies to the node named `node`.
///
/// Most opt-ins apply to every node, but `command_isolation: isolated` needs a
/// command list to isolate, so it does not apply to a target that delegates to
/// a named rule. The enumeration leaves such pairs out instead of asking the
/// annotator to invent a command list the node never had.
///
/// # Errors
///
/// Returns an error when the YAML does not parse or the node is absent.
pub fn applies_to(yaml: &str, kind: NodeKind, node: &str, opt_in: OptIn) -> Result<bool> {
    if opt_in != OptIn::CommandIsolationIsolated {
        return Ok(true);
    }
    let document: Value = serde_yaml::from_str(yaml).context("parse the base manifest")?;
    let key = kind.section();
    let entries = document
        .get(key)
        .and_then(Value::as_sequence)
        .with_context(|| format!("the base manifest should have a {key} list"))?;
    let entry = entries
        .iter()
        .find(|entry| entry.get("name").and_then(Value::as_str) == Some(node))
        .with_context(|| format!("base manifest should contain the node {node}"))?;
    let mapping = entry
        .as_mapping()
        .with_context(|| format!("the node {node} should be a mapping"))?;
    Ok(mapping.contains_key("command"))
}

/// Return the mapping sequence a node kind lives under.
fn section_mut(document: &mut Value, kind: NodeKind) -> Result<&mut Vec<Value>> {
    let key = kind.section();
    document
        .get_mut(key)
        .and_then(Value::as_sequence_mut)
        .with_context(|| format!("the base manifest should have a {key} list"))
}

/// Return the entry of `entries` whose `name` is `node`.
fn find_entry<'a>(entries: &'a mut [Value], node: &str) -> Option<&'a mut Value> {
    entries
        .iter_mut()
        .find(|entry| entry.get("name").and_then(Value::as_str) == Some(node))
}

/// Rewrite a scalar `command` into a one-element list.
fn wrap_scalar_command(mapping: &mut Mapping) -> Result<()> {
    match mapping.get_mut(Value::String("command".to_owned())) {
        Some(Value::String(command)) => {
            let scalar = std::mem::take(command);
            mapping.insert(
                Value::String("command".to_owned()),
                Value::Sequence(vec![Value::String(scalar)]),
            );
            Ok(())
        }
        Some(Value::Sequence(_)) => Ok(()),
        Some(_) => bail!("command_isolation requires a string or list command"),
        None => bail!("command_isolation requires a command"),
    }
}

#[cfg(test)]
#[path = "annotate/tests.rs"]
mod tests;
