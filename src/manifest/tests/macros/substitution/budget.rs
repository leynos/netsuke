//! A8: resource budgets on every substituted path.
//!
//! Each test asserts the typed failure and its stage, not merely that an error
//! occurred, so a substituted environment cannot quietly change which counter
//! or boundary reports exhaustion. Recursion parity is asserted twice: against
//! the engine's frame limit, and against a fuel bound. `MiniJinja` 2.24.0's
//! default frame limit is 500 and the wrapper adds one frame per top-level
//! dispatch, not per recursive hop, so both bounds are preserved.

use anyhow::{Result as AnyResult, ensure};
use minijinja::ErrorKind;
use minijinja::value::Value;
use rstest::rstest;
use test_support::fluent::normalize_fluent_isolates;

use super::support::{RecordingObserver, install_ok, observer, spy, substitute};
use super::{Probe, counting_probe, definition, macro_document, prelude, render, strict_env};
use crate::ast::MacroDefinition;
use crate::manifest::ManifestBudgetLimits;
use crate::manifest::budget::{ManifestBudget, ManifestBudgetStage};
use crate::manifest::jinja_macros::{
    DoubleInstallation, ExpressionEvaluation, MacroDoubleError, evaluate_with_state,
    install_macro_doubles, register_manifest_macros_with_budget, render_template_with_budget,
};

/// Return the template source production charges for one definition.
fn template_source(definition: &MacroDefinition) -> String {
    format!(
        "{{% macro {} %}}{}{{% endmacro %}}",
        definition.signature, definition.body
    )
}

/// Build limits that leave room for fixture source.
fn limits_with_source(source_bytes: usize) -> ManifestBudgetLimits {
    ManifestBudgetLimits {
        source_bytes,
        ..ManifestBudgetLimits::default()
    }
}

/// Which dispatch path a fuel-exhaustion case exercises.
#[derive(Clone, Copy)]
enum FuelPath {
    /// The prelude-aware template render.
    Template,
    /// A compiled expression evaluated with retained state.
    Expression,
}

impl FuelPath {
    /// Return the localized stage label the failure should name.
    const fn stage(self) -> &'static str {
        match self {
            Self::Template => "during render",
            Self::Expression => "during when",
        }
    }

    /// Dispatch the wrapped call along this path.
    fn dispatch(
        self,
        env: &minijinja::Environment<'static>,
        budget: &ManifestBudget,
    ) -> Result<String, minijinja::Error> {
        match self {
            Self::Template => render_template_with_budget(env, "{{ greet('Ada') }}", &(), budget),
            Self::Expression => evaluate_with_state(
                env,
                budget,
                &ExpressionEvaluation {
                    expression: "greet('Ada')",
                    context: &Value::UNDEFINED,
                    stage: ManifestBudgetStage::When,
                },
            )
            .map(|value| value.to_string()),
        }
    }
}

/// One unit of fuel is exhausted on either path with the matching stage.
#[rstest]
fn fuel_exhaustion_is_typed_on_both_paths(
    observer: RecordingObserver,
    counting_probe: Probe,
) -> AnyResult<()> {
    let definitions = [definition("greet(name='World')", "Hello {{ name }}")];
    let installed = install_ok(
        &definitions,
        &[substitute("greet", "stub(who)", "Stand {{ who }}")],
        &observer,
        &counting_probe,
    )?;

    for path in [FuelPath::Template, FuelPath::Expression] {
        let budget = ManifestBudget::new(ManifestBudgetLimits {
            evaluation_fuel: 1,
            manifest_fuel: 1,
            ..ManifestBudgetLimits::default()
        })?;
        let error = path
            .dispatch(&installed.installed, &budget)
            .expect_err("one unit of fuel cannot complete the wrapped call");
        ensure!(
            error.kind() == ErrorKind::OutOfFuel,
            "{}: fuel exhaustion should keep its kind, got {:?}: {error}",
            path.stage(),
            error.kind()
        );
        ensure!(
            normalize_fluent_isolates(&error.to_string()).contains(path.stage()),
            "the failure should name {}: {error}",
            path.stage()
        );
    }
    Ok(())
}

