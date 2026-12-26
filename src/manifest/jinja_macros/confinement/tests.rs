//! Property: whatever registers stays inside its declaration.
//!
//! The oracle never consults the confinement check. It initializes the
//! registered template and observes what ran: the output, the exported names,
//! and whether any statement reached a counting global.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use minijinja::Environment;
use minijinja::value::Value;
use proptest::prelude::*;

use crate::manifest::budget::ManifestBudget;
use crate::manifest::jinja_macros::imports::macro_template_name;
use crate::manifest::jinja_macros::register_manifest_macros_with_budget;

/// Text that is harmless wherever a body places it.
const SELF_CONTAINED: &[&str] = &[
    "x",
    " ",
    "\n",
    "'",
    "\"",
    "}",
    "%}",
    "}}",
    "#}",
    "%",
    "-",
    "#",
    "+",
    "endmacro",
    "{# {% endmacro %} #}",
    "{% raw %}{% endmacro %}{% endraw %}",
    "{{ '{% endmacro %}' }}",
    "{% if true %}y{% endif %}",
    "{% for i in probe() %}{% endfor %}",
    "{% do probe() %}",
    "{{ probe() }}",
];

/// Delimiters and openers that only balance by chance.
const LOOSE: &[&str] = &[
    "{",
    "{{",
    "{%",
    "{#",
    "{%-",
    "-%}",
    "raw",
    "{% raw %}",
    "{% endraw %}",
    "{% if true %}",
    "{% endif %}",
    "{% for i in probe() %}",
    "{% endfor %}",
    "{% endmacro %}",
    "{% macro greet() %}",
];

/// Ways an escape can declare a second macro to absorb the closing tag.
const REOPENERS: &[&str] = &[
    "{% macro greet() %}",
    "{% macro other() %}",
    "{%- macro greet(a) -%}",
    "",
];

/// Parameter and tail text placed after `greet(` in a signature.
const SIGNATURE_PARTS: &[&str] = &[
    "a",
    ", ",
    "=",
    "'%}'",
    "1",
    " ",
    "\n",
    ")",
    "(",
    "%}",
    "-%}",
    "}}",
    "%}}",
    "[",
    "]",
    "{% endmacro %}",
    "{% do probe() %}",
    "{% macro greet(",
    " x() %}",
    "{% endcall %}",
    "{% call(",
    "not",
    "#",
    "-",
    "{",
    "}",
];

/// Join up to `most` fragments, favouring the self-contained ones.
fn fragments(most: usize) -> impl Strategy<Value = String> {
    let fragment = prop_oneof![
        6 => prop::sample::select(SELF_CONTAINED),
        1 => prop::sample::select(LOOSE),
    ];
    prop::collection::vec(fragment, 0..=most).prop_map(|parts| parts.concat())
}

/// Generate bodies, some of which try to close and reopen the declaration.
fn bodies() -> impl Strategy<Value = String> {
    prop_oneof![
        3 => fragments(5),
        1 => (fragments(2), fragments(2), prop::sample::select(REOPENERS), fragments(2))
            .prop_map(|(before, escaped, reopen, after)| {
                format!("{before}{{% endmacro %}}{escaped}{reopen}{after}")
            }),
    ]
}

/// Generate signatures for `greet`, most of them well formed.
fn signatures() -> impl Strategy<Value = String> {
    prop_oneof![
        3 => prop::sample::select(&["greet()", "greet(a)", "greet(not=1)", "greet(a, b='%}')"][..])
            .prop_map(str::to_owned),
        1 => prop::collection::vec(prop::sample::select(SIGNATURE_PARTS), 0..=7)
            .prop_map(|parts| format!("greet({}", parts.concat())),
    ]
}

/// Build an environment whose `probe` global counts every call.
fn probing_env(calls: &Arc<AtomicUsize>) -> Environment<'static> {
    let mut env = Environment::new();
    let counter = Arc::clone(calls);
    env.add_function("probe", move || {
        counter.fetch_add(1, Ordering::Relaxed);
        Value::from(Vec::<Value>::new())
    });
    env
}

proptest! {
    /// Registration and re-initialization run nothing beyond the declaration.
    #[test]
    fn registered_definitions_stay_inside_their_declaration(
        signature in signatures(),
        body in bodies(),
    ) {
        let calls = Arc::new(AtomicUsize::new(0));
        let mut env = probing_env(&calls);
        let doc = serde_json::json!({
            "macros": [{ "signature": signature, "body": body }]
        });
        let registered =
            register_manifest_macros_with_budget(&doc, &mut env, &ManifestBudget::default());
        // Proptest fails the run if too few cases register, so the property
        // cannot pass by rejecting everything.
        prop_assume!(registered.is_ok());

        let template = env.get_template(&macro_template_name(0, "greet"))?;
        let captured = template.render_captured(())?;
        prop_assert_eq!(captured.output(), "", "initialization emitted output");
        prop_assert_eq!(captured.state().exports(), vec!["greet"], "exports differ");
        prop_assert_eq!(calls.load(Ordering::Relaxed), 0, "a top-level statement ran");
    }
}
