//! A7: installation atomicity, spy capture lifetime, and rejection rules.

use anyhow::{Result as AnyResult, ensure};
use minijinja::value::Value;
use rstest::rstest;

use super::support::{
    Expectation, RecordingObserver, check_observed, install_ok, observed, observer, prepare, run,
    spy, substitute,
};
use super::{Probe, counting_probe, definition, prelude};
use crate::manifest::jinja_macros::{DoubleInstallation, MacroDoubleError, install_macro_doubles};

/// A captured spy target stays valid across three renders.
#[rstest]
fn spy_capture_survives_the_capture_scope_and_three_renders(
    observer: RecordingObserver,
    counting_probe: Probe,
) -> AnyResult<()> {
    let definitions = [
        definition("greet(name='World')", "Hello {{ name }}"),
        definition("decorate(prefix)", "{{ prefix }}{{ caller() }}"),
    ];
    let installed = install_ok(
        &definitions,
        &[spy("greet"), spy("decorate")],
        &observer,
        &counting_probe,
    )?;

    for _round in 0..3 {
        check_observed(
            &run(
                &installed.installed,
                &observer,
                &counting_probe,
                "{{ greet('Ada') }}{% call decorate('Hi ') %}W{% endcall %}",
            ),
            &Expectation::renders("Hello AdaHi W").observing(vec![
                observed("greet", vec![Value::from("Ada")], false),
                observed("decorate", vec![Value::from("Hi ")], true),
            ]),
        )?;
        observer.reset();
    }
    Ok(())
}

/// Every record of a duplicated name is rebound in place, so an earlier caller
/// still reaches the earlier record's original.
#[rstest]
fn duplicate_records_are_rebound_where_they_stand(
    observer: RecordingObserver,
    counting_probe: Probe,
) -> AnyResult<()> {
    let definitions = [
        definition("dup()", "first"),
        definition("caller()", "{{ dup() }}"),
        definition("dup()", "second"),
    ];
    let installed = install_ok(&definitions, &[spy("dup")], &observer, &counting_probe)?;

    check_observed(
        &run(
            &installed.installed,
            &observer,
            &counting_probe,
            "{{ caller() }}",
        ),
        &Expectation::renders("first").observing(vec![observed("dup", vec![], false)]),
    )?;
    observer.reset();
    check_observed(
        &run(
            &installed.installed,
            &observer,
            &counting_probe,
            "{{ dup() }}",
        ),
        &Expectation::renders("second").observing(vec![observed("dup", vec![], false)]),
    )?;
    Ok(())
}

/// Return every global name in `env`, sorted.
fn global_names(env: &minijinja::Environment<'static>) -> Vec<String> {
    let mut names: Vec<String> = env
        .globals()
        .map(|(name, _value)| name.to_owned())
        .collect();
    names.sort();
    names
}

/// Return every template name in `env`, sorted.
fn template_names(env: &minijinja::Environment<'static>) -> Vec<String> {
    let mut names: Vec<String> = env
        .templates()
        .map(|(name, _template)| name.to_owned())
        .collect();
    names.sort();
    names
}

/// A failing second stand-in leaves the prelude, globals, and templates alone.
#[rstest]
fn a_failing_stand_in_leaves_the_environment_unchanged(
    observer: RecordingObserver,
    counting_probe: Probe,
) -> AnyResult<()> {
    let definitions = [definition("alpha()", "A"), definition("beta()", "B")];
    let doubles = [
        substitute("alpha", "stand_a()", "SA"),
        substitute("beta", "stand_b()", "{% if %}"),
    ];
    let (mut env, budget) = prepare(&definitions, &counting_probe)?;
    let before_prelude = prelude(&env);
    let before_globals = global_names(&env);
    let before_templates = template_names(&env);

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
    ensure!(
        matches!(&error, MacroDoubleError::StandInCompile { name, .. } if name == "beta"),
        "the error should name beta, got {error}"
    );
    ensure!(
        prelude(&env) == before_prelude,
        "a failed installation must not rewrite the prelude"
    );
    ensure!(
        global_names(&env) == before_globals,
        "a failed installation must not add globals"
    );
    ensure!(
        template_names(&env) == before_templates,
        "a failed installation must not add templates"
    );
    Ok(())
}

