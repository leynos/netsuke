//! Characterization of macro call shapes and build-time capture (MJ-6, MJ-7,
//! MJ-8).
//!
//! These tests pin how `MiniJinja` applies defaults, rejects invalid argument
//! shapes, exposes the `arguments` and `caller` attributes, and resolves free
//! names when a macro is built. They assert existing behaviour and guard the
//! generated wrapper in EP-M3, which must reproduce every shape exactly.

use super::{
    assert_rendered, capture, captured_value, definition, macro_arguments, macro_caller,
    register_definitions, render, strict_env,
};
use anyhow::{Result as AnyResult, bail, ensure};
use minijinja::value::Value;
use minijinja::{Environment, Error, ErrorKind};
use rstest::rstest;

/// Assert that rendering `template` fails with `expected`.
fn assert_render_fails(
    env: &Environment<'static>,
    template: &str,
    expected: ErrorKind,
) -> AnyResult<()> {
    match render(env, template) {
        Ok(rendered) => bail!("rendering {template:?} should fail, got {rendered:?}"),
        Err(error) => {
            ensure!(
                error.kind() == expected,
                "rendering {template:?} should fail with {expected:?}, got {:?}: {error}",
                error.kind()
            );
            Ok(())
        }
    }
}

/// MJ-6: a macro default applies exactly when the argument is undefined, and
/// a function taking `Value` or a list of values accepts undefined.
#[rstest]
fn undefined_arguments_trigger_defaults_and_value_arguments_accept_them(
    mut strict_env: Environment<'static>,
) -> AnyResult<()> {
    let definitions = [definition("echo(text='hi')", "{{ text }}")];
    register_definitions(&mut strict_env, &definitions)?;
    assert_rendered(&render(&strict_env, "{{ echo() }}")?, "hi");

    strict_env.add_function("count_list", |values: Vec<Value>| -> Result<Value, Error> {
        Ok(Value::from(values.len()))
    });
    strict_env.add_function("accepts", |_value: Value| -> Result<Value, Error> {
        Ok(Value::from("accepted"))
    });

    assert_rendered(&render(&strict_env, "{{ count_list([absent]) }}")?, "1");
    assert_rendered(&render(&strict_env, "{{ accepts(absent) }}")?, "accepted");
    Ok(())
}

/// MJ-6: a string-typed function argument rejects undefined under the strict
/// undefined behaviour the loader configures.
#[rstest]
fn a_string_argument_rejects_undefined(mut strict_env: Environment<'static>) -> AnyResult<()> {
    strict_env.add_function("needs_text", |_text: String| -> Result<Value, Error> {
        Ok(Value::from("accepted"))
    });

    assert_render_fails(
        &strict_env,
        "{{ needs_text(absent) }}",
        ErrorKind::UndefinedError,
    )
}

/// MJ-7: macro calls reject extra positional, unknown, and duplicate
/// arguments, and a call block passes `caller` only to a macro that can accept
/// it.
#[rstest]
fn macro_calls_reject_invalid_argument_shapes(
    mut strict_env: Environment<'static>,
) -> AnyResult<()> {
    let definitions = [definition("one(a)", "{{ a }}")];
    register_definitions(&mut strict_env, &definitions)?;

    assert_render_fails(&strict_env, "{{ one(1, 2) }}", ErrorKind::TooManyArguments)?;
    assert_render_fails(
        &strict_env,
        "{{ one(1, b=2) }}",
        ErrorKind::TooManyArguments,
    )?;
    assert_render_fails(
        &strict_env,
        "{{ one(1, a=2) }}",
        ErrorKind::TooManyArguments,
    )?;
    assert_render_fails(
        &strict_env,
        "{% call one(1) %}block{% endcall %}",
        ErrorKind::TooManyArguments,
    )
}

