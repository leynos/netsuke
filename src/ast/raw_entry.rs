//! Mapping-shaped inputs for `Rule` and `Target`.
//!
//! A flattened recipe would make Serde buffer the entry and read it outside
//! the path tracker, so these structs name the recipe fields themselves and
//! then hand them to the shared recipe selection.

use std::{fmt, marker::PhantomData};

use serde::{
    Deserialize,
    de::{Deserializer, MapAccess, Visitor, value::MapAccessDeserializer},
};

use super::{
    DependencyOrder, RawRecipe, Rule, StringOrList, Target, Vars,
    uncoerced::{UncoercedIsolation, UncoercedString},
};

/// Read `T` from a mapping only.
///
/// A derived struct also accepts a positional sequence, which a manifest
/// entry never has.
struct MappingOnly<T> {
    /// Name of the public type, used in type errors.
    expecting: &'static str,
    /// Struct to read from the mapping.
    target: PhantomData<T>,
}

impl<'de, T: Deserialize<'de>> Visitor<'de> for MappingOnly<T> {
    type Value = T;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.expecting)
    }

    fn visit_map<A>(self, map: A) -> Result<T, A::Error>
    where
        A: MapAccess<'de>,
    {
        T::deserialize(MapAccessDeserializer::new(map))
    }
}

/// Deserialize `T` from a mapping, naming `expecting` when given anything else.
///
/// # Errors
///
/// Returns the deserializer's error for a non-mapping or an invalid field.
fn from_mapping<'de, D, T>(deserializer: D, expecting: &'static str) -> Result<T, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    deserializer.deserialize_map(MappingOnly {
        expecting,
        target: PhantomData,
    })
}

/// Fields of a rule as written.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawRule {
    /// See [`Rule::name`].
    name: String,
    /// Recipe field `command`.
    command: Option<StringOrList>,
    /// Recipe field `script`.
    script: Option<UncoercedString>,
    /// Recipe field `rule`.
    rule: Option<StringOrList>,
    /// Recipe field `command_isolation`.
    command_isolation: Option<UncoercedIsolation>,
    /// See [`Rule::description`].
    description: Option<String>,
}

impl<'de> Deserialize<'de> for Rule {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let raw: RawRule = from_mapping(deserializer, "struct Rule")?;
        let recipe = RawRecipe {
            command: raw.command,
            script: raw.script.map(|script| script.0),
            rule: raw.rule,
            command_isolation: raw.command_isolation.map(|mode| mode.0),
        }
        .select::<D::Error>()?;
        Ok(Self {
            name: raw.name,
            recipe,
            description: raw.description,
        })
    }
}

/// Fields of a target as written.
#[expect(
    clippy::struct_excessive_bools,
    reason = "manifest controls are independent and may be combined"
)]
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawTarget {
    /// See [`Target::name`].
    name: StringOrList,
    /// Recipe field `command`.
    command: Option<StringOrList>,
    /// Recipe field `script`.
    script: Option<UncoercedString>,
    /// Recipe field `rule`.
    rule: Option<StringOrList>,
    /// Recipe field `command_isolation`.
    command_isolation: Option<UncoercedIsolation>,
    /// See [`Target::sources`].
    #[serde(default)]
    sources: StringOrList,
    /// See [`Target::deps`].
    #[serde(default)]
    deps: StringOrList,
    /// See [`Target::dependency_order`].
    #[serde(default)]
    dependency_order: DependencyOrder,
    /// See [`Target::order_only_deps`].
    #[serde(default)]
    order_only_deps: StringOrList,
    /// See [`Target::vars`].
    #[serde(default)]
    vars: Vars,
    /// See [`Target::phony`].
    #[serde(default)]
    phony: bool,
    /// See [`Target::always`].
    #[serde(default)]
    always: bool,
    /// See [`Target::console`].
    #[serde(default)]
    console: bool,
    /// See [`Target::conditional`].
    #[serde(default)]
    conditional: bool,
    /// See [`Target::description`].
    #[serde(default)]
    description: Option<String>,
}

impl<'de> Deserialize<'de> for Target {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let raw: RawTarget = from_mapping(deserializer, "struct Target")?;
        let recipe = RawRecipe {
            command: raw.command,
            script: raw.script.map(|script| script.0),
            rule: raw.rule,
            command_isolation: raw.command_isolation.map(|mode| mode.0),
        }
        .select::<D::Error>()?;
        Ok(Self {
            name: raw.name,
            recipe,
            sources: raw.sources,
            deps: raw.deps,
            dependency_order: raw.dependency_order,
            order_only_deps: raw.order_only_deps,
            vars: raw.vars,
            phony: raw.phony,
            always: raw.always,
            console: raw.console,
            conditional: raw.conditional,
            description: raw.description,
        })
    }
}
