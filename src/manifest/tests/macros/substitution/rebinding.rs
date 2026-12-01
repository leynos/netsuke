//! A4: the real rebinding mechanism and the negative controls.
//!
//! Every row compares rendered text, the observation journal, and probe counts
//! together, so a bypassed wrapper cannot pass on output alone. NC1 and NC2 are
//! the two defective designs the spike rejected; NC3 bounds recursion.

use anyhow::{Result as AnyResult, ensure};
use minijinja::ErrorKind;
use minijinja::value::Value;
use rstest::rstest;

use super::support::{
    Expectation, Outcome, RecordingObserver, check_observed, install_error, install_ok, observed,
    observer, prepare, run, spy, substitute,
};
use super::{Probe, counting_probe, definition};
use crate::ast::MacroDefinition;
use crate::manifest::jinja_macros::{
    DoubleInstallation, MacroDouble, MacroDoubleError, install_bare_stand_in, install_globals_only,
    install_self_calling_loop,
};

/// Two fixture macros with probe-guarded bodies.
fn fixture_definitions() -> Vec<MacroDefinition> {
    vec![
        definition(
            "greet(name='World')",
            "{% do probe('original_greet') %}Hello {{ name }}",
        ),
        definition(
            "decorate(prefix)",
            "{% do probe('original_decorate') %}{{ prefix }}{{ caller() }}",
        ),
    ]
}

/// The stand-in used by the substitution rows.
fn greet_stand_in() -> MacroDouble {
    substitute(
        "greet",
        "stub(who='World')",
        "{% do probe('stand_in_greet') %}Stand {{ who }}",
    )
}

/// The mechanism's own expectation for `{{ greet('Ada') }}`.
fn substitute_expectation() -> Expectation {
    Expectation::renders("Stand Ada")
        .observing(vec![observed("greet", vec![Value::from("Ada")], false)])
        .probing(&[("stand_in_greet", 1), ("original_greet", 0)])
}

/// The real mechanism renders the stand-in and journals exactly one call.
#[rstest]
fn substitute_wrapper_observes_and_replaces(
    observer: RecordingObserver,
    counting_probe: Probe,
) -> AnyResult<()> {
    let definitions = fixture_definitions();
    let installed = install_ok(
        &definitions,
        &[greet_stand_in()],
        &observer,
        &counting_probe,
    )?;

    let outcome = run(
        &installed.installed,
        &observer,
        &counting_probe,
        "{{ greet('Ada') }}",
    );
    check_observed(&outcome, &substitute_expectation())?;
    Ok(())
}

/// The expression path observes the same call as the template path.
#[rstest]
fn substitute_wrapper_observes_on_the_expression_path(
    observer: RecordingObserver,
    counting_probe: Probe,
) -> AnyResult<()> {
    let definitions = fixture_definitions();
    let installed = install_ok(
        &definitions,
        &[greet_stand_in()],
        &observer,
        &counting_probe,
    )?;
    let rendered = installed
        .installed
        .compile_expression("greet('Ada')")?
        .eval(())?
        .to_string();
    let outcome = Outcome {
        rendered: Ok(rendered),
        observations: observer.observations(),
        probes: counting_probe.calls(),
    };

    check_observed(&outcome, &substitute_expectation())?;
    Ok(())
}

/// A spy passes the call through to the original and journals it.
#[rstest]
fn spy_wrapper_passes_through_and_observes(
    observer: RecordingObserver,
    counting_probe: Probe,
) -> AnyResult<()> {
    let definitions = fixture_definitions();
    let installed = install_ok(&definitions, &[spy("greet")], &observer, &counting_probe)?;

    let outcome = run(
        &installed.installed,
        &observer,
        &counting_probe,
        "{{ greet('Ada') }}",
    );
    check_observed(
        &outcome,
        &Expectation::renders("Hello Ada")
            .observing(vec![observed("greet", vec![Value::from("Ada")], false)])
            .probing(&[("original_greet", 1), ("stand_in_greet", 0)]),
    )?;
    Ok(())
}

