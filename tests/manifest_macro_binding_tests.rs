//! Tests for macro-to-macro call-block binding through the public loader.
//!
//! These exercise one contract: how a `{% call %}` block resolves another
//! manifest macro. They cover both definition orders, terminating recursion,
//! and the expression-form `when` path, and live together rather than in the
//! general manifest Jinja suite so that contract stays cohesive.

use anyhow::{Context, Result, bail, ensure};
use netsuke::ast::{NetsukeManifest, Recipe};
use netsuke::manifest;
use rstest::rstest;
use test_support::manifest::manifest_yaml;

/// Macro definitions paired with `SHOUT_TARGET` to probe binding order.
const CALLEE_FIRST_MACROS: &str = concat!(
    "macros:\n",
    "  - signature: \"decorate()\"\n",
    "    body: |-\n",
    "      [{{ caller() }}]\n",
    "  - signature: \"shout()\"\n",
    "    body: |-\n",
    "      {% call decorate() %}X{% endcall %}\n",
);
const CALLEE_SECOND_MACROS: &str = concat!(
    "macros:\n",
    "  - signature: \"shout()\"\n",
    "    body: |-\n",
    "      {% call decorate() %}X{% endcall %}\n",
    "  - signature: \"decorate()\"\n",
    "    body: |-\n",
    "      [{{ caller() }}]\n",
);
const SHOUT_TARGET: &str = "targets:\n  - name: greeting\n    command: \"{{ shout() }}\"\n";

/// Return the first target's scalar command.
fn first_target_command(manifest: &NetsukeManifest) -> Result<String> {
    let target = manifest
        .targets
        .first()
        .context("manifest should contain at least one target")?;
    match &target.recipe {
        Recipe::Command { command, .. } => command
            .as_single()
            .map(str::to_owned)
            .context("command should be a scalar"),
        other => bail!("expected command recipe, got {other:?}"),
    }
}

/// Definition order decides whether a macro-to-macro call block renders.
///
/// The earlier callee is captured in the caller's import state; the later
/// callee is reached through the global fallback, whose fresh render state
/// cannot carry the call block.
#[rstest]
#[case::callee_first(CALLEE_FIRST_MACROS, Some("[X]"))]
#[case::callee_second(CALLEE_SECOND_MACROS, None)]
fn macro_call_blocks_depend_on_definition_order(
    #[case] macros_block: &str,
    #[case] expected: Option<&str>,
) -> Result<()> {
    let yaml = manifest_yaml(&[macros_block, SHOUT_TARGET].concat());
    match (manifest::from_str(&yaml), expected) {
        (Ok(manifest), Some(expected_command)) => {
            let command = first_target_command(&manifest)?;
            ensure!(
                command == expected_command,
                "unexpected command: {command:?}"
            );
            Ok(())
        }
        (Err(error), None) => {
            ensure!(
                error
                    .chain()
                    .any(|source| source.to_string().contains("template state went away")),
                "the later callee should fail across the state hop: {error:#?}"
            );
            Ok(())
        }
        (Ok(manifest), None) => bail!(
            "the later callee should fail, got command {:?}",
            first_target_command(&manifest)?
        ),
        (Err(error), Some(expected_text)) => Err(error)
            .with_context(|| format!("the earlier callee should render {expected_text:?}")),
    }
}

/// A recursive manifest macro terminates at its zero base case.
#[rstest]
fn recursive_manifest_macro_renders_until_its_base_case() -> Result<()> {
    let yaml = manifest_yaml(concat!(
        "macros:\n",
        "  - signature: \"countdown(n)\"\n",
        "    body: \"{% if n > 0 %}{{ n }}{{ countdown(n - 1) }}{% endif %}\"\n",
        "targets:\n",
        "  - name: countdown\n",
        "    command: \"{{ countdown(3) }}\"\n",
    ));

    let manifest = manifest::from_str(&yaml)?;
    ensure!(
        first_target_command(&manifest)? == "321",
        "terminating recursion should count down"
    );
    Ok(())
}

/// A self-recursive call block keeps its `caller` inside one fallback state.
///
/// The global fallback builds a fresh state that binds the macro's own name,
/// so a recursive callee is the same macro value and the block does not cross
/// states. The expression-form `when` path can therefore carry a self-call
/// block even though it cannot carry a call block to a different macro.
#[rstest]
fn a_self_recursive_call_block_renders_from_an_expression_form_when() -> Result<()> {
    let yaml = manifest_yaml(concat!(
        "macros:\n",
        "  - signature: \"wrap(n)\"\n",
        "    body: \"{% if n > 0 %}{% call wrap(n - 1) %}a{% endcall %}{% else %}[{{ caller() }}]{% endif %}\"\n",
        "targets:\n",
        "  - name: greeting\n",
        "    command: echo hi\n",
        "    when: \"wrap(2) == '[a]'\"\n",
    ));

    let manifest = manifest::from_str(&yaml)?;
    ensure!(
        manifest.targets.len() == 1,
        "the recursive call block should render and keep the target, got {} targets",
        manifest.targets.len()
    );
    Ok(())
}

/// An expression-form `when` has no macro-import prelude, so a macro that uses
/// a call block reaches the global fallback in either definition order.
#[rstest]
#[case::callee_first(CALLEE_FIRST_MACROS)]
#[case::callee_second(CALLEE_SECOND_MACROS)]
fn when_expression_macro_call_blocks_always_use_the_global(
    #[case] macros_block: &str,
) -> Result<()> {
    let yaml = manifest_yaml(&format!(
        "{macros_block}\
         targets:\n  - name: greeting\n    command: echo hi\n    when: \"shout() == '[X]'\"\n"
    ));

    let error = manifest::from_str(&yaml)
        .err()
        .context("an expression-form when cannot carry a macro call block")?;
    ensure!(
        error
            .chain()
            .any(|source| source.to_string().contains("template state went away")),
        "the global fallback should reject the call block: {error:#?}"
    );
    Ok(())
}
