//! Helpers for registering and invoking manifest-defined Jinja macros.
//!
//! The manifest can define reusable macros via the `macros` section. This
//! module compiles those macros into standalone templates and exposes them to
//! the main rendering environment so manifest templates can invoke them like
//! built-in helpers.

use super::ManifestValue;
use crate::ast::MacroDefinition;
use crate::localization::{self, keys};
use crate::manifest::budget::adapter::{BudgetErrorExt, preserves_budget_exhaustion};
use crate::manifest::budget::{ManifestBudget, ManifestBudgetStage};
use anyhow::{Context, Result};
use confinement::check_confinement;
use minijinja::{Environment, Error, ErrorKind, value::Value};
use serde::Serialize;

mod call;
mod confinement;
mod expression;
mod imports;
mod invocation;
mod metering;
mod order_hint;
mod query_classification;
#[cfg(test)]
mod substitution;
pub(crate) use expression::{ExpressionEvaluation, evaluate_with_state};
pub(crate) use query_classification::QueryEvaluation;
use query_classification::classify_query_evaluation;
#[cfg(test)]
pub(crate) use substitution::{
    CallerStyle, CapturedMacro, DoubleInstallation, DoubleMode, ImportRecord, MacroDouble,
    MacroDoubleError, MacroObservation, MacroObserver, MacroSite, ReservedNameKind, capture_target,
    check_stand_in_source, initialize_target, install_bare_stand_in, install_globals_only,
    install_macro_doubles, install_self_calling_loop, parameter_names, rebind, rebuild_records,
    render_prelude, wrapper_source,
};
pub(crate) mod telemetry;

// Only the manifest test suite reaches the helper through the parent path;
// `invocation` imports it from the sibling module directly.
#[cfg(test)]
pub(crate) use call::call_macro_value;
pub(crate) use imports::parse_macro_name;
use imports::{macro_imports, macro_template_name, register_macro_import};
use invocation::{initialize_macro_within_budget, make_macro_fn};

#[cfg(test)]
mod typed_exhaustion_tests;

/// Global name holding accumulated import statements for manifest macros.
pub(crate) const MACRO_IMPORTS_GLOBAL: &str = "__netsuke_manifest_macro_imports";

/// Return the prelude global name for tests that assert its spelling.
///
/// The constant is private to the `jinja_macros` module tree in ordinary
/// builds; the substitution suites compare against the same literal through
/// this accessor rather than duplicating it.
#[cfg(test)]
pub(crate) const fn macro_imports_global_name() -> &'static str {
    MACRO_IMPORTS_GLOBAL
}

/// Borrow the budget and refusal policy one `when` evaluation runs under.
///
/// Bundling the pair keeps `evaluate_when_expression` and
/// `render_when_template` within the repository's four-argument limit while
/// still letting the caller decide whether a refused helper is a conditional
/// entry or a genuine failure (C5).
#[derive(Clone, Copy, Debug)]
pub(crate) struct EvaluationBoundary<'a> {
    /// Shared resource accounting for this complete manifest evaluation.
    pub(crate) budget: &'a ManifestBudget,
    /// Whether a refused helper marks the condition conditional.
    pub(crate) classifies_query_refusals: bool,
}

/// Evaluate a `when` expression when it has expression syntax.
///
/// Returns `None` when `MiniJinja` cannot compile expression syntax, allowing
/// the caller to preserve the established template-render fallback.
///
/// # Errors
///
/// Returns an error when a compiled expression fails for a reason other than
/// invoking a helper disabled during manifest queries.
pub(crate) fn evaluate_when_expression(
    env: &Environment,
    expression: &str,
    context: &Value,
    boundary: EvaluationBoundary<'_>,
) -> Result<Option<QueryEvaluation<bool>>> {
    boundary
        .budget
        .charge_source(expression.len(), ManifestBudgetStage::Source)
        .map_err(|exhaustion| exhaustion.into_error(ErrorKind::InvalidOperation))?;
    if env.compile_expression(expression).is_err() {
        return Ok(None);
    }
    let evaluation = evaluate_with_state(
        env,
        boundary.budget,
        &ExpressionEvaluation {
            expression,
            context,
            stage: ManifestBudgetStage::When,
        },
    );
    match evaluation {
        Err(error) if is_budget_error(&error) => Err(error.into()),
        result => classify_query_evaluation(result, boundary.classifies_query_refusals)
            .map(|query_evaluation| query_evaluation.map(|value| value.is_true()))
            .with_context(|| {
                localization::message(keys::MANIFEST_WHEN_EVAL_ERROR).with_arg("expr", expression)
            })
            .map(Some),
    }
}