/// A spied call block reaches the original and is reported.
#[rstest]
fn spy_wrapper_forwards_a_call_block(
    observer: RecordingObserver,
    counting_probe: Probe,
) -> AnyResult<()> {
    let definitions = fixture_definitions();
    let installed = install_ok(&definitions, &[spy("decorate")], &observer, &counting_probe)?;

    let outcome = run(
        &installed.installed,
        &observer,
        &counting_probe,
        "{% call decorate('Hi ') %}World{% endcall %}",
    );
    check_observed(
        &outcome,
        &Expectation::renders("Hi World")
            .observing(vec![observed("decorate", vec![Value::from("Hi ")], true)])
            .probing(&[("original_decorate", 1)]),
    )?;
    Ok(())
}

/// NC1 replaces only the global, so the template path renders the original
/// with no observation.
#[rstest]
fn nc1_global_replacement_is_rejected_by_the_verdict(
    observer: RecordingObserver,
    counting_probe: Probe,
) -> AnyResult<()> {
    let definitions = fixture_definitions();
    let (mut env, budget) = prepare(&definitions, &counting_probe)?;
    install_globals_only(
        &mut env,
        &DoubleInstallation {
            manifest_macros: &definitions,
            doubles: &[greet_stand_in()],
            observer: observer.observer(),
            budget: &budget,
        },
    )?;

    let outcome = run(&env, &observer, &counting_probe, "{{ greet('Ada') }}");
    check_observed(
        &outcome,
        &Expectation::renders("Hello Ada")
            .observing(vec![])
            .probing(&[("original_greet", 1), ("stand_in_greet", 0)]),
    )?;
    ensure!(
        check_observed(&outcome, &substitute_expectation()).is_err(),
        "NC1 must not satisfy the mechanism verdict"
    );
    Ok(())
}

/// NC2 imports the bare stand-in, so the stand-in renders with no observation.
#[rstest]
fn nc2_bare_stand_in_import_is_rejected_by_the_verdict(
    observer: RecordingObserver,
    counting_probe: Probe,
) -> AnyResult<()> {
    let definitions = fixture_definitions();
    let (mut env, budget) = prepare(&definitions, &counting_probe)?;
    install_bare_stand_in(
        &mut env,
        &DoubleInstallation {
            manifest_macros: &definitions,
            doubles: &[greet_stand_in()],
            observer: observer.observer(),
            budget: &budget,
        },
    )?;

    let outcome = run(&env, &observer, &counting_probe, "{{ greet('Ada') }}");
    check_observed(
        &outcome,
        &Expectation::renders("Stand Ada")
            .observing(vec![])
            .probing(&[("stand_in_greet", 1), ("original_greet", 0)]),
    )?;
    ensure!(
        check_observed(&outcome, &substitute_expectation()).is_err(),
        "NC2 must not satisfy the mechanism verdict"
    );
    Ok(())
}

/// NC3 recurses through the public global until the observer ceiling stops it.
#[rstest]
fn nc3_self_calling_wrapper_is_stopped_by_the_observer_ceiling(
    counting_probe: Probe,
) -> AnyResult<()> {
    let definitions = [definition("looper()", "{% do probe('original_looper') %}L")];
    let (mut env, budget) = prepare(&definitions, &counting_probe)?;
    let ceiling_observer = RecordingObserver::with_ceiling(1);
    install_self_calling_loop(&mut env, "looper", ceiling_observer.observer(), &budget)?;

    let error = env
        .compile_expression("looper()")?
        .eval(())
        .expect_err("the self-calling wrapper should be stopped by the ceiling");
    ensure!(
        error.kind() == ErrorKind::InvalidOperation,
        "the ceiling should raise an invalid operation, got {:?}: {error}",
        error.kind()
    );
    ensure!(
        error.to_string().contains("dispatch ceiling"),
        "the diagnostic should name the ceiling: {error}; recorded {:?}",
        ceiling_observer.names()
    );
    ensure!(
        ceiling_observer.observations().len() == 1,
        "only the outermost dispatch should be recorded: {:?} (error: {error})",
        ceiling_observer.names()
    );
    Ok(())
}

