//! A5: call-shape parity between the baseline and the doubled environment.
//!
//! Every spy row compares the spied outcome with the untouched baseline and
//! asserts how many observations it produced, so equal output alone cannot
//! pass a bypassed wrapper. Substitute rows assert the stand-in's own arity.

use anyhow::{Result as AnyResult, ensure};
use minijinja::ErrorKind;
use minijinja::value::Value;
use rstest::rstest;

use super::support::{
    Expectation, Outcome, RecordingObserver, check_observed, install_ok, observed, observer, run,
    spy, substitute,
};
use super::{Probe, counting_probe, definition};
use crate::manifest::jinja_macros::MacroDouble;

/// One spy shape: a macro and a template that calls it.
struct SpyShape {
    /// Macro signature.
    signature: &'static str,
    /// Macro body.
    body: &'static str,
    /// Template that calls the macro.
    template: &'static str,
    /// Expected observation count.
    observations: usize,
}

/// Return the macro name at the start of `signature`.
fn signature_name(signature: &str) -> &str {
    signature.split('(').next().unwrap_or(signature)
}

/// Return whether two outcomes agree on text or on error kind.
fn same_outcome(
    baseline: &Result<String, minijinja::Error>,
    spied: &Result<String, minijinja::Error>,
) -> bool {
    match (baseline, spied) {
        (Ok(before), Ok(after)) => before == after,
        (Err(before), Err(after)) => before.kind() == after.kind(),
        _ => false,
    }
}

/// A spy preserves the baseline outcome and observes the accepted calls.
#[rstest]
#[case::zero_parameters(SpyShape { signature: "zero()", body: "Z", template: "{{ zero() }}", observations: 1 })]
#[case::positional(SpyShape { signature: "pair(first='l', second='r')", body: "{{ first }}:{{ second }}", template: "{{ pair('A') }}", observations: 1 })]
#[case::keyword(SpyShape { signature: "pair(first='l', second='r')", body: "{{ first }}:{{ second }}", template: "{{ pair(second='B') }}", observations: 1 })]
#[case::mixed(SpyShape { signature: "pair(first='l', second='r')", body: "{{ first }}:{{ second }}", template: "{{ pair('A', second='B') }}", observations: 1 })]
#[case::too_many(SpyShape { signature: "pair(first='l', second='r')", body: "{{ first }}:{{ second }}", template: "{{ pair('A', 'B', 'C') }}", observations: 0 })]
#[case::unknown_keyword(SpyShape { signature: "pair(first='l', second='r')", body: "{{ first }}:{{ second }}", template: "{{ pair(nope='B') }}", observations: 0 })]
#[case::duplicate_argument(SpyShape { signature: "pair(first='l', second='r')", body: "{{ first }}:{{ second }}", template: "{{ pair('A', first='B') }}", observations: 0 })]
#[case::missing_required(SpyShape { signature: "needs(value)", body: "{{ value }}", template: "{{ needs() }}", observations: 1 })]
#[case::call_block_referenced(SpyShape { signature: "decorate(prefix)", body: "{{ prefix }}{{ caller() }}", template: "{% call decorate('Hi ') %}W{% endcall %}", observations: 1 })]
#[case::call_block_declared(SpyShape { signature: "declared(prefix, caller)", body: "{{ prefix }}{{ caller() }}", template: "{% call declared('Hi ') %}W{% endcall %}", observations: 1 })]
#[case::call_block_rejected(SpyShape { signature: "plain(a)", body: "{{ a }}", template: "{% call plain('a') %}W{% endcall %}", observations: 0 })]
#[case::repeated_renders(SpyShape { signature: "zero()", body: "Z", template: "{{ zero() }}{{ zero() }}", observations: 2 })]
fn spy_preserves_the_baseline_outcome(
    observer: RecordingObserver,
    counting_probe: Probe,
    #[case] shape: SpyShape,
) -> AnyResult<()> {
    let definitions = [definition(shape.signature, shape.body)];
    let name = signature_name(shape.signature);
    let installed = install_ok(&definitions, &[spy(name)], &observer, &counting_probe)?;

    let baseline = run(
        &installed.baseline,
        &observer,
        &counting_probe,
        shape.template,
    );
    let spied = run(
        &installed.installed,
        &observer,
        &counting_probe,
        shape.template,
    );
    ensure!(
        same_outcome(&baseline.rendered, &spied.rendered),
        "the spy changed the outcome: baseline {:?}, spied {:?}",
        baseline.rendered,
        spied.rendered
    );
    ensure!(
        spied.observations.len() == shape.observations,
        "expected {} observations, got {:?}",
        shape.observations,
        spied.observations
    );
    for observation in &spied.observations {
        ensure!(
            observation.name == name,
            "every observation should name {name}, got {observation:?}"
        );
    }
    Ok(())
}

