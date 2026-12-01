//! Characterization of captured values, the prelude format, and registration
//! order (MJ-3, MJ-8, INV-1, INV-3, INV-8).
//!
//! The substitution installer captures a rendering function, rewrites the
//! prelude, and relies on macro-to-macro calls binding the way registration
//! left them. These tests pin that baseline before the installer exists.

use super::{
    Probe, Sentinel, assert_rendered, counting_probe, definition, macro_document, prelude,
    register_definitions, render, sentinel_template, strict_env,
};
use crate::localization::{self, keys};
use crate::manifest::jinja_macros::register_manifest_macros;
use anyhow::{Context as _, Result as AnyResult, bail, ensure};
use minijinja::value::Value;
use minijinja::{Environment, Error, ErrorKind};
use rstest::rstest;
use test_support::fluent::normalize_fluent_isolates;
use test_support::{EnLocalizer, en_localizer};

/// INV-8 and MJ-3: the captured global function keeps working after the global
/// is replaced, but a call block it forwards cannot cross into its fresh state.
#[rstest]
fn a_captured_global_survives_replacement_but_not_a_call_block(
    mut strict_env: Environment<'static>,
) -> AnyResult<()> {
    let definitions = [
        definition("greet(name='World')", "Hello {{ name }}"),
        definition("decorate(prefix)", "{{ prefix }}{{ caller() }}"),
    ];
    register_definitions(&mut strict_env, &definitions)?;
    let captured_greet = global_value(&strict_env, "greet")?;
    let captured_decorate = global_value(&strict_env, "decorate")?;

    strict_env.add_function("greet", || -> Result<Value, Error> {
        Ok(Value::from("replaced"))
    });
    strict_env.add_global("old_greet", captured_greet);
    strict_env.add_global("old_decorate", captured_decorate);

    let expression = strict_env
        .compile_expression("greet()")
        .context("the expression should compile")?;
    let replaced = expression
        .eval(())
        .context("the expression should evaluate")?;
    assert_rendered(&replaced.to_string(), "replaced");
    assert_rendered(&render(&strict_env, "{{ old_greet('Ada') }}")?, "Hello Ada");
    assert_rendered(
        &render(&strict_env, "{{ old_greet(name='Ada') }}")?,
        "Hello Ada",
    );

    match render(
        &strict_env,
        "{% call old_decorate('Hi ') %}World{% endcall %}",
    ) {
        Ok(rendered) => {
            bail!("a call block through a captured global should fail, got {rendered:?}")
        }
        Err(error) => {
            ensure!(
                error.kind() == ErrorKind::InvalidOperation,
                "the stale caller should be an invalid operation, got {:?}: {error}",
                error.kind()
            );
            Ok(())
        }
    }
}

/// Return the global registered under `name`.
fn global_value(env: &Environment<'static>, name: &str) -> AnyResult<Value> {
    env.globals()
        .find_map(|(existing, value)| (existing == name).then_some(value))
        .with_context(|| format!("the environment should export {name}"))
}

/// A macro compile failure stays distinguishable from its registration context.
#[rstest]
fn macro_compile_failure_keeps_the_localized_context_chain(
    mut strict_env: Environment<'static>,
    en_localizer: EnLocalizer,
) -> AnyResult<()> {
    let _en = en_localizer;
    let definitions = [definition("broken()", "{% if %}")];
    let document = macro_document(&definitions)?;
    let error = register_manifest_macros(&document, &mut strict_env)
        .expect_err("an invalid macro body should fail registration");
    let chain = normalize_fluent_isolates(&format!("{error:#}"));
    let compile = normalize_fluent_isolates(
        &localization::message(keys::MANIFEST_MACRO_COMPILE_FAILED)
            .with_arg("name", "broken")
            .to_string(),
    );
    let register = normalize_fluent_isolates(
        &localization::message(keys::MANIFEST_MACRO_REGISTER_FAILED)
            .with_arg("signature", "broken()")
            .to_string(),
    );

    ensure!(
        chain.contains(&compile),
        "the chain should name the compile failure: {chain}"
    );
    ensure!(
        chain.contains(&register),
        "the chain should name the registration context: {chain}"
    );
    Ok(())
}

/// INV-3: the production prelude has one stable textual shape per record.
#[rstest]
fn the_prelude_snapshot_pins_the_production_format(
    mut strict_env: Environment<'static>,
) -> AnyResult<()> {
    let definitions = [
        definition("alpha()", "a"),
        definition("beta()", "b"),
        definition("gamma()", "c"),
    ];
    register_definitions(&mut strict_env, &definitions)?;
    let text = prelude(&strict_env).context("three macros should register a prelude")?;

    insta::assert_snapshot!(text, @r#"{% from '__manifest_macro_0_alpha' import alpha %}{% from '__manifest_macro_1_beta' import beta %}{% from '__manifest_macro_2_gamma' import gamma %}"#);
    Ok(())
}

/// INV-1 and MJ-8: a macro that calls an earlier name through an import and a
/// later name through a global still reaches both.
#[rstest]
fn mixed_registration_order_calls_reach_both_neighbours(
    mut strict_env: Environment<'static>,
    counting_probe: Probe,
) -> AnyResult<()> {
    counting_probe.install(&mut strict_env);
    let definitions = [
        definition("first()", "{% do probe('first') %}1"),
        definition(
            "middle()",
            "{% do probe('middle') %}{{ first() }}{{ third() }}",
        ),
        definition("third()", "{% do probe('third') %}3"),
    ];
    register_definitions(&mut strict_env, &definitions)?;

    assert_rendered(&render(&strict_env, "{{ middle() }}")?, "13");
    for identifier in ["middle", "first", "third"] {
        ensure!(
            counting_probe.count(identifier) == 1,
            "{identifier} should run exactly once: {:?}",
            counting_probe.calls()
        );
    }
    ensure!(
        counting_probe.calls() == ["middle", "first", "third"],
        "both neighbours should run in call order: {:?}",
        counting_probe.calls()
    );
    Ok(())
}

/// INV-8: a sentinel template is not registered as a manifest macro, so the
/// production prelude stays absent and the global is the only route.
#[rstest]
fn sentinel_templates_leave_the_prelude_absent(
    mut strict_env: Environment<'static>,
    counting_probe: Probe,
) -> AnyResult<()> {
    counting_probe.install(&mut strict_env);
    sentinel_template(
        &mut strict_env,
        Sentinel {
            template: "sentinel",
            macro_name: "greet",
            output: "sentinel text",
        },
    )?;

    ensure!(
        prelude(&strict_env).is_none(),
        "an environment without manifest macros must not gain a prelude"
    );
    ensure!(
        counting_probe.calls().is_empty(),
        "a sentinel template must not invoke the probe: {:?}",
        counting_probe.calls()
    );
    Ok(())
}