/// Render a template-form `when` condition with query-disabled classification.
///
/// # Errors
///
/// Returns an error when template rendering fails for a reason other than a
/// helper disabled during manifest queries.
pub(crate) fn render_when_template(
    env: &Environment,
    template: &str,
    context: &Value,
    boundary: EvaluationBoundary<'_>,
) -> Result<QueryEvaluation<String>> {
    let evaluation = render_template_at(
        env,
        boundary.budget,
        &TemplateRenderRequest {
            template,
            context,
            stage: ManifestBudgetStage::When,
        },
    );
    match evaluation {
        Err(error) if is_budget_error(&error) => Err(error.into()),
        result => classify_query_evaluation(result, boundary.classifies_query_refusals)
            .with_context(|| {
                localization::message(keys::MANIFEST_WHEN_TEMPLATE_ERROR).with_arg("expr", template)
            }),
    }
}

/// Return whether a `MiniJinja` failure originated at the budget boundary.
fn is_budget_error(error: &Error) -> bool {
    matches!(error.kind(), ErrorKind::OutOfFuel | ErrorKind::WriteFailure)
}

/// Register a single manifest macro in the Jinja environment.
///
/// Compiles the macro body into a template and registers a callable function
/// with the extracted macro name. The template name is synthesised using the
/// provided index to ensure uniqueness.
///
/// # Errors
///
/// Returns an error if the macro signature is invalid or template compilation
/// fails.
#[cfg(test)]
pub(crate) fn register_macro(
    env: &mut Environment<'static>,
    macro_def: &MacroDefinition,
    index: usize,
) -> Result<()> {
    let budget = ManifestBudget::default();
    register_macro_with_budget(env, macro_def, index, budget)
}

/// Register one manifest macro with shared evaluation accounting.
fn register_macro_with_budget(
    env: &mut Environment<'static>,
    macro_def: &MacroDefinition,
    index: usize,
    budget: ManifestBudget,
) -> Result<()> {
    let name = parse_macro_name(&macro_def.signature)?;
    let template_name = macro_template_name(index, &name);
    let source = format!(
        "{{% macro {} %}}{}{{% endmacro %}}",
        macro_def.signature, macro_def.body
    );
    compile_macro_template(
        env,
        MacroTemplateRequest {
            template_name: &template_name,
            source,
            macro_name: &name,
            declaration: Some(macro_def),
        },
        &budget,
    )?;
    register_macro_import(env, &template_name, &name);
    env.add_function(name.clone(), make_macro_fn(template_name, name, budget));
    Ok(())
}

/// Borrow one macro-template compilation request.
pub(super) struct MacroTemplateRequest<'a> {
    /// Names the template to register.
    pub(super) template_name: &'a str,
    /// Holds the generated macro template source.
    pub(super) source: String,
    /// Names the exported macro for diagnostics.
    pub(super) macro_name: &'a str,
    /// Supplies the fields to confine when `source` wraps a definition.
    pub(super) declaration: Option<&'a MacroDefinition>,
}

/// Charge, register, and validate one macro template.
///
/// Registration and the test-only substitution installer share this path so a
/// generated template is charged and validated exactly like a manifest one.
///
/// # Errors
///
/// Returns an error when the source budget is exhausted, a supplied field
/// leaves the declaration, the template fails to compile or initialize within
/// budget, or it does not export the named macro.
pub(super) fn compile_macro_template(
    env: &mut Environment<'static>,
    request: MacroTemplateRequest<'_>,
    budget: &ManifestBudget,
) -> Result<()> {
    budget
        .charge_source(request.source.len(), ManifestBudgetStage::Source)
        .map_err(|exhaustion| exhaustion.into_error(ErrorKind::WriteFailure))?;
    let compile_failed = || {
        localization::message(keys::MANIFEST_MACRO_COMPILE_FAILED)
            .with_arg("name", request.macro_name)
    };
    if let Some(declaration) = request.declaration {
        check_confinement(env, declaration).with_context(compile_failed)?;
    }
    let template_name = request.template_name.to_owned();
    env.add_template_owned(template_name.clone(), request.source)
        .with_context(compile_failed)?;
    initialize_macro_within_budget(env, &template_name, request.macro_name, budget)?;
    Ok(())
}

/// Register all manifest macros from a YAML document.
///
/// Expects the YAML to have a `macros` key containing a sequence of mappings,
/// each with `signature` and `body` string fields. Registers each macro in the
/// environment using [`register_macro`].
///
/// # Errors
///
/// Returns an error if the YAML shape is invalid, any macro signature is
/// malformed, or template compilation fails.
#[cfg(test)]
pub(crate) fn register_manifest_macros(
    doc: &ManifestValue,
    env: &mut Environment<'static>,
) -> Result<()> {
    let budget = ManifestBudget::default();
    register_manifest_macros_with_budget(doc, env, &budget)
}