/// A declared caller is recorded as a marker and a referenced caller as a flag.
#[rstest]
fn call_blocks_are_reported_in_both_styles(
    observer: RecordingObserver,
    counting_probe: Probe,
) -> AnyResult<()> {
    let definitions = [
        definition("decorate(prefix)", "{{ prefix }}{{ caller() }}"),
        definition("declared(prefix, caller)", "{{ prefix }}{{ caller() }}"),
    ];
    let installed = install_ok(
        &definitions,
        &[spy("decorate"), spy("declared")],
        &observer,
        &counting_probe,
    )?;
    let outcome = run(
        &installed.installed,
        &observer,
        &counting_probe,
        "{% call decorate('A') %}x{% endcall %}{% call declared('B') %}y{% endcall %}",
    );

    check_observed(
        &outcome,
        &Expectation::renders("AxBy").observing(vec![
            observed("decorate", vec![Value::from("A")], true),
            observed(
                "declared",
                vec![Value::from("B"), Value::from("<caller>")],
                true,
            ),
        ]),
    )?;
    Ok(())
}

/// Nested calls reach earlier and later registrations and are observed.
#[rstest]
fn nested_calls_reach_both_registration_orders(
    observer: RecordingObserver,
    counting_probe: Probe,
) -> AnyResult<()> {
    let definitions = [
        definition("decorate()", "[{{ caller() }}]"),
        definition("shout()", "{% call decorate() %}X{% endcall %}"),
        definition("early()", "{{ later() }}"),
        definition("later()", "L"),
    ];
    let installed = install_ok(
        &definitions,
        &[spy("decorate"), spy("later")],
        &observer,
        &counting_probe,
    )?;

    let outcome = run(
        &installed.installed,
        &observer,
        &counting_probe,
        "{{ shout() }}{{ early() }}",
    );
    check_observed(
        &outcome,
        &Expectation::renders("[X]L").observing(vec![
            observed("decorate", vec![], true),
            observed("later", vec![], false),
        ]),
    )?;
    Ok(())
}

/// A call block that crosses the global hop keeps the baseline failure.
#[rstest]
fn a_nested_call_block_keeps_the_baseline_state_hop_failure(
    observer: RecordingObserver,
    counting_probe: Probe,
) -> AnyResult<()> {
    let definitions = [
        definition("block_caller()", "{% call later_blocker() %}X{% endcall %}"),
        definition("later_blocker()", "[{{ caller() }}]"),
    ];
    let installed = install_ok(
        &definitions,
        &[spy("later_blocker")],
        &observer,
        &counting_probe,
    )?;

    let baseline = run(
        &installed.baseline,
        &observer,
        &counting_probe,
        "{{ block_caller() }}",
    );
    let spied = run(
        &installed.installed,
        &observer,
        &counting_probe,
        "{{ block_caller() }}",
    );
    ensure!(
        same_outcome(&baseline.rendered, &spied.rendered),
        "the spy changed the state-hop outcome: baseline {:?}, spied {:?}",
        baseline.rendered,
        spied.rendered
    );
    ensure!(
        spied.observations.len() == 1
            && spied
                .observations
                .first()
                .is_some_and(|observation| observation.name == "later_blocker"),
        "the crossed call should be observed once: {:?}",
        spied.observations
    );
    Ok(())
}

