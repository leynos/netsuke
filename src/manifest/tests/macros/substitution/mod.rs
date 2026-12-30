//! Shared fixtures for the 7.1.3 macro-substitution spike.
//!
//! The spike proves how a test can replace a manifest macro with a stand-in,
//! or observe one without replacing it, by rebinding the import prelude that
//! production registration builds. Everything in this module tree is
//! `#[cfg(test)]`: the installer has no production caller until roadmap 7.3.3
//! wires it through `TemplateOverlays`.
//!
//! The fixtures keep three boundaries visible to every test:
//!
//! - the *environment* is built by the production registration path, never by
//!   an emulation of it;
//! - every fixture macro starts with `{% do probe('<id>') %}`, so a test can
//!   count how often a target actually ran rather than trusting its output;
//! - sentinel templates export fixed text, so a comparison cannot pass because
//!   two real renders happened to agree.

pub(crate) mod argument_shapes;
pub(crate) mod budget;
pub(crate) mod call_shapes;
pub(crate) mod characterization;
pub(crate) mod controls;
pub(crate) mod installation;
pub(crate) mod kernel;
pub(crate) mod macro_capture;
pub(crate) mod pipeline;
pub(crate) mod rebinding;
pub(crate) mod recursion;
pub(crate) mod rejection;
pub(crate) mod substitution_property_tests;
pub(crate) mod support;
pub(crate) mod target_metering;
pub(crate) mod telemetry;
pub(crate) mod wrapper_shape;

use std::sync::{Arc, Mutex, PoisonError};

use anyhow::{Context as _, Result as AnyResult};
use minijinja::value::Value;
use minijinja::{Captured, Environment, Error, UndefinedBehavior};
use rstest::fixture;

use crate::ast::MacroDefinition;
use crate::manifest::ManifestValue;
use crate::manifest::budget::ManifestBudget;
use crate::manifest::jinja_macros::{register_manifest_macros_with_budget, render_template};

/// Global name production uses for the accumulated macro-import prelude.
///
/// Pinned here as a literal because the characterization suite is the place
/// that records the observable production contract; a rename in the
/// production module must show up in this suite.
pub(crate) const MACRO_IMPORTS_GLOBAL: &str = "__netsuke_manifest_macro_imports";

/// Build the strict environment the manifest loader builds.
#[fixture]
pub(crate) fn strict_env() -> Environment<'static> {
    let mut env = Environment::new();
    env.set_undefined_behavior(UndefinedBehavior::Strict);
    env
}

/// Build one macro definition from its signature and body.
pub(crate) fn definition(signature: &str, body: &str) -> MacroDefinition {
    MacroDefinition {
        signature: signature.to_owned(),
        body: body.to_owned(),
    }
}

/// Build the manifest document production receives for `definitions`.
pub(crate) fn macro_document(definitions: &[MacroDefinition]) -> AnyResult<ManifestValue> {
    let macros =
        serde_json::to_value(definitions).context("macro fixture definitions should serialize")?;
    Ok(serde_json::json!({ "macros": macros }))
}

/// Register `definitions` through the production registration path.
///
/// The returned budget is the one the registration charged, so a test can
/// assert later consumption against the same accounting.
pub(crate) fn register_definitions(
    env: &mut Environment<'static>,
    definitions: &[MacroDefinition],
) -> AnyResult<ManifestBudget> {
    let budget = ManifestBudget::default();
    let document = macro_document(definitions)?;
    register_manifest_macros_with_budget(&document, env, &budget)?;
    Ok(budget)
}

/// Read the live prelude text from the environment, if one is registered.
pub(crate) fn prelude(env: &Environment<'static>) -> Option<String> {
    env.globals().find_map(|(name, value)| {
        (name == MACRO_IMPORTS_GLOBAL)
            .then(|| value.as_str().map(str::to_owned))
            .flatten()
    })
}