/// MJ-7: the `arguments` and `caller` attributes name the declared parameters
/// and the implicit-caller style exactly.
#[rstest]
fn macro_attributes_report_arguments_and_caller_style(
    mut strict_env: Environment<'static>,
) -> AnyResult<()> {
    let definitions = [
        definition("plain(a, b)", "{{ a }}{{ b }}"),
        definition("implicit(prefix)", "{{ prefix }}{{ caller() }}"),
        definition("declared(prefix, caller)", "{{ prefix }}{{ caller() }}"),
    ];
    register_definitions(&mut strict_env, &definitions)?;

    let plain = capture(&strict_env, "__manifest_macro_0_plain")?;
    let plain_value = captured_value(plain.state(), "plain")?;
    ensure!(
        macro_arguments(&plain_value)? == ["a", "b"],
        "plain should declare its two parameters"
    );
    ensure!(
        !macro_caller(&plain_value)?,
        "plain should not report an implicit caller"
    );

    let implicit = capture(&strict_env, "__manifest_macro_1_implicit")?;
    let implicit_value = captured_value(implicit.state(), "implicit")?;
    ensure!(
        macro_arguments(&implicit_value)? == ["prefix"],
        "an implicitly calling macro should not list caller as a parameter"
    );
    ensure!(
        macro_caller(&implicit_value)?,
        "an implicitly calling macro should report caller support"
    );

    let declared = capture(&strict_env, "__manifest_macro_2_declared")?;
    let declared_value = captured_value(declared.state(), "declared")?;
    ensure!(
        macro_arguments(&declared_value)? == ["prefix", "caller"],
        "a declared caller should appear in the parameter list"
    );
    ensure!(
        !macro_caller(&declared_value)?,
        "a declared caller should not set the implicit caller attribute"
    );
    Ok(())
}

/// MJ-8: a macro built after an earlier import captures that import in its own
/// state, so a call block reaches it without a state hop.
#[rstest]
fn an_earlier_import_is_captured_with_a_working_call_block(
    mut strict_env: Environment<'static>,
) -> AnyResult<()> {
    let definitions = [
        definition("decorate()", "[{{ caller() }}]"),
        definition("shout()", "{% call decorate() %}X{% endcall %}"),
    ];
    register_definitions(&mut strict_env, &definitions)?;

    assert_rendered(&render(&strict_env, "{{ shout() }}")?, "[X]");
    Ok(())
}

/// MJ-8: a macro built before a later import reaches that import through the
/// global, so a plain call works and a call block fails across the state hop.
#[rstest]
fn a_later_import_is_reached_through_the_global(
    mut strict_env: Environment<'static>,
) -> AnyResult<()> {
    let definitions = [
        definition("plain_caller()", "{{ later_value() }}"),
        definition("block_caller()", "{% call later_blocker() %}X{% endcall %}"),
        definition("later_value()", "L"),
        definition("later_blocker()", "[{{ caller() }}]"),
    ];
    register_definitions(&mut strict_env, &definitions)?;

    assert_rendered(&render(&strict_env, "{{ plain_caller() }}")?, "L");
    match render(&strict_env, "{{ block_caller() }}") {
        Ok(rendered) => bail!("a call block through the global should fail, got {rendered:?}"),
        Err(error) => {
            ensure!(
                error.kind() == ErrorKind::InvalidOperation,
                "the state hop should be reported as an invalid operation, got {:?}: {error}",
                error.kind()
            );
            // ADR-0092's remedy hint replaces the engine text for this exact
            // failure; the `InvalidOperation` kind above is the stable
            // contract, and the hint still names the state hop.
            let message = error.to_string();
            ensure!(
                message.contains("global macro fallback")
                    || message.contains("template state went away"),
                "the diagnostic should name the state hop: {error}"
            );
            Ok(())
        }
    }
}

/// MJ-8: a recursive macro binds its own name to itself when it is built.
#[rstest]
fn a_recursive_macro_binds_its_own_name(mut strict_env: Environment<'static>) -> AnyResult<()> {
    let definitions = [definition(
        "countdown(n)",
        "{% if n > 0 %}{{ n }}{{ countdown(n - 1) }}{% endif %}",
    )];
    register_definitions(&mut strict_env, &definitions)?;

    assert_rendered(&render(&strict_env, "{{ countdown(3) }}")?, "321");
    Ok(())
}