/// The per-value output cap still reports its own boundary on both paths.
///
/// The installation shares the budget the expression path evaluates under, so
/// the global wrapper charges the same counter a production load would.
#[rstest]
fn output_caps_report_the_boundary_that_owns_them(
    observer: RecordingObserver,
    counting_probe: Probe,
) -> AnyResult<()> {
    let definitions = [definition("greet(name='World')", "Hello {{ name }}")];
    let limits = ManifestBudgetLimits {
        rendered_value_bytes: 8,
        ..ManifestBudgetLimits::default()
    };
    let mut env = strict_env();
    counting_probe.install(&mut env);
    let budget = ManifestBudget::new(limits)?;
    register_manifest_macros_with_budget(&macro_document(&definitions)?, &mut env, &budget)?;
    let doubles = [substitute("greet", "stub(who)", "{{ 'x' * 64 }}")];
    install_macro_doubles(
        &mut env,
        &DoubleInstallation {
            manifest_macros: &definitions,
            doubles: &doubles,
            observer: observer.observer(),
            budget: &budget,
        },
    )?;

    let render_error = render_template_with_budget(&env, "{{ greet('Ada') }}", &(), &budget)
        .expect_err("a 64-byte value exceeds the eight-byte cap");
    ensure!(
        render_error.kind() == ErrorKind::WriteFailure
            && normalize_fluent_isolates(&render_error.to_string()).contains("during render"),
        "the template path should report the render boundary: {render_error}"
    );

    let expression_error = evaluate_with_state(
        &env,
        &budget,
        &ExpressionEvaluation {
            expression: "greet('Ada')",
            context: &Value::UNDEFINED,
            stage: ManifestBudgetStage::When,
        },
    )
    .expect_err("a 64-byte value exceeds the eight-byte cap");
    ensure!(
        expression_error.kind() == ErrorKind::WriteFailure
            && normalize_fluent_isolates(&expression_error.to_string()).contains("during macro"),
        "the expression path should report the macro value cap: {expression_error}"
    );
    Ok(())
}

/// Source accounting accepts the exact rewritten prelude plus template.
#[rstest]
fn source_bytes_accept_the_exact_rewritten_prelude(
    observer: RecordingObserver,
    counting_probe: Probe,
) -> AnyResult<()> {
    let definitions = [definition("greet(name='World')", "Hello {{ name }}")];
    let installed = install_ok(
        &definitions,
        &[substitute("greet", "stub(who)", "Stand {{ who }}")],
        &observer,
        &counting_probe,
    )?;
    let template = "{{ greet('Ada') }}";
    let prelude_len = prelude(&installed.installed).map_or(0, |text| text.len());
    let exact = prelude_len + template.len();

    let exact_budget = ManifestBudget::new(limits_with_source(exact))?;
    let rendered = render_template_with_budget(&installed.installed, template, &(), &exact_budget)?;
    ensure!(
        rendered == "Stand Ada",
        "the exact source limit should render: {rendered:?}"
    );

    let short_budget = ManifestBudget::new(limits_with_source(exact.saturating_sub(1)))?;
    let error = render_template_with_budget(&installed.installed, template, &(), &short_budget)
        .expect_err("one byte below the prelude limit should fail");
    ensure!(
        error.kind() == ErrorKind::WriteFailure
            && normalize_fluent_isolates(&error.to_string()).contains("during source"),
        "the failure should report the source stage: {error}"
    );
    Ok(())
}

