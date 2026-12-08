//! Characterization of definition-order-dependent macro binding.
//!
//! Manifest macros are compiled into standalone templates and imported in the
//! order they are declared. A macro body that calls another macro with a
//! `{% call %}` block resolves the callee when the caller is built: an earlier
//! import is captured in the caller's own render state, while a later import is
//! not yet visible and the name falls back to the global `make_macro_fn`
//! callback. These tests pin both orders, the plain-call control that works in
//! either order, and self-recursion, so the limitation stays a deliberate,
//! documented contract rather than an untested accident.

use super::{ManifestValue, register_manifest_macros, render_with, strict_env};
use crate::localization::{self, keys};
use crate::manifest::tests::macro_invocation_telemetry::{counter_value, recorded};
use crate::manifest::{ManifestBudgetLimits, from_str_with_limits};
use anyhow::{Result as AnyResult, ensure};
use minijinja::ErrorKind;
use rstest::rstest;
use test_support::{EnLocalizer, en_localizer};

/// Render signature and body pairs as a manifest `macros` block.
fn definitions_yaml(definitions: &[(&str, &str)]) -> String {
    let mut yaml = String::from("macros:\n");
    for (signature, body) in definitions {
        yaml.push_str("  - signature: \"");
        yaml.push_str(signature);
        yaml.push_str("\"\n    body: |-\n");
        for line in body.lines() {
            yaml.push_str("      ");
            yaml.push_str(line);
            yaml.push('\n');
        }
    }
    yaml
}

/// Build a manifest-macro document from signature and body pairs.
fn definitions_document(definitions: &[(&str, &str)]) -> AnyResult<ManifestValue> {
    Ok(serde_saphyr::from_str(&definitions_yaml(definitions))?)
}

/// Register a manifest-macro document in the strict test environment.
fn register(
    env: &mut minijinja::Environment<'static>,
    definitions: &[(&str, &str)],
) -> AnyResult<()> {
    let document = definitions_document(definitions)?;
    register_manifest_macros(&document, env)?;
    Ok(())
}

/// The earlier definition order captures the callee import in the caller's
/// state, so the call block renders without the global fallback.
#[rstest]
fn an_earlier_import_is_captured_with_a_working_call_block(
    mut strict_env: minijinja::Environment<'static>,
) -> AnyResult<()> {
    register(
        &mut strict_env,
        &[
            ("decorate()", "[{{ caller() }}]"),
            ("shout()", "{% call decorate() %}X{% endcall %}"),
        ],
    )?;

    let (rendered, snapshot) = recorded(|| render_with(&strict_env, "{{ shout() }}"));

    ensure!(
        rendered? == "[X]",
        "the captured import should render the block"
    );
    ensure!(
        counter_value(&snapshot, "success").is_none(),
        "an earlier callee must not reach the global fallback: {snapshot:?}"
    );
    Ok(())
}

/// The later definition order reaches the callee through the global. A plain
/// call works, but a call block crosses into a fresh render state and fails.
#[rstest]
fn a_later_import_is_reached_through_the_global(
    mut strict_env: minijinja::Environment<'static>,
    en_localizer: EnLocalizer,
) -> AnyResult<()> {
    let _en = en_localizer;
    register(
        &mut strict_env,
        &[
            ("plain_caller()", "{{ later_value() }}"),
            ("block_caller()", "{% call later_blocker() %}X{% endcall %}"),
            ("later_value()", "L"),
            ("later_blocker()", "[{{ caller() }}]"),
        ],
    )?;

    let (plain, plain_snapshot) = recorded(|| render_with(&strict_env, "{{ plain_caller() }}"));
    ensure!(plain? == "L", "the plain call should reach the global");
    ensure!(
        counter_value(&plain_snapshot, "success") == Some(1),
        "a later callee should reach the global fallback: {plain_snapshot:?}"
    );

    let (block, block_snapshot) = recorded(|| render_with(&strict_env, "{{ block_caller() }}"));
    let error = block.expect_err("a call block through the global should fail");
    ensure!(
        error
            .downcast_ref::<minijinja::Error>()
            .is_some_and(|engine_error| engine_error.kind() == ErrorKind::InvalidOperation),
        "the state hop should be an invalid operation: {error:?}"
    );
    let hint = localization::message(keys::MANIFEST_MACRO_CALL_BLOCK_ORDER_HINT).to_string();
    ensure!(
        error.to_string().contains(&hint),
        "the diagnostic should name the reorder remedy: {error:#?}"
    );
    ensure!(
        error
            .chain()
            .any(|source| source.to_string().contains("template state went away")),
        "the chain should name the state hop: {error:#?}"
    );
    ensure!(
        counter_value(&block_snapshot, "error") == Some(1),
        "the failed global fallback should count once: {block_snapshot:?}"
    );
    Ok(())
}

