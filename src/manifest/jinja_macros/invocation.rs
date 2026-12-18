//! Safe invocation helpers for manifest-defined Jinja macros.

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
    let fuel = request
        .budget
        .reserve_fuel(ManifestBudgetStage::Macro)
        .map_err(|exhaustion| exhaustion.into_error(ErrorKind::OutOfFuel))?;
    let mut bounded_env = state.env().clone();
    bounded_env.set_fuel(Some(fuel));
    let (captured, macro_value) = capture_macro(
        &bounded_env,
        request.reference.template_name,
        request.reference.macro_name,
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

/// Confirm that a compiled template exports the requested macro.
pub(super) fn validate_macro(
    env: &Environment,
    template_name: &str,
    macro_name: &str,
) -> anyhow::Result<()> {
    capture_macro(env, template_name, macro_name)?;
    Ok(())
}

/// Load a template and capture its rendered state for a named macro.
///
/// # Errors
///
/// Returns an error when the template cannot be loaded or rendered, or when
/// the named macro is not exported by the template.
pub(super) fn capture_macro<'source>(
    env: &'source Environment<'source>,
    template_name: &str,
    macro_name: &str,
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
    let captured = template.render_captured(()).map_err(|error| {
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
mod tests {
    //! Snapshots for localized macro-invocation failures.

    use super::{ManifestBudget, make_macro_fn, validate_macro};
    use crate::manifest::ManifestBudgetLimits;
    use minijinja::{Environment, ErrorKind, UndefinedBehavior};
    use rstest::rstest;
    use test_support::{EnLocalizer, en_localizer, fluent::normalize_fluent_isolates};

    #[rstest]
    fn missing_template_diagnostic_snapshot(en_localizer: EnLocalizer) {
        let _en = en_localizer;
        let env = Environment::new();
        let error = validate_macro(&env, "missing-template", "missing_macro")
            .expect_err("missing template should fail validation");

        insta::assert_snapshot!(error.to_string(), @"template not found: Failed to load macro template.");
    }

    #[rstest]
    fn initialization_diagnostic_snapshot(en_localizer: EnLocalizer) {
        let _en = en_localizer;
        let mut env = Environment::new();
        env.set_undefined_behavior(UndefinedBehavior::Strict);
        env.add_template("invalid-template", "{{ missing }}")
            .expect("invalid fixture template should compile");
        let error = validate_macro(&env, "invalid-template", "missing_macro")
            .expect_err("template initialization should fail validation");

        insta::assert_snapshot!(error.to_string(), @"undefined value: Failed to initialize macro environment.");
    }

    #[rstest]
    fn missing_macro_diagnostic_snapshot(en_localizer: EnLocalizer) {
        let _en = en_localizer;
        let mut env = Environment::new();
        env.add_template(
            "macro-template",
            "{% macro present() %}present{% endmacro %}",
        )
        .expect("macro fixture template should compile");
        let error = validate_macro(&env, "macro-template", "missing_macro")
            .expect_err("missing macro should fail validation");

        insta::assert_snapshot!(
            normalize_fluent_isolates(&error.to_string()),
            @"invalid operation: Macro missing_macro is missing."
        );
    }

    /// Render a greet macro expression using the test-only fallback setup.
    fn render_compiled_greet_expression(template: &str, source: &str) -> String {
        let mut env = Environment::new();
        if let Err(error) = env.add_template("macro-template", template) {
            panic!("macro fixture template should compile: {error}");
        }
        env.add_function(
            "greet",
            make_macro_fn(
                "macro-template".to_owned(),
                "greet".to_owned(),
                ManifestBudget::default(),
            ),
        );

        let expression = match env.compile_expression(source) {
            Ok(expression) => expression,
            Err(error) => panic!("macro expression should compile: {error}"),
        };
        match expression.eval(()) {
            Ok(rendered) => rendered.to_string(),
            Err(error) => panic!("compiled expression should invoke the macro fallback: {error}"),
        }
    }

    #[test]
    fn compiled_expression_invokes_macro_fallback() {
        let rendered = render_compiled_greet_expression(
            "{% macro greet(name) %}Hello {{ name }}{% endmacro %}",
            "greet('Ada')",
        );

        assert_eq!(rendered, "Hello Ada");
    }

    /// Keyword arguments must survive [`collect_kwargs`] and override the
    /// macro's default. Caller blocks are deliberately not covered here:
    /// compiled expressions support neither imports nor caller-block context,
    /// so that path is exercised through `render_template` in
    /// `crate::manifest::tests::macros::register_macro_handles_arguments`.
    #[test]
    fn compiled_expression_passes_keyword_arguments_over_defaults() {
        let rendered = render_compiled_greet_expression(
            "{% macro greet(name='World') %}Hello {{ name }}{% endmacro %}",
            "greet(name='Ada')",
        );

        assert_eq!(
            rendered, "Hello Ada",
            "keyword argument should override the default"
        );
    }

    #[rstest]
    fn compiled_expression_reports_missing_fallback_template(en_localizer: EnLocalizer) {
        let _en = en_localizer;
        let mut env = Environment::new();
        env.add_function(
            "missing_macro",
            make_macro_fn(
                "missing-template".to_owned(),
                "missing_macro".to_owned(),
                ManifestBudget::default(),
            ),
        );

        let expression = env
            .compile_expression("missing_macro()")
            .expect("macro expression should compile");
        let error = expression
            .eval(())
            .expect_err("fallback invocation should reject a missing template");

        assert_eq!(error.kind(), ErrorKind::TemplateNotFound);
        assert_eq!(
            normalize_fluent_isolates(&error.to_string()),
            "template not found: Failed to load macro template. (in <expression>:1)"
        );
    }

    #[rstest]
    fn compiled_expression_maps_macro_initialization_fuel_exhaustion(en_localizer: EnLocalizer) {
        let _en = en_localizer;
        let mut env = Environment::new();
        env.add_template(
            "macro-template",
            "{% for _ in range(2) %}{% endfor %}{% macro greet() %}hi{% endmacro %}",
        )
        .expect("macro fixture template should compile");
        let budget = ManifestBudget::new(ManifestBudgetLimits {
            evaluation_fuel: 1,
            manifest_fuel: 1,
            ..ManifestBudgetLimits::default()
        })
        .expect("positive test limits should construct a budget");
        env.add_function(
            "greet",
            make_macro_fn("macro-template".to_owned(), "greet".to_owned(), budget),
        );

        let expression = env
            .compile_expression("greet()")
            .expect("macro expression should compile");
        let error = expression
            .eval(())
            .expect_err("macro initialization should exhaust the manifest fuel budget");

        assert_eq!(error.kind(), ErrorKind::OutOfFuel);
        assert!(error.to_string().contains("resource budget exhausted"));
    }

    proptest::proptest! {
        /// Generated argument values must reach the macro output unchanged:
        /// the positional argument binds the first parameter and the keyword
        /// argument overrides the second parameter's default. Values are
        /// identifier-like ASCII so the Jinja source built from them cannot
        /// contain quoting or escape sequences.
        #[test]
        fn compiled_expression_forwards_generated_arguments(
            positional in "[a-z][a-z0-9_]{0,11}",
            keyword in "[a-z][a-z0-9_]{0,11}",
        ) {
            let mut env = Environment::new();
            env.add_template(
                "macro-template",
                "{% macro pair(first='left', second='right') %}{{ first }}:{{ second }}{% endmacro %}",
            )
            .expect("macro fixture template should compile");
            env.add_function(
                "pair",
                make_macro_fn(
                    "macro-template".to_owned(),
                    "pair".to_owned(),
                    ManifestBudget::default(),
                ),
            );

            let source = format!("pair('{positional}', second='{keyword}')");
            let expression = env
                .compile_expression(&source)
                .expect("macro expression should compile");
            let rendered = expression
                .eval(())
                .expect("compiled expression should forward generated arguments")
                .to_string();

            proptest::prop_assert_eq!(rendered, format!("{positional}:{keyword}"));
        }
    }
}
