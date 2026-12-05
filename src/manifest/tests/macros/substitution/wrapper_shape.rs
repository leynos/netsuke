//! Exact-source pinning of generated wrappers and the rebound prelude.
//!
//! The generator is deterministic, so these expected strings pin the template
//! text a reviewer would otherwise have to reconstruct from the installer.
//! Each is paired with the semantic assertions in `rebinding` and
//! `call_shapes`. The five wrapper shapes share one table so the cases differ
//! only in their inputs; the rebound prelude stays an inline `insta` snapshot.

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

/// One generated-wrapper shape and its exact expected source.
struct WrapperShape {
    /// Public name the wrapper binds.
    public_name: &'static str,
    /// Template that exports the target.
    template: &'static str,
    /// Target macro name.
    macro_name: &'static str,
    /// Target parameters in declaration order.
    arguments: &'static [&'static str],
    /// How the target accepts call blocks.
    caller: CallerStyle,
    /// Exact expected wrapper source.
    expected: &'static str,
}

/// The five wrapper shapes the spike must generate correctly.
fn wrapper_shapes() -> Vec<WrapperShape> {
    vec![
        WrapperShape {
            public_name: "ping",
            template: "__manifest_macro_0_ping",
            macro_name: "ping",
            arguments: &[],
            caller: CallerStyle::None,
            expected: r"{% from '__manifest_macro_0_ping' import ping as __netsuke_double_target_ping %}
{% macro ping() %}
{%- do __netsuke_double_observe('ping', [], false) -%}
{{ __netsuke_double_target_ping() }}
{%- endmacro %}",
        },
        WrapperShape {
            public_name: "greet",
            template: "__manifest_macro_0_greet",
            macro_name: "greet",
            arguments: &["name"],
            caller: CallerStyle::None,
            expected: r"{% from '__manifest_macro_0_greet' import greet as __netsuke_double_target_greet %}
{% macro greet(name) %}
{%- do __netsuke_double_observe('greet', [name], false) -%}
{{ __netsuke_double_target_greet(name) }}
{%- endmacro %}",
        },
        WrapperShape {
            public_name: "decorate",
            template: "__manifest_macro_2_decorate",
            macro_name: "decorate",
            arguments: &["prefix"],
            caller: CallerStyle::Referenced,
            expected: r"{% from '__manifest_macro_2_decorate' import decorate as __netsuke_double_target_decorate %}
{% macro decorate(prefix) %}
{%- do __netsuke_double_observe('decorate', [prefix], caller is defined) -%}
{{ __netsuke_double_target_decorate(prefix, caller=caller) }}
{%- endmacro %}",
        },
        WrapperShape {
            public_name: "wrap",
            template: "__manifest_macro_3_wrap",
            macro_name: "wrap",
            arguments: &["prefix", "caller"],
            caller: CallerStyle::Declared,
            expected: r"{% from '__manifest_macro_3_wrap' import wrap as __netsuke_double_target_wrap %}
{% macro wrap(prefix, caller) %}
{%- do __netsuke_double_observe('wrap', [prefix, ('<caller>' if caller is defined else caller)], caller is defined) -%}
{{ __netsuke_double_target_wrap(prefix, caller) }}
{%- endmacro %}",
        },
        WrapperShape {
            public_name: "greet",
            template: "__netsuke_double_stand_in_0_greet",
            macro_name: "stub",
            arguments: &["who"],
            caller: CallerStyle::None,
            expected: r"{% from '__netsuke_double_stand_in_0_greet' import stub as __netsuke_double_target_greet %}
{% macro greet(who) %}
{%- do __netsuke_double_observe('greet', [who], false) -%}
{{ __netsuke_double_target_greet(who) }}
{%- endmacro %}",
        },
    ]
}

/// Every generated wrapper shape matches its exact expected source.
#[test]
fn generated_wrapper_shapes_are_stable() {
    for shape in wrapper_shapes() {
        let captured = target(
            shape.template,
            shape.macro_name,
            shape.arguments,
            shape.caller,
        );
        let source = wrapper_source(shape.public_name, &captured);
        assert_eq!(
            source, shape.expected,
            "wrapper for {} changed",
            shape.public_name
        );
    }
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
