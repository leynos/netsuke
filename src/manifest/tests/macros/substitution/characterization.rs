//! Characterization of the `MiniJinja` lookup and global facts (MJ-1, MJ-2,
//! MJ-4, MJ-5).
//!
//! Each test pins one engine axiom from the plan as observed through the
//! production registration and rendering paths. These tests assert existing
//! behaviour: they guard the refactors in EP-M2 and the installer in EP-M3,
//! and they would fail if a dependency upgrade changed how imports or globals
//! behave. The call-shape and capture axioms live in the sibling modules
//! [`super::argument_shapes`] and [`super::macro_capture`].

use super::{
    MACRO_IMPORTS_GLOBAL, Sentinel, assert_rendered, definition, register_definitions, render,
    sentinel_template, strict_env,
};
use anyhow::{Context as _, Result as AnyResult, ensure};
use minijinja::value::Value;
use minijinja::{Environment, Error};
use rstest::rstest;

/// MJ-1: a local shadows the render context, which shadows environment globals.
#[rstest]
fn lookup_order_is_local_then_context_then_global(
    mut strict_env: Environment<'static>,
) -> AnyResult<()> {
    strict_env.add_global("name", "global");
    let context = serde_json::json!({ "name": "context" });

    let from_context = strict_env
        .render_str("{{ name }}", &context)
        .context("the context value should render")?;
    assert_rendered(&from_context, "context");

    let from_local = strict_env
        .render_str("{% set name = 'local' %}{{ name }}", &context)
        .context("the local value should render")?;
    assert_rendered(&from_local, "local");
    Ok(())
}

/// MJ-4 and MJ-5: replacing a global is a map insert on a copy-on-write map,
/// and an earlier clone keeps the value it observed.
#[rstest]
fn replacing_a_global_leaves_an_earlier_clone_unchanged(
    mut strict_env: Environment<'static>,
) -> AnyResult<()> {
    strict_env.add_function("greet", || -> Result<Value, Error> {
        Ok(Value::from("old"))
    });
    let before = strict_env.clone();
    strict_env.add_function("greet", || -> Result<Value, Error> {
        Ok(Value::from("new"))
    });

    assert_rendered(&render(&strict_env, "{{ greet() }}")?, "new");
    assert_rendered(&render(&before, "{{ greet() }}")?, "old");

    let captured_old = before
        .globals()
        .find_map(|(name, value)| (name == "greet").then_some(value))
        .context("the clone should export the replaced global")?;
    strict_env.add_global("captured", captured_old);
    assert_rendered(&render(&strict_env, "{{ captured() }}")?, "old");
    Ok(())
}

/// MJ-2 and MJ-8: inserting into a clone does not leak into its sibling.
#[rstest]
fn template_and_global_inserts_do_not_leak_from_a_clone(
    mut strict_env: Environment<'static>,
) -> AnyResult<()> {
    strict_env.add_global("marker", "original");
    let mut clone = strict_env.clone();
    clone
        .add_template("only-in-clone", "clone body")
        .context("the clone insert should compile")?;
    clone.add_global("marker", "clone");

    ensure!(
        strict_env.get_template("only-in-clone").is_err(),
        "a template inserted into a clone must not appear in the original"
    );
    assert_rendered(&render(&strict_env, "{{ marker }}")?, "original");
    Ok(())
}

/// MJ-1 and MJ-2: a prelude import shadows a replaced global for a direct
/// template call, while the expression path still reaches the global.
#[rstest]
fn prelude_import_shadows_the_global_on_the_template_path_only(
    mut strict_env: Environment<'static>,
) -> AnyResult<()> {
    let definitions = [definition("greet()", "manifest")];
    register_definitions(&mut strict_env, &definitions)?;
    assert_rendered(&render(&strict_env, "{{ greet() }}")?, "manifest");

    strict_env.add_function("greet", || -> Result<Value, Error> {
        Ok(Value::from("shadow"))
    });

    assert_rendered(&render(&strict_env, "{{ greet() }}")?, "manifest");
    let expression = strict_env
        .compile_expression("greet()")
        .context("the expression should compile")?;
    let rendered = expression
        .eval(())
        .context("the expression should evaluate")?;
    assert_rendered(&rendered.to_string(), "shadow");
    Ok(())
}

/// MJ-2: imports assign in order, so the last import of a name wins.
#[rstest]
fn the_last_import_of_a_duplicated_name_wins(
    mut strict_env: Environment<'static>,
) -> AnyResult<()> {
    sentinel_template(
        &mut strict_env,
        Sentinel {
            template: "first",
            macro_name: "m",
            output: "one",
        },
    )?;
    sentinel_template(
        &mut strict_env,
        Sentinel {
            template: "second",
            macro_name: "m",
            output: "two",
        },
    )?;
    strict_env.add_global(
        MACRO_IMPORTS_GLOBAL,
        "{% from 'first' import m %}{% from 'second' import m %}",
    );

    assert_rendered(&render(&strict_env, "{{ m() }}")?, "two");
    Ok(())
}
