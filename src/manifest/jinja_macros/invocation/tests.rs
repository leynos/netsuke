//! Tests the macro initialization and invocation helpers in the parent module,
//! `invocation/mod.rs`.
//!
//! Localized snapshots cover the missing-template, initialization and
//! missing-macro diagnostics. Compiled-expression tests cover the fallback
//! invocation and how it forwards positional and keyword arguments. Budget tests
//! cover fuel exhaustion during initialization, the per-value and aggregate
//! limits on initialization output, and that initialization restores the
//! environment's own fuel setting.

use super::{ManifestBudget, initialize_macro_within_budget, make_macro_fn};
use crate::manifest::ManifestBudgetLimits;
use minijinja::{Environment, ErrorKind, UndefinedBehavior};
use rstest::rstest;
use test_support::{EnLocalizer, en_localizer, fluent::normalize_fluent_isolates};

#[rstest]
fn missing_template_diagnostic_snapshot(en_localizer: EnLocalizer) {
    let _en = en_localizer;
    let mut env = Environment::new();
    let error = initialize_macro_within_budget(
        &mut env,
        "missing-template",
        "missing_macro",
        &ManifestBudget::default(),
    )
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
    let error = initialize_macro_within_budget(
        &mut env,
        "invalid-template",
        "missing_macro",
        &ManifestBudget::default(),
    )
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
    let error = initialize_macro_within_budget(
        &mut env,
        "macro-template",
        "missing_macro",
        &ManifestBudget::default(),
    )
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

/// Initialization output is rejected by the byte allowances even when the
/// fuel needed to produce it is negligible.
#[rstest]
#[case::per_value(16, 1_024, "during macro")]
#[case::aggregate(1_024, 16, "during byte_aggregate")]
fn initialization_output_is_bounded_by_the_manifest_budget(
    en_localizer: EnLocalizer,
    #[case] rendered_value_bytes: usize,
    #[case] rendered_manifest_bytes: usize,
    #[case] stage: &str,
) {
    let _en = en_localizer;
    let mut env = Environment::new();
    env.add_template(
        "loud-template",
        "{{ 'x' * 64 }}{% macro greet() %}hi{% endmacro %}",
    )
    .expect("macro fixture template should compile");
    let budget = ManifestBudget::new(ManifestBudgetLimits {
        evaluation_fuel: 16,
        manifest_fuel: 16,
        rendered_value_bytes,
        rendered_manifest_bytes,
        ..ManifestBudgetLimits::default()
    })
    .expect("positive test limits should construct a budget");

    let error = initialize_macro_within_budget(&mut env, "loud-template", "greet", &budget)
        .expect_err("initialization output should exceed the byte allowance");

    let detail = normalize_fluent_isolates(&format!("{error:#}"));
    assert!(
        detail.contains("resource budget exhausted") && !detail.contains("xxxxxxxx"),
        "expected a redacted budget refusal: {detail}"
    );
    assert!(detail.contains(stage), "expected {stage}: {detail}");
}

/// Initialization borrows the caller's environment, so the reserved fuel must
/// not outlive it: a leftover limit would starve every later evaluation.
#[rstest]
#[case::success_unlimited("greet", None)]
#[case::success_limited("greet", Some(7))]
#[case::failure_unlimited("absent", None)]
#[case::failure_limited("absent", Some(7))]
fn initialization_restores_the_environment_fuel(
    #[case] macro_name: &str,
    #[case] configured: Option<u64>,
) {
    let mut env = Environment::new();
    env.add_template("macro-template", "{% macro greet() %}hi{% endmacro %}")
        .expect("macro fixture template should compile");
    env.set_fuel(configured);

    let outcome = initialize_macro_within_budget(
        &mut env,
        "macro-template",
        macro_name,
        &ManifestBudget::default(),
    );

    assert_eq!(
        outcome.is_ok(),
        macro_name == "greet",
        "the case must take the path it names: {outcome:?}"
    );
    assert_eq!(
        env.fuel(),
        configured,
        "initialization must restore the configured fuel"
    );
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