/// A fuel-bounded recursive macro fails the same way when spied.
#[rstest]
fn recursion_parity_under_a_fuel_bound(
    observer: RecordingObserver,
    counting_probe: Probe,
) -> AnyResult<()> {
    let definitions = [definition(
        "down(n)",
        "{% if n > 0 %}{{ n }}{{ down(n - 1) }}{% endif %}",
    )];
    let installed = install_ok(&definitions, &[spy("down")], &observer, &counting_probe)?;
    let template = "{{ down(50) }}";
    let limits = ManifestBudgetLimits {
        evaluation_fuel: 100,
        manifest_fuel: 100,
        ..ManifestBudgetLimits::default()
    };

    let baseline_error = render_template_with_budget(
        &installed.baseline,
        template,
        &(),
        &ManifestBudget::new(limits)?,
    )
    .expect_err("the unwrapped recursion should exhaust 100 units of fuel");
    let spied_error = render_template_with_budget(
        &installed.installed,
        template,
        &(),
        &ManifestBudget::new(limits)?,
    )
    .expect_err("the spied recursion should exhaust 100 units of fuel");
    ensure!(
        baseline_error.kind() == spied_error.kind(),
        "recursion parity lost: baseline {:?}, spied {:?}",
        baseline_error.kind(),
        spied_error.kind()
    );
    ensure!(
        spied_error.kind() == ErrorKind::OutOfFuel,
        "the fuel bound should stop the recursion, got {:?}: {spied_error}",
        spied_error.kind()
    );
    Ok(())
}

/// A self-recursive macro reaches the engine frame limit when spied too.
#[rstest]
fn recursion_limit_parity(observer: RecordingObserver, counting_probe: Probe) -> AnyResult<()> {
    let definitions = [definition(
        "countdown(n)",
        "{% if n > 0 %}{{ n }}{{ countdown(n - 1) }}{% endif %}",
    )];
    let installed = install_ok(
        &definitions,
        &[spy("countdown")],
        &observer,
        &counting_probe,
    )?;
    let template = "{{ countdown(1000) }}";
    let baseline_error = render(&installed.baseline, template)
        .expect_err("the unwrapped recursion should reach the engine frame limit");
    let spied_error = render(&installed.installed, template)
        .expect_err("the spied recursion should reach the engine frame limit");

    ensure!(
        baseline_error.kind() == spied_error.kind(),
        "recursion parity lost: baseline {:?}, spied {:?}",
        baseline_error.kind(),
        spied_error.kind()
    );
    ensure!(
        spied_error.kind() == ErrorKind::InvalidOperation
            && spied_error.to_string().contains("recursion limit exceeded"),
        "the frame limit should stop the recursion, got {:?}: {spied_error}",
        spied_error.kind()
    );
    Ok(())
}

/// A failed installation keeps the source charges it already made.
#[rstest]
fn a_failed_installation_charges_the_generated_source() -> AnyResult<()> {
    let definitions = [definition("alpha()", "A"), definition("beta()", "B")];
    let doubles = [
        substitute("alpha", "stand_a()", "SA"),
        substitute("beta", "stand_b()", "{% if %}"),
    ];
    let stand_in_sources = [
        "{% macro stand_a() %}SA{% endmacro %}",
        "{% macro stand_b() %}{% if %}{% endmacro %}",
    ];
    let consumed = definitions
        .iter()
        .map(template_source)
        .chain(stand_in_sources.iter().map(|source| (*source).to_owned()))
        .map(|source| source.len())
        .sum::<usize>();
    let observer = RecordingObserver::new();

    for (limit, should_exhaust) in [(consumed, false), (consumed.saturating_sub(1), true)] {
        let mut env = strict_env();
        let budget = ManifestBudget::new(limits_with_source(limit))?;
        register_manifest_macros_with_budget(&macro_document(&definitions)?, &mut env, &budget)?;
        let error = install_macro_doubles(
            &mut env,
            &DoubleInstallation {
                manifest_macros: &definitions,
                doubles: &doubles,
                observer: observer.observer(),
                budget: &budget,
            },
        )
        .expect_err("the second stand-in should fail to compile");
        let MacroDoubleError::StandInCompile { detail, .. } = &error else {
            anyhow::bail!("expected a stand-in compile failure, got {error}");
        };
        ensure!(
            detail.contains("resource budget exhausted") == should_exhaust,
            "limit {limit}: expected exhaustion {should_exhaust}, got {detail}"
        );
    }
    Ok(())
}