/// The real generator handles manifest names that resemble generated ones.
#[rstest]
#[case::caller("caller")]
#[case::target_alias("__netsuke_double_target")]
fn reserved_looking_public_names_still_dispatch_once(
    observer: RecordingObserver,
    counting_probe: Probe,
    #[case] public_name: &str,
) -> AnyResult<()> {
    let definitions = [definition(&format!("{public_name}()"), "C")];
    let installed = install_ok(
        &definitions,
        &[spy(public_name)],
        &observer,
        &counting_probe,
    )?;
    let outcome = run(
        &installed.installed,
        &observer,
        &counting_probe,
        &format!("{{{{ {public_name}() }}}}"),
    );
    check_observed(
        &outcome,
        &Expectation::renders("C").observing(vec![observed(public_name, vec![], false)]),
    )?;
    Ok(())
}

/// A stand-in parameter named like the observer is rejected.
#[rstest]
fn a_stand_in_parameter_named_like_the_observer_is_rejected(
    observer: RecordingObserver,
    counting_probe: Probe,
) -> AnyResult<()> {
    let definitions = [definition("greet(name='World')", "Hello {{ name }}")];
    let doubles = [substitute(
        "greet",
        "stub(__netsuke_double_observe)",
        "Stand",
    )];
    let error = install_error(&definitions, &doubles, &observer, &counting_probe)?;
    ensure!(
        matches!(error, MacroDoubleError::ReservedName { .. }),
        "the reserved parameter should be rejected, got {error}"
    );
    Ok(())
}

/// An observer error propagates and the target is never invoked.
#[rstest]
fn an_observer_error_stops_the_dispatch_before_delegation(counting_probe: Probe) -> AnyResult<()> {
    let definitions = [definition(
        "greet(name='World')",
        "{% do probe('original_greet') %}Hello {{ name }}",
    )];
    let failing = RecordingObserver::with_ceiling(0);
    let installed = install_ok(
        &definitions,
        &[substitute(
            "greet",
            "stub(who)",
            "{% do probe('stand_in_greet') %}S",
        )],
        &failing,
        &counting_probe,
    )?;

    let error = installed
        .installed
        .compile_expression("greet('Ada')")
        .and_then(|expression| expression.eval(()))
        .expect_err("the observer error should propagate");
    ensure!(
        error.kind() == ErrorKind::InvalidOperation,
        "the observer error should keep its kind, got {:?}: {error}",
        error.kind()
    );
    ensure!(
        counting_probe.count("stand_in_greet") == 0 && counting_probe.count("original_greet") == 0,
        "no target should run after a rejected observation: {:?}",
        counting_probe.calls()
    );
    Ok(())
}

/// Observations record the outer call before any nested call.
#[rstest]
fn nested_calls_record_the_outer_dispatch_first(
    observer: RecordingObserver,
    counting_probe: Probe,
) -> AnyResult<()> {
    let definitions = [
        definition("decorate()", "[{{ caller() }}]"),
        definition("shout()", "{% call decorate() %}X{% endcall %}"),
    ];
    let installed = install_ok(
        &definitions,
        &[spy("decorate"), spy("shout")],
        &observer,
        &counting_probe,
    )?;

    let outcome = run(
        &installed.installed,
        &observer,
        &counting_probe,
        "{{ shout() }}",
    );
    check_observed(
        &outcome,
        &Expectation::renders("[X]").observing(vec![
            observed("shout", vec![], false),
            observed("decorate", vec![], true),
        ]),
    )?;
    ensure!(
        observer.names() == ["shout", "decorate"],
        "the outer dispatch should be recorded first: {:?}",
        observer.names()
    );
    Ok(())
}
