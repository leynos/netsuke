//! Verify that registration is charged and confined to the declaration.

use super::{ManifestBudgetLimits, from_str_with_limits, small_limits};
use anyhow::{Context, Result, ensure};
use rstest::rstest;

#[rstest]
#[case::evaluation(1, 256)]
#[case::aggregate(64, 1)]
fn registering_an_unused_macro_requires_fuel(
    small_limits: ManifestBudgetLimits,
    #[case] evaluation_fuel: u64,
    #[case] manifest_fuel: u64,
) {
    let yaml = concat!(
        "netsuke_version: 1.0.0\n",
        "macros:\n",
        "  - signature: unused()\n",
        "    body: hello\n",
        "targets: []\n",
    );
    from_str_with_limits(yaml, small_limits).expect("normal registration must succeed");
    let limits = ManifestBudgetLimits {
        evaluation_fuel,
        manifest_fuel,
        ..small_limits
    };
    let error = from_str_with_limits(yaml, limits)
        .expect_err("registration must consume fuel without an invocation");
    let detail = format!("{error:#}");
    assert!(
        detail.contains("resource budget exhausted") && detail.contains("macro"),
        "unexpected error: {detail}"
    );
}

/// Each registration reserves the whole evaluation allowance of 64, so without
/// the refund the first four would use up the manifest's 256 and the fifth
/// would be refused.
#[rstest]
fn registering_macros_refunds_unused_fuel(small_limits: ManifestBudgetLimits) -> Result<()> {
    ensure!(
        small_limits.manifest_fuel < small_limits.evaluation_fuel * 5,
        "five unrefunded reservations must exceed the manifest fuel"
    );
    let yaml = concat!(
        "netsuke_version: 1.0.0\n",
        "macros:\n",
        "  - { signature: unuseda(), body: hello }\n",
        "  - { signature: unusedb(), body: hello }\n",
        "  - { signature: unusedc(), body: hello }\n",
        "  - { signature: unusedd(), body: hello }\n",
        "  - { signature: unusede(), body: hello }\n",
        "targets: []\n",
    );
    from_str_with_limits(yaml, small_limits)
        .context("unused fuel must be refunded after each registration")?;
    Ok(())
}

/// Build a manifest holding one macro whose fields are quoted verbatim.
fn manifest_with_macro(signature: &str, body: &str) -> Result<String> {
    Ok(format!(
        "netsuke_version: 1.0.0\nmacros:\n  - signature: {}\n    body: {}\ntargets: []\n",
        serde_json::to_string(signature)?,
        serde_json::to_string(body)?,
    ))
}

/// Text that closes the wrapper would run at registration, so it is refused.
/// The reopened declaration reuses the macro name, which defeats any check
/// that only counts the names the template exports.
#[rstest]
#[case::body_adds_a_loop(
    "greet()",
    "{% endmacro %}{% for i in range(3) %}{% endfor %}{% macro greet() %}"
)]
#[case::body_adds_output("greet()", "{% endmacro %}{{ 'x' * 3 }}{% macro other() %}")]
#[case::signature_adds_a_loop(
    "greet() %}{% endmacro %}{% for i in range(3) %}{% endfor %}{% macro greet()",
    "hi"
)]
#[case::signature_opens_the_body_early("greet() %}early", "hi")]
#[case::signature_closes_a_print_tag("greet()}}a", "")]
#[case::signature_adds_a_call("greet() other()", "hi")]
#[case::signature_closes_a_call_block(
    "greet() x() %}{% endcall %}{% for i in range(3) %}{% endfor %}{% call()",
    "hi"
)]
#[case::signature_hides_the_tag_end("greet()%}}a", "")]
fn macro_fields_cannot_leave_the_declaration(
    #[case] signature: &str,
    #[case] body: &str,
) -> Result<()> {
    let yaml = manifest_with_macro(signature, body)?;
    let error = from_str_with_limits(&yaml, ManifestBudgetLimits::default())
        .expect_err("fields that leave the declaration must be rejected");
    let detail = format!("{error:#}");
    ensure!(
        detail.contains("syntax error"),
        "the refusal should be a template syntax error: {detail}"
    );
    Ok(())
}

/// Delimiters that the engine reads as data, and balanced blocks, stay legal.
#[rstest]
#[case::raw_block("greet()", "{% raw %}{% endmacro %}{% endraw %}")]
#[case::string_literal("greet()", "{{ '{% endmacro %}' }}")]
#[case::comment("greet()", "{# {% endmacro %} #}hi")]
#[case::several_blocks(
    "greet(items)",
    "{% for i in items %}{{ i }}{% endfor %}{% if items %}y{% endif %}"
)]
#[case::nested_macro("greet()", "{% macro inner() %}hi{% endmacro %}{{ inner() }}")]
#[case::trimmed_edges("greet()", "{%- if true -%} hi {%- endif -%}")]
#[case::delimiters_in_a_default("greet(a, b='%}', c=[1, 2], )", "{{ b }}")]
#[case::operator_as_a_parameter("greet(not='unused')", "hello")]
#[case::keywords_as_parameters("greet(in, if=1, )", "hello")]
#[case::braces_in_a_default("greet(a='}}', b={'k': {}})", "{{ a }}")]
fn self_contained_macro_fields_are_accepted(
    #[case] signature: &str,
    #[case] body: &str,
) -> Result<()> {
    let yaml = manifest_with_macro(signature, body)?;
    from_str_with_limits(&yaml, ManifestBudgetLimits::default())
        .with_context(|| format!("{signature} with {body} must register"))?;
    Ok(())
}