/// A recursive macro is observed once and recurses in-state.
#[rstest]
fn a_recursive_macro_is_observed_once(
    observer: RecordingObserver,
    counting_probe: Probe,
) -> AnyResult<()> {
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

    let outcome = run(
        &installed.installed,
        &observer,
        &counting_probe,
        "{{ countdown(3) }}",
    );
    check_observed(
        &outcome,
        &Expectation::renders("321").observing(vec![observed(
            "countdown",
            vec![Value::from(3)],
            false,
        )]),
    )?;
    Ok(())
}

/// An expression entry reaches a nested call through the global.
#[rstest]
fn an_expression_entry_observes_a_nested_call(
    observer: RecordingObserver,
    counting_probe: Probe,
) -> AnyResult<()> {
    let definitions = [
        definition("decorate()", "D"),
        definition("shout()", "{{ decorate() }}"),
    ];
    let installed = install_ok(&definitions, &[spy("decorate")], &observer, &counting_probe)?;
    let rendered = installed
        .installed
        .compile_expression("shout()")?
        .eval(())?
        .to_string();
    let outcome = Outcome {
        rendered: Ok(rendered),
        observations: observer.observations(),
        probes: counting_probe.calls(),
    };

    check_observed(
        &outcome,
        &Expectation::renders("D").observing(vec![observed("decorate", vec![], false)]),
    )?;
    Ok(())
}

/// A stand-in's arity replaces the original's on every route.
#[rstest]
fn substitute_uses_the_stand_in_arity(
    observer: RecordingObserver,
    counting_probe: Probe,
) -> AnyResult<()> {
    let definitions = [definition("greet(name, extra)", "Hello {{ name }}")];
    let doubles: [MacroDouble; 1] = [substitute(
        "greet",
        "stub(who='World')",
        "{% do probe('stand_in_greet') %}Stand {{ who }}",
    )];
    let installed = install_ok(&definitions, &doubles, &observer, &counting_probe)?;

    check_observed(
        &run(
            &installed.installed,
            &observer,
            &counting_probe,
            "{{ greet('Ada') }}",
        ),
        &Expectation::renders("Stand Ada").observing(vec![observed(
            "greet",
            vec![Value::from("Ada")],
            false,
        )]),
    )?;
    observer.reset();
    check_observed(
        &run(
            &installed.installed,
            &observer,
            &counting_probe,
            "{{ greet(who='Ada') }}",
        ),
        &Expectation::renders("Stand Ada").observing(vec![observed(
            "greet",
            vec![Value::from("Ada")],
            false,
        )]),
    )?;
    observer.reset();
    check_observed(
        &run(
            &installed.installed,
            &observer,
            &counting_probe,
            "{{ greet('A', 'B') }}",
        ),
        &Expectation::fails(ErrorKind::TooManyArguments).observing(vec![]),
    )?;
    check_observed(
        &run(
            &installed.installed,
            &observer,
            &counting_probe,
            "{{ greet(name='Ada') }}",
        ),
        &Expectation::fails(ErrorKind::TooManyArguments).observing(vec![]),
    )?;
    Ok(())
}

/// A stand-in that calls the public name is rejected before installation.
#[rstest]
fn a_recursive_stand_in_is_rejected(
    observer: RecordingObserver,
    counting_probe: Probe,
) -> AnyResult<()> {
    let definitions = [definition("greet(name)", "Hello {{ name }}")];
    let doubles = [substitute("greet", "stub(who)", "{{ greet(who) }}")];
    let error = super::support::install_error(&definitions, &doubles, &observer, &counting_probe)?;
    ensure!(
        matches!(
            error,
            crate::manifest::jinja_macros::MacroDoubleError::StandInRecurses { .. }
        ),
        "the recursive stand-in should be rejected, got {error}"
    );
    Ok(())
}