/// A declared parameter may share the public macro's name without a call.
#[rstest]
fn a_stand_in_parameter_may_share_the_public_name() -> AnyResult<()> {
    check_substitute_render(SubstituteCase {
        signature: "stub(greet)",
        body: "{{ greet }}",
        template: "{{ greet('Ada') }}",
        expected: "Ada",
        arguments: vec![Value::from("Ada")],
    })
}

/// A trailing comma declares the same single parameter as no comma does.
#[rstest]
#[case::without_comma("stub(greet)")]
#[case::with_comma("stub(greet,)")]
fn a_trailing_comma_is_an_equivalent_stand_in(#[case] signature: &'static str) -> AnyResult<()> {
    check_substitute_render(SubstituteCase {
        signature,
        body: "{{ greet }}",
        template: "{{ greet('Ada') }}",
        expected: "Ada",
        arguments: vec![Value::from("Ada")],
    })
}

/// A default may reference a later parameter, which the engine assigns first.
#[rstest]
fn a_default_may_reference_a_later_parameter() -> AnyResult<()> {
    check_substitute_render(SubstituteCase {
        signature: "stub(x=greet, greet='Ada')",
        body: "{{ x }}",
        template: "{{ greet() }}",
        expected: "Ada",
        arguments: vec![Value::UNDEFINED, Value::UNDEFINED],
    })
}

/// One substitute render case: the stand-in, its call, and the outcome.
struct SubstituteCase<'a> {
    /// Stand-in signature.
    signature: &'a str,
    /// Stand-in body.
    body: &'a str,
    /// Template that calls the public macro.
    template: &'a str,
    /// Expected rendered text.
    expected: &'a str,
    /// Arguments the wrapper records in its journal entry.
    arguments: Vec<Value>,
}

/// Install one substitute for `greet` and assert one observed render.
fn check_substitute_render(case: SubstituteCase<'_>) -> AnyResult<()> {
    let observer = RecordingObserver::new();
    let counting_probe = Probe::default();
    let definitions = [definition("greet(name)", "Hello {{ name }}")];
    let installed = install_ok(
        &definitions,
        &[substitute("greet", case.signature, case.body)],
        &observer,
        &counting_probe,
    )?;
    check_observed(
        &run(
            &installed.installed,
            &observer,
            &counting_probe,
            case.template,
        ),
        &Expectation::renders(case.expected).observing(vec![observed(
            "greet",
            case.arguments,
            false,
        )]),
    )?;
    Ok(())
}

/// An installation in one clone leaves a sibling clone untouched.
#[rstest]
fn installation_is_isolated_from_a_sibling_clone(
    observer: RecordingObserver,
    counting_probe: Probe,
) -> AnyResult<()> {
    let definitions = [definition("greet(name='World')", "Hello {{ name }}")];
    let (mut env, budget) = prepare(&definitions, &counting_probe)?;
    let sibling = env.clone();
    install_macro_doubles(
        &mut env,
        &DoubleInstallation {
            manifest_macros: &definitions,
            doubles: &[substitute("greet", "stub(who)", "Stand {{ who }}")],
            observer: observer.observer(),
            budget: &budget,
        },
    )?;

    check_observed(
        &run(&sibling, &observer, &counting_probe, "{{ greet('Ada') }}"),
        &Expectation::renders("Hello Ada").observing(vec![]),
    )?;
    check_observed(
        &run(&env, &observer, &counting_probe, "{{ greet('Ada') }}"),
        &Expectation::renders("Stand Ada").observing(vec![observed(
            "greet",
            vec![Value::from("Ada")],
            false,
        )]),
    )?;
    Ok(())
}

/// A clone taken after installation shares the installed observer.
#[rstest]
fn a_clone_after_installation_shares_the_observer(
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
    let shared = installed.installed.clone();

    check_observed(
        &run(&shared, &observer, &counting_probe, "{{ greet('Ada') }}"),
        &Expectation::renders("Stand Ada").observing(vec![observed(
            "greet",
            vec![Value::from("Ada")],
            false,
        )]),
    )?;
    Ok(())
}
