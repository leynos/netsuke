//! The former derived deserializers, kept as an oracle.
//!
//! `Rule`, `Target` and `StringOrList` once derived `Deserialize` with
//! `flatten` and `untagged`. These copies retain those derives so the
//! equivalence tests can ask them what was accepted, and as what.

use netsuke::ast::{DependencyOrder, Recipe, Vars};
use serde::{Deserialize, Serialize};

/// The former untagged derive of `StringOrList`.
#[derive(Debug, Default, Deserialize, Serialize)]
#[serde(untagged)]
pub(super) enum LegacyStringOrList {
    /// No value provided.
    #[default]
    Empty,
    /// A single string item.
    String(String),
    /// A list of string items.
    List(Vec<String>),
}

/// The former flattening derive of `Rule`.
#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct LegacyRule {
    /// Rule identifier.
    name: String,
    /// Flattened recipe.
    #[serde(flatten)]
    recipe: Recipe,
    /// Optional summary.
    description: Option<String>,
}

/// The former flattening derive of `Target`.
#[expect(
    clippy::struct_excessive_bools,
    reason = "mirrors the independent controls of the manifest target"
)]
#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct LegacyTarget {
    /// Output names.
    name: LegacyStringOrList,
    /// Flattened recipe.
    #[serde(flatten)]
    recipe: Recipe,
    /// Input files.
    #[serde(default)]
    sources: LegacyStringOrList,
    /// Prerequisites.
    #[serde(default)]
    deps: LegacyStringOrList,
    /// Ordering policy.
    #[serde(default)]
    dependency_order: DependencyOrder,
    /// Order-only prerequisites.
    #[serde(default)]
    order_only_deps: LegacyStringOrList,
    /// Target variables.
    #[serde(default)]
    vars: Vars,
    /// Logical operation marker.
    #[serde(default)]
    phony: bool,
    /// Always-run marker.
    #[serde(default)]
    always: bool,
    /// Console pool marker.
    #[serde(default)]
    console: bool,
    /// Unevaluated `when` marker.
    #[serde(default)]
    conditional: bool,
    /// Optional summary.
    #[serde(default)]
    description: Option<String>,
}