/// Plain calls resolve in either definition order; only a call block depends
/// on which order the macros were declared in.
#[rstest]
#[case(&[("callee()", "C"), ("caller()", "{{ callee() }}")])]
#[case(&[("caller()", "{{ callee() }}"), ("callee()", "C")])]
fn plain_macro_calls_work_in_either_definition_order(
    mut strict_env: minijinja::Environment<'static>,
    #[case] definitions: &[(&str, &str)],
) -> AnyResult<()> {
    register(&mut strict_env, definitions)?;
    let rendered = render_with(&strict_env, "{{ caller() }}")?;
    ensure!(
        rendered == "C",
        "a plain macro call should render in either order, got {rendered:?}"
    );
    Ok(())
}

/// A recursive `countdown` binds its own name while it is built, so recursion
/// stays in one render state and terminates at the zero base case.
#[rstest]
fn a_recursive_macro_binds_its_own_name(
    mut strict_env: minijinja::Environment<'static>,
) -> AnyResult<()> {
    register(
        &mut strict_env,
        &[(
            "countdown(n)",
            "{% if n > 0 %}{{ n }}{{ countdown(n - 1) }}{% endif %}",
        )],
    )?;

    let (rendered, snapshot) = recorded(|| render_with(&strict_env, "{{ countdown(3) }}"));
    ensure!(
        rendered? == "321",
        "terminating recursion should count down"
    );
    ensure!(
        counter_value(&snapshot, "success").is_none(),
        "self-recursion must stay in-state rather than hop through the global: {snapshot:?}"
    );

    let (base, _snapshot) = recorded(|| render_with(&strict_env, "{{ countdown(0) }}"));
    ensure!(base?.is_empty(), "the zero base case should render nothing");
    Ok(())
}

/// A call block passes the callee an implicit `caller` keyword argument. The
/// diagnostic added for the global fallback keys off that argument, so the
/// assumption is pinned rather than inferred from the engine's source.
#[rstest]
fn a_call_block_passes_caller_as_a_keyword_argument(
    mut strict_env: minijinja::Environment<'static>,
) -> AnyResult<()> {
    strict_env.add_function(
        "observe_caller",
        |kwargs: minijinja::value::Kwargs| -> Result<minijinja::value::Value, minijinja::Error> {
            let has_caller = kwargs.has("caller");
            Ok(minijinja::value::Value::from(has_caller))
        },
    );

    let rendered = render_with(&strict_env, "{% call observe_caller() %}block{% endcall %}")?;
    ensure!(
        rendered == "True",
        "a call block should pass caller as a keyword argument, got {rendered:?}"
    );
    Ok(())
}

/// A non-terminating recursion cannot outrun the shared manifest budget.
///
/// The self-bound recursion stays in one render state, so the engine's own
/// frame limit is not the only bound; the manifest fuel reservation must stop
/// it too. Small limits keep the probe shallow, and the assertion accepts
/// whichever limit reports first rather than pinning the current ordering.
#[rstest]
fn non_terminating_macro_recursion_is_stopped_by_a_limit() -> AnyResult<()> {
    let mut yaml = String::from("netsuke_version: \"1.0.0\"\n");
    yaml.push_str(&definitions_yaml(&[(
        "countdown(n)",
        "{{ countdown(n + 1) }}",
    )]));
    yaml.push_str("targets:\n  - name: greeting\n    command: \"{{ countdown(0) }}\"\n");
    let limits = ManifestBudgetLimits {
        evaluation_fuel: 256,
        manifest_fuel: 1_024,
        ..ManifestBudgetLimits::default()
    };

    let error = from_str_with_limits(&yaml, limits)
        .expect_err("non-terminating recursion should exhaust a limit");
    ensure!(
        error.chain().any(|source| {
            let text = source.to_string();
            text.contains("resource budget exhausted") || text.contains("recursion")
        }),
        "the failure should name a budget or recursion limit: {error:#?}"
    );
    Ok(())
}
