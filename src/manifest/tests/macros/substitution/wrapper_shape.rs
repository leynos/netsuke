//! Snapshots of the generated wrapper source and the rebound prelude.
//!
//! The generator is deterministic, so these inline snapshots pin the exact
//! template text a reviewer would otherwise have to reconstruct from the
//! installer. Each is paired with the semantic assertions in `rebinding` and
//! `call_shapes`.

use anyhow::Result as AnyResult;
use rstest::rstest;

use super::support::{RecordingObserver, install_ok, observer, spy};
use super::{Probe, counting_probe, definition, prelude};
use crate::manifest::jinja_macros::{CallerStyle, CapturedMacro, wrapper_source};

/// Build one captured target for a wrapper snapshot.
fn target(
    template: &str,
    macro_name: &str,
    arguments: &[&str],
    caller: CallerStyle,
) -> CapturedMacro {
    CapturedMacro {
        template: template.to_owned(),
        macro_name: macro_name.to_owned(),
        arguments: arguments.iter().map(|name| (*name).to_owned()).collect(),
        caller,
    }
}

/// A wrapper over a target with no parameters and no caller.
#[test]
fn wrapper_without_parameters_observes_and_delegates() {
    let source = wrapper_source(
        "ping",
        &target("__manifest_macro_0_ping", "ping", &[], CallerStyle::None),
    );
    insta::assert_snapshot!(source, @r#"{% from '__manifest_macro_0_ping' import ping as __netsuke_double_target_ping %}
{% macro ping() %}
{%- do __netsuke_double_observe('ping', [], false) -%}
{{ __netsuke_double_target_ping() }}
{%- endmacro %}"#);
}

/// A wrapper over a target with one parameter.
#[test]
fn wrapper_with_parameters_observes_and_delegates() {
    let source = wrapper_source(
        "greet",
        &target(
            "__manifest_macro_0_greet",
            "greet",
            &["name"],
            CallerStyle::None,
        ),
    );
    insta::assert_snapshot!(source, @r#"{% from '__manifest_macro_0_greet' import greet as __netsuke_double_target_greet %}
{% macro greet(name) %}
{%- do __netsuke_double_observe('greet', [name], false) -%}
{{ __netsuke_double_target_greet(name) }}
{%- endmacro %}"#);
}

/// A wrapper over a target that references an implicit `caller`.
#[test]
fn wrapper_forwarding_an_implicit_caller() {
    let source = wrapper_source(
        "decorate",
        &target(
            "__manifest_macro_2_decorate",
            "decorate",
            &["prefix"],
            CallerStyle::Referenced,
        ),
    );
    insta::assert_snapshot!(source, @r#"{% from '__manifest_macro_2_decorate' import decorate as __netsuke_double_target_decorate %}
{% macro decorate(prefix) %}
{%- do __netsuke_double_observe('decorate', [prefix], caller is defined) -%}
{{ __netsuke_double_target_decorate(prefix, caller=caller) }}
{%- endmacro %}"#);
}

/// A wrapper over a target that declares `caller` as a parameter.
#[test]
fn wrapper_forwarding_a_declared_caller() {
    let source = wrapper_source(
        "wrap",
        &target(
            "__manifest_macro_3_wrap",
            "wrap",
            &["prefix", "caller"],
            CallerStyle::Declared,
        ),
    );
    insta::assert_snapshot!(source, @r#"{% from '__manifest_macro_3_wrap' import wrap as __netsuke_double_target_wrap %}
{% macro wrap(prefix, caller) %}
{%- do __netsuke_double_observe('wrap', [prefix, ('<caller>' if caller is defined else caller)], caller is defined) -%}
{{ __netsuke_double_target_wrap(prefix, caller) }}
{%- endmacro %}"#);
}

/// A wrapper whose stand-in exports a differently named macro.
#[test]
fn wrapper_over_a_differently_named_stand_in() {
    let source = wrapper_source(
        "greet",
        &target(
            "__netsuke_double_stand_in_0_greet",
            "stub",
            &["who"],
            CallerStyle::None,
        ),
    );
    insta::assert_snapshot!(source, @r#"{% from '__netsuke_double_stand_in_0_greet' import stub as __netsuke_double_target_greet %}
{% macro greet(who) %}
{%- do __netsuke_double_observe('greet', [who], false) -%}
{{ __netsuke_double_target_greet(who) }}
{%- endmacro %}"#);
}

/// A mixed rebinding keeps unselected records and rewrites duplicates in place.
#[rstest]
fn rebound_prelude_snapshot_keeps_positions(
    observer: RecordingObserver,
    counting_probe: Probe,
) -> AnyResult<()> {
    let definitions = [
        definition("m()", "first"),
        definition("mm()", "middle"),
        definition("m()", "last"),
    ];
    let installed = install_ok(&definitions, &[spy("m")], &observer, &counting_probe)?;
    let text = prelude(&installed.installed).unwrap_or_default();

    insta::assert_snapshot!(text, @r#"{% from '__netsuke_double_wrapper_0_m' import m %}{% from '__manifest_macro_1_mm' import mm %}{% from '__netsuke_double_wrapper_2_m' import m %}"#);
    Ok(())
}
