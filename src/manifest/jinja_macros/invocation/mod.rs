//! Safe invocation helpers for manifest-defined Jinja macros.
//!
//! This module resolves a macro and evaluates it. It delegates the rest: `call`
//! passes the arguments to `MiniJinja`, `order_hint` explains a call block that
//! reached the expression fallback, `telemetry` times and counts each call, and
//! [`crate::manifest::budget::adapter`] keeps a budget refusal intact when the
//! error is given more context.

use super::call::call_macro_value;
use super::order_hint::annotate_call_block_fallback;
use super::telemetry;
use crate::localization::{self, keys};
use crate::manifest::budget::adapter::{BudgetErrorExt, preserves_budget_exhaustion};
use crate::manifest::budget::{ManifestBudget, ManifestBudgetStage};
use minijinja::{
    AutoEscape, Captured, Environment, Error, ErrorKind, State,
    value::{Kwargs, Rest, Value},
};

/// Template and macro names resolved for one invocation.
#[derive(Clone, Copy)]
struct MacroReference<'a> {
    /// Template that defines the macro.
    template_name: &'a str,
    /// Macro exported by that template.
    macro_name: &'a str,
}

/// Build the global-function fallback used by compiled Jinja expressions.
///
/// Template rendering imports manifest macros into the active template state,
/// which is the path that supports Jinja call blocks. Compiled expressions do
/// not support imports, so this fallback creates a short-lived captured state
/// for each expression call instead of extending its lifetime unsafely.
///
/// Evaluation stays in [`invoke_macro`]; the callback only composes it with the
/// instrumentation boundary in [`telemetry`], so the query itself carries no
/// timing or metric concerns.
pub(super) fn make_macro_fn(
    template_name: String,
    macro_name: String,
    budget: ManifestBudget,
) -> impl Fn(&State, Rest<Value>, Kwargs) -> Result<Value, Error> {
    telemetry::describe_macro_metrics();
    move |state, Rest(args), macro_kwargs| {
        let reference = MacroReference {
            template_name: &template_name,
            macro_name: &macro_name,
        };
        telemetry::instrument_macro_invocation(|| {
            invoke_macro(
                state,
                &MacroInvocation {
                    args: args.as_slice(),
                    macro_kwargs: &macro_kwargs,
                    reference,
                    budget: &budget,
                },
            )
            .map_err(|error| annotate_call_block_fallback(error, &macro_kwargs))
        })
    }
}

/// Invoke a resolved macro reference against state, forwarding args and kwargs.
///
/// # Errors
///
/// Returns an error when the macro cannot be captured, keyword arguments
/// cannot be collected, or the rendered macro output cannot be produced.
fn invoke_macro(state: &State, request: &MacroInvocation<'_>) -> Result<Value, Error> {
    let bounded_env = macro_environment(state.env(), request.budget)?;
    let (captured, macro_value) = capture_macro(
        &bounded_env,
        request.reference.template_name,
        request.reference.macro_name,
        // Registration already bounded this output; nothing reads it here.
        std::io::sink(),
    )
    .map_err(|error| map_macro_fuel_exhaustion(error, request.budget))?;
    let maybe_kwargs = collect_kwargs(request.macro_kwargs)?;
    let rendered_value =
        call_macro_value(captured.state(), &macro_value, request.args, maybe_kwargs)
            .map_err(|error| map_macro_fuel_exhaustion(error, request.budget))?;
    if let Some((_, unused)) = captured.state().fuel_levels() {
        request.budget.refund_unused_fuel(unused);
    }
    let rendered: String = rendered_value.into();
    request
        .budget
        .charge_macro_output(rendered.len())
        .map_err(|exhaustion| exhaustion.into_error(ErrorKind::WriteFailure))?;
    Ok(if matches!(state.auto_escape(), AutoEscape::None) {
        Value::from(rendered)
    } else {
        Value::from_safe_string(rendered)
    })
}

/// Translate engine fuel exhaustion into the manifest budget diagnostic.
///
/// A macro body may call a native callback that reports its own exhausted
/// counter as `OutOfFuel`. That error already carries typed exhaustion, so
/// replacing it here would misreport the stage and counter.
fn map_macro_fuel_exhaustion(error: Error, budget: &ManifestBudget) -> Error {
    if error.kind() == ErrorKind::OutOfFuel && !preserves_budget_exhaustion(&error) {
        budget
            .fuel_exhaustion(ManifestBudgetStage::Macro)
            .into_error(ErrorKind::OutOfFuel)
    } else {
        error
    }
}

