//! A4: the real rebinding mechanism and the negative controls.
//!
//! Every row compares rendered text, the observation journal, and probe counts
//! together, so a bypassed wrapper cannot pass on output alone. NC1 and NC2 are
//! the two defective designs the spike rejected; NC3 bounds recursion.

use anyhow::{Context as _, Result as AnyResult, ensure};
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

/// One spy passthrough case.
struct SpyRow {
    /// Public name of the spied macro.
    name: &'static str,
    /// Template that calls it.
    template: &'static str,
    /// Expected outcome.
    expectation: Expectation,
}

/// The spy rows: a plain passthrough and a forwarded call block.
fn spy_rows() -> Vec<SpyRow> {
    vec![
        SpyRow {
            name: "greet",
            template: "{{ greet('Ada') }}",
            expectation: Expectation::renders("Hello Ada")
                .observing(vec![observed("greet", vec![Value::from("Ada")], false)])
                .probing(&[("original_greet", 1), ("stand_in_greet", 0)]),
        },
        SpyRow {
            name: "decorate",
            template: "{% call decorate('Hi ') %}World{% endcall %}",
            expectation: Expectation::renders("Hi World")
                .observing(vec![observed("decorate", vec![Value::from("Hi ")], true)])
                .probing(&[("original_decorate", 1)]),
        },
    ]
}

/// A spy passes the call through to the original and journals it.
#[test]
fn spy_wrappers_pass_through_and_observe() -> AnyResult<()> {
    for row in spy_rows() {
        let observer = RecordingObserver::new();
        let counting_probe = Probe::default();
        let definitions = fixture_definitions();
        let installed = install_ok(&definitions, &[spy(row.name)], &observer, &counting_probe)
            .with_context(|| format!("install {}", row.name))?;
        let outcome = run(
            &installed.installed,
            &observer,
            &counting_probe,
            row.template,
        );
        check_observed(&outcome, &row.expectation)
            .map_err(|error| anyhow::anyhow!("{}: {error}", row.name))?;
    }
    Ok(())
}

/// The defective installation a negative control exercises.
#[derive(Clone, Copy)]
enum Control {
    /// Replace only the public global (NC1).
    GlobalOnly,
    /// Import the bare stand-in (NC2).
    BareImport,
}

impl Control {
    /// Return the control's label for failure messages.
    const fn label(self) -> &'static str {
        match self {
            Self::GlobalOnly => "NC1 global replacement",
            Self::BareImport => "NC2 bare stand-in import",
        }
    }

    /// Install the control into `env`.
    fn install(
        self,
        env: &mut minijinja::Environment<'static>,
        installation: &DoubleInstallation<'_>,
    ) -> Result<(), MacroDoubleError> {
        match self {
            Self::GlobalOnly => install_globals_only(env, installation),
            Self::BareImport => install_bare_stand_in(env, installation),
        }
    }
}

/// One negative-control row: the control, its rendered text, and its probes.
type ControlRow = (Control, &'static str, Vec<(&'static str, usize)>);

/// The two negative-control rows.
fn control_rows() -> Vec<ControlRow> {
    vec![
        (
            Control::GlobalOnly,
            "Hello Ada",
            vec![("original_greet", 1), ("stand_in_greet", 0)],
        ),
        (
            Control::BareImport,
            "Stand Ada",
            vec![("stand_in_greet", 1), ("original_greet", 0)],
        ),
    ]
}

/// Each negative control renders real text with no observation.
#[test]
fn negative_controls_are_rejected_by_the_verdict() -> AnyResult<()> {
    for (control, rendered, probes) in control_rows() {
        let observer = RecordingObserver::new();
        let counting_probe = Probe::default();
        let definitions = fixture_definitions();
        let (mut env, budget) = prepare(&definitions, &counting_probe)?;
        control
            .install(
                &mut env,
                &DoubleInstallation {
                    manifest_macros: &definitions,
                    doubles: &[greet_stand_in()],
                    observer: observer.observer(),
                    budget: &budget,
                },
            )
            .map_err(|error| anyhow::anyhow!("{}: {error}", control.label()))?;

        let outcome = run(&env, &observer, &counting_probe, "{{ greet('Ada') }}");
        check_observed(
            &outcome,
            &Expectation::renders(rendered)
                .observing(vec![])
                .probing(&probes),
        )
        .map_err(|error| anyhow::anyhow!("{}: {error}", control.label()))?;
        ensure!(
            check_observed(&outcome, &substitute_expectation()).is_err(),
            "{} must not satisfy the mechanism verdict",
            control.label()
        );
    }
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