/// Register all manifest macros while charging the shared resource budget.
///
/// # Errors
///
/// Returns an error if macro source exhausts the budget, the YAML shape is
/// invalid, a signature is malformed, or template compilation fails.
pub(crate) fn register_manifest_macros_with_budget(
    doc: &ManifestValue,
    env: &mut Environment<'static>,
    budget: &ManifestBudget,
) -> Result<()> {
    let Some(macros) = doc.get("macros").cloned() else {
        return Ok(());
    };

    let defs: Vec<MacroDefinition> = serde_json::from_value(macros)
        .context(localization::message(keys::MANIFEST_MACRO_SEQUENCE_INVALID))?;

    for (idx, def) in defs.iter().enumerate() {
        register_macro_with_budget(env, def, idx, budget.clone()).with_context(|| {
            localization::message(keys::MANIFEST_MACRO_REGISTER_FAILED)
                .with_arg("signature", &def.signature)
        })?;
    }
    Ok(())
}

/// Render a manifest template with all registered manifest macros imported.
///
/// Imports place macro values in the active template state, which preserves
/// Jinja caller-block context without raw pointers or extended lifetimes.
///
/// Renders are traced and metered with bounded data only: the outcome, whether
/// macro imports were present, and — on failure — the `MiniJinja` error kind.
/// Template text, macro names, and context values never reach telemetry.
#[cfg(test)]
pub(crate) fn render_template(
    env: &Environment,
    template: &str,
    context: &impl Serialize,
) -> Result<String, Error> {
    let budget = ManifestBudget::default();
    render_template_with_budget(env, template, context, &budget)
}

/// Render a template with the caller's shared manifest resource budget.
pub(crate) fn render_template_with_budget(
    env: &Environment,
    template: &str,
    context: &impl Serialize,
    budget: &ManifestBudget,
) -> Result<String, Error> {
    render_template_at(
        env,
        budget,
        &TemplateRenderRequest {
            template,
            context,
            stage: ManifestBudgetStage::Render,
        },
    )
}

/// Borrow one template-render request with its evaluation stage.
struct TemplateRenderRequest<'a, T: Serialize + ?Sized> {
    /// Holds the untrusted template source to render.
    template: &'a str,
    /// Supplies the serializable Jinja context.
    context: &'a T,
    /// Identifies the fixed evaluation stage for accounting and diagnostics.
    stage: ManifestBudgetStage,
}

/// Render a template through `MiniJinja`'s streaming output and fuel facilities.
fn render_template_at<T: Serialize + ?Sized>(
    env: &Environment,
    budget: &ManifestBudget,
    request: &TemplateRenderRequest<'_, T>,
) -> Result<String, Error> {
    let imports = macro_imports(env);
    let has_macro_imports = imports.is_some();
    let source = imports.map_or_else(
        || request.template.to_owned(),
        |import_block| [import_block.as_str(), request.template].concat(),
    );
    budget
        .charge_source(source.len(), ManifestBudgetStage::Source)
        .map_err(|exhaustion| exhaustion.into_error(ErrorKind::WriteFailure))?;
    let fuel = budget
        .reserve_fuel(request.stage)
        .map_err(|exhaustion| exhaustion.into_error(ErrorKind::OutOfFuel))?;
    let mut bounded_env = env.clone();
    bounded_env.set_fuel(Some(fuel));
    telemetry::instrument_template_render(has_macro_imports, || {
        let parsed = bounded_env.template_from_str(&source)?;
        let mut writer = budget.capped_writer();
        match parsed.render_captured_to(request.context, &mut writer) {
            Ok(captured) => {
                if let Some((_, unused)) = captured.state().fuel_levels() {
                    budget.refund_unused_fuel(unused);
                }
                writer.into_string().map_err(|_| {
                    Error::new(
                        ErrorKind::BadSerialization,
                        "MiniJinja emitted non-UTF-8 output",
                    )
                })
            }
            Err(error) => writer.exhaustion().map_or_else(
                || {
                    // A native callback may report its own exhausted counter
                    // as `OutOfFuel`. Keep that typed exhaustion; only a bare
                    // engine failure describes the fuel stage.
                    if error.kind() == ErrorKind::OutOfFuel && !preserves_budget_exhaustion(&error)
                    {
                        Err(budget
                            .fuel_exhaustion(request.stage)
                            .into_error(ErrorKind::OutOfFuel))
                    } else {
                        Err(error)
                    }
                },
                |exhaustion| Err(exhaustion.into_error(ErrorKind::WriteFailure)),
            ),
        }
    })
}