/// Borrow the complete input required for one macro callback invocation.
struct MacroInvocation<'a> {
    /// Holds positional macro arguments.
    args: &'a [Value],
    /// Holds keyword macro arguments.
    macro_kwargs: &'a Kwargs,
    /// Identifies the resolved macro.
    reference: MacroReference<'a>,
    /// Shares manifest-local accounting with the evaluation caller.
    budget: &'a ManifestBudget,
}

/// Reserve one macro evaluation without changing the caller's environment.
///
/// # Errors
///
/// Reject the evaluation when the shared manifest fuel is exhausted.
fn macro_environment<'a>(
    env: &Environment<'a>,
    budget: &ManifestBudget,
) -> Result<Environment<'a>, Error> {
    let fuel = budget
        .reserve_fuel(ManifestBudgetStage::Macro)
        .map_err(|exhaustion| exhaustion.into_error(ErrorKind::OutOfFuel))?;
    let mut bounded = env.clone();
    bounded.set_fuel(Some(fuel));
    Ok(bounded)
}

/// Initialize a macro template within budget and return its exported macro.
///
/// Initialization output is discarded, but still passes through the bounded
/// writer so that it is never buffered without limit.
///
/// # Errors
///
/// Propagate initialization, fuel, output-budget and missing export failures.
pub(super) fn validate_macro(
    env: &Environment,
    template_name: &str,
    macro_name: &str,
    budget: &ManifestBudget,
) -> Result<Value, Error> {
    let bounded = macro_environment(env, budget)?;
    let mut writer = budget.capped_writer_at(ManifestBudgetStage::Macro);
    let (captured, value) = capture_macro(&bounded, template_name, macro_name, &mut writer)
        .map_err(|error| {
            writer.exhaustion().map_or_else(
                || map_macro_fuel_exhaustion(error, budget),
                |exhaustion| exhaustion.into_error(ErrorKind::WriteFailure),
            )
        })?;
    if let Some((_, unused)) = captured.state().fuel_levels() {
        budget.refund_unused_fuel(unused);
    }
    Ok(value)
}

/// Load a template and capture its state for a named macro, streaming any
/// top-level output to `output`.
///
/// # Errors
///
/// Returns an error when the template cannot be loaded or rendered, or when
/// the named macro is not exported by the template.
fn capture_macro<'source>(
    env: &'source Environment<'source>,
    template_name: &str,
    macro_name: &str,
    output: impl std::io::Write,
) -> Result<(Captured<'source>, Value), Error> {
    let template = env.get_template(template_name).map_err(|error| {
        Error::new(
            error.kind(),
            localization::message(keys::MANIFEST_MACRO_TEMPLATE_LOAD_FAILED)
                .with_arg("template", template_name)
                .to_string(),
        )
        .with_source(error)
    })?;
    let captured = template.render_captured_to((), output).map_err(|error| {
        Error::new(
            error.kind(),
            localization::message(keys::MANIFEST_MACRO_INIT_FAILED)
                .with_arg("macro", macro_name)
                .to_string(),
        )
        .with_source(error)
    })?;
    let value = captured.state().lookup(macro_name).ok_or_else(|| {
        Error::new(
            ErrorKind::InvalidOperation,
            localization::message(keys::MANIFEST_MACRO_MISSING)
                .with_arg("name", macro_name)
                .to_string(),
        )
    })?;
    Ok((captured, value))
}

/// Collect keyword arguments into a fresh `Kwargs`, or `None` when empty.
///
/// # Errors
///
/// Returns an error when a keyword value cannot be extracted.
fn collect_kwargs(macro_kwargs: &Kwargs) -> Result<Option<Kwargs>, Error> {
    let mut entries = Vec::new();
    for key in macro_kwargs.args() {
        entries.push((key.to_owned(), macro_kwargs.peek::<Value>(key)?));
    }
    Ok((!entries.is_empty()).then(|| entries.into_iter().collect()))
}

#[cfg(test)]
mod tests;