/// A sentinel template's name, exported macro, and fixed rendered text.
#[derive(Clone, Copy)]
pub(crate) struct Sentinel<'a> {
    /// Template name to register.
    pub(crate) template: &'a str,
    /// Macro the template exports.
    pub(crate) macro_name: &'a str,
    /// Fixed text the macro renders.
    pub(crate) output: &'a str,
}

/// Register a template exporting one macro that renders fixed text.
pub(crate) fn sentinel_template(
    env: &mut Environment<'static>,
    sentinel: Sentinel<'_>,
) -> AnyResult<()> {
    let source = format!(
        "{{% macro {}() %}}{}{{% endmacro %}}",
        sentinel.macro_name, sentinel.output
    );
    env.add_template_owned(sentinel.template.to_owned(), source)
        .with_context(|| format!("sentinel template {} should compile", sentinel.template))?;
    Ok(())
}

/// Render `template_name` with an empty context and return its captured state.
pub(crate) fn capture<'env>(
    env: &'env Environment<'_>,
    template_name: &str,
) -> AnyResult<Captured<'env>> {
    let template = env
        .get_template(template_name)
        .with_context(|| format!("template {template_name} should exist"))?;
    Ok(template.render_captured(())?)
}

/// Look up one exported value in a captured render state.
pub(crate) fn captured_value(state: &minijinja::State<'_, '_>, name: &str) -> AnyResult<Value> {
    state
        .lookup(name)
        .with_context(|| format!("captured state should export {name}"))
}

/// Return the parameter names a macro exports through its `arguments` attribute.
pub(crate) fn macro_arguments(value: &Value) -> AnyResult<Vec<String>> {
    let arguments = value
        .get_attr("arguments")
        .context("a macro value should expose its arguments")?;
    arguments
        .try_iter()
        .context("macro arguments should iterate")?
        .map(|item| {
            item.as_str()
                .map(str::to_owned)
                .context("each macro parameter name should be a string")
        })
        .collect()
}

/// Return the boolean `caller` attribute of a macro value.
pub(crate) fn macro_caller(value: &Value) -> AnyResult<bool> {
    let caller = value
        .get_attr("caller")
        .context("a macro value should expose its caller attribute")?;
    bool::try_from(caller).context("the caller attribute should be a boolean")
}

/// Count fixture-macro invocations through a `probe` template global.
///
/// Each fixture macro begins with `{% do probe('<id>') %}`, so a test can tell
/// a real target invocation from a bypassed wrapper that merely rendered the
/// expected text.
#[derive(Clone, Default)]
pub(crate) struct Probe {
    /// Identifiers in call order.
    calls: Arc<Mutex<Vec<String>>>,
}

impl Probe {
    /// Register the counting `probe` global in `env`.
    pub(crate) fn install(&self, env: &mut Environment<'static>) {
        let calls = Arc::clone(&self.calls);
        env.add_function("probe", move |identifier: String| -> Result<Value, Error> {
            calls
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push(identifier);
            Ok(Value::from(""))
        });
    }

    /// Return the recorded identifiers in call order.
    pub(crate) fn calls(&self) -> Vec<String> {
        self.calls
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// Return how often `identifier` was recorded.
    pub(crate) fn count(&self, identifier: &str) -> usize {
        self.calls()
            .iter()
            .filter(|recorded| recorded.as_str() == identifier)
            .count()
    }
}

/// Supply a fresh counting probe for one test.
#[fixture]
pub(crate) fn counting_probe() -> Probe {
    Probe::default()
}

/// Render through the production prelude-aware template path.
pub(crate) fn render(env: &Environment<'static>, template: &str) -> Result<String, Error> {
    render_template(env, template, &())
}

/// Assert that `actual` equals `expected`, naming both on failure.
///
/// Wrapping the comparison keeps every call site's diagnostic wording in one
/// place while still satisfying the repository rule that no assertion is
/// message-free.
pub(crate) fn assert_rendered(actual: &str, expected: &str) {
    assert_eq!(
        actual, expected,
        "expected rendered text {expected:?}, got {actual:?}"
    );
}
