//! A7: installation atomicity, spy capture lifetime, and rejection rules.

use anyhow::{Result as AnyResult, ensure};
use minijinja::value::Value;
use rstest::rstest;

use super::support::{
    Expectation, RecordingObserver, check_observed, install_error, install_ok, observed, observer,
    prepare, run, spy, substitute,
};
use super::{Probe, counting_probe, definition, prelude};
use crate::manifest::jinja_macros::{DoubleInstallation, MacroDoubleError, install_macro_doubles};

/// The observer global name the installer reserves.
const OBSERVER_GLOBAL: &str = "__netsuke_double_observe";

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

/// One installation shape that the installer must reject.
#[derive(Clone, Copy)]
enum Rejection {
    /// Two doubles naming one macro.
    DuplicateDouble,
    /// A spy with no prelude record.
    MissingSpyTarget,
    /// A global already named like the observer.
    ExistingObserverGlobal,
    /// A stand-in parameter using a generated prefix.
    GeneratedPrefixParameter,
    /// A substitute whose public name is the observer global, with no record.
    UnboundObserverName,
}

impl Rejection {
    /// Return the rejection's label for failure messages.
    const fn label(self) -> &'static str {
        match self {
            Self::DuplicateDouble => "duplicate double",
            Self::MissingSpyTarget => "missing spy target",
            Self::ExistingObserverGlobal => "existing observer global",
            Self::GeneratedPrefixParameter => "generated-prefix parameter",
            Self::UnboundObserverName => "unbound observer name",
        }
    }

    /// Run the installation that this rejection describes.
    fn install(
        self,
        observer: &RecordingObserver,
        counting_probe: &Probe,
    ) -> AnyResult<MacroDoubleError> {
        let definitions = [definition("greet(name)", "Hello {{ name }}")];
        match self {
            Self::DuplicateDouble => install_error(
                &definitions,
                &[spy("greet"), spy("greet")],
                observer,
                counting_probe,
            ),
            Self::MissingSpyTarget => {
                install_error(&definitions, &[spy("absent")], observer, counting_probe)
            }
            Self::GeneratedPrefixParameter => install_error(
                &definitions,
                &[substitute("greet", "stub(__netsuke_double_target_x)", "S")],
                observer,
                counting_probe,
            ),
            Self::UnboundObserverName => install_error(
                &definitions,
                &[substitute(OBSERVER_GLOBAL, "stub()", "S")],
                observer,
                counting_probe,
            ),
            Self::ExistingObserverGlobal => {
                let (mut env, budget) = prepare(&definitions, counting_probe)?;
                env.add_global(OBSERVER_GLOBAL, "taken");
                install_macro_doubles(
                    &mut env,
                    &DoubleInstallation {
                        manifest_macros: &definitions,
                        doubles: &[spy("greet")],
                        observer: observer.observer(),
                        budget: &budget,
                    },
                )
                .map_or_else(Ok, |()| anyhow::bail!("installation should fail"))
            }
        }
    }

    /// Return whether `error` is the variant this rejection expects.
    fn matches(self, error: &MacroDoubleError) -> bool {
        match self {
            Self::DuplicateDouble => matches!(error, MacroDoubleError::DuplicateDouble { .. }),
            Self::MissingSpyTarget => matches!(error, MacroDoubleError::MissingSpyTarget { .. }),
            Self::ExistingObserverGlobal
            | Self::GeneratedPrefixParameter
            | Self::UnboundObserverName => matches!(error, MacroDoubleError::ReservedName { .. }),
        }
    }
}

/// Every invalid installation returns its typed rejection.
#[test]
fn invalid_installations_are_rejected() -> AnyResult<()> {
    let rejections = [
        Rejection::DuplicateDouble,
        Rejection::MissingSpyTarget,
        Rejection::ExistingObserverGlobal,
        Rejection::GeneratedPrefixParameter,
        Rejection::UnboundObserverName,
    ];
    for rejection in rejections {
        let observer = RecordingObserver::new();
        let counting_probe = Probe::default();
        let error = rejection.install(&observer, &counting_probe)?;
        ensure!(
            rejection.matches(&error),
            "{}: expected its own rejection, got {error}",
            rejection.label()
        );
    }
    Ok(())
}

/// Scanner bypasses cannot hide a recursive stand-in call.
#[rstest]
#[case::nested_map("{{ {'x': {}} and greet() }}")]
#[case::raw_block("{% raw %}{{ '{% endraw %}{{ greet() }}")]
#[case::embedded_statement("{% raw %}{% ignored {% endraw %}{{ greet() }}{{ \"{% endraw %}\" }}")]
#[case::control_marker_spacing("{% raw %}{% endraw + %}{{ '{% endraw %}{{ greet() }}")]
#[case::leading_marker_minus("{%- raw %}{{ '{% endraw %}{{ greet() }}")]
#[case::leading_marker_plus("{%+ raw %}{{ '{% endraw %}{{ greet() }}")]
fn stand_in_scanner_cannot_be_bypassed(#[case] body: &'static str) -> AnyResult<()> {
    reject_recursive_stand_in("stub()", body)
}

/// A call to the public name hidden in a stand-in default is rejected.
#[rstest]
fn a_stand_in_default_cannot_call_the_public_name() -> AnyResult<()> {
    reject_recursive_stand_in("stub(x=greet())", "{{ x }}")
}

/// A declared parameter may share the public macro's name without a call.
#[rstest]
fn a_stand_in_parameter_may_share_the_public_name() -> AnyResult<()> {
    check_substitute_render("stub(greet)", "{{ greet }}", "Ada")
}

/// A default runs before its own parameter is assigned, so it cannot call it.
#[rstest]
fn a_stand_in_default_cannot_reference_its_own_parameter() -> AnyResult<()> {
    reject_recursive_stand_in("stub(greet=greet())", "ok")
}

/// Install one substitute for `greet` and assert one observed render.
fn check_substitute_render(signature: &str, body: &str, expected: &str) -> AnyResult<()> {
    let observer = RecordingObserver::new();
    let counting_probe = Probe::default();
    let definitions = [definition("greet(name)", "Hello {{ name }}")];
    let installed = install_ok(
        &definitions,
        &[substitute("greet", signature, body)],
        &observer,
        &counting_probe,
    )?;
    check_observed(
        &run(
            &installed.installed,
            &observer,
            &counting_probe,
            "{{ greet('Ada') }}",
        ),
        &Expectation::renders(expected).observing(vec![observed(
            "greet",
            vec![Value::from("Ada")],
            false,
        )]),
    )?;
    Ok(())
}

/// Install a stand-in that should be rejected for calling the public name.
fn reject_recursive_stand_in(signature: &str, body: &str) -> AnyResult<()> {
    let definitions = [definition("greet(name)", "Hello {{ name }}")];
    let doubles = [substitute("greet", signature, body)];
    let observer = RecordingObserver::new();
    let counting_probe = Probe::default();
    let error = install_error(&definitions, &doubles, &observer, &counting_probe)?;
    ensure!(
        matches!(error, MacroDoubleError::StandInRecurses { .. }),
        "the stand-in should be rejected, got {error}"
    );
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
