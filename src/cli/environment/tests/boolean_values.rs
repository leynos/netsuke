//! Tests for strict Boolean environment spellings.
//!
//! Top-level `CliConfig` Boolean paths accept `1` and `0`; configuration files
//! keep strict Boolean typing. These tests pin the per-entry decision and prove
//! that non-Boolean paths keep Figment's ordinary scalar parsing.

use super::super::{Value, boolean_paths_from_defaults, normalized_components};
use ortho_config::figment::{Profile, Provider};
use rstest::rstest;

/// Read one environment value through the complete provider boundary.
fn parse(key: &str, value: &str) -> Value {
    let data = super::layer(&[(key, value)])
        .data()
        .expect("a valid environment fixture should parse through the provider");
    let profile = data
        .get(&Profile::Default)
        .expect("provider should emit the default profile");
    let components = normalized_components(key).expect("fixture key should normalize");
    let mut path = components.iter();
    let mut current = profile
        .get(path.next().expect("fixture key should have a component"))
        .expect("provider should emit the fixture key");
    for component in path {
        let Value::Dict(_, nested) = current else {
            panic!("parent component should be a dictionary for {key:?}");
        };
        current = nested
            .get(component)
            .expect("provider should emit every normalized fixture path component");
    }
    current.clone()
}

/// Read the Boolean field names from the serialized CLI defaults.
fn boolean_paths() -> Vec<String> {
    let defaults = ortho_config::sanitize_value(&crate::cli::CliConfig::default())
        .expect("default CLI configuration should serialize");
    boolean_paths_from_defaults(&defaults)
}

/// Every Boolean path accepts exactly the four strict spellings.
#[rstest]
#[case::true_spelling("true", true)]
#[case::false_spelling("false", false)]
#[case::one("1", true)]
#[case::zero("0", false)]
fn boolean_paths_accept_strict_spellings(#[case] raw: &str, #[case] expected: bool) {
    for path in boolean_paths() {
        let key = format!("NETSUKE_{}", path.replace('.', "__").to_ascii_uppercase());
        let parsed = parse(&key, raw);
        assert_eq!(
            parsed,
            Value::from(expected),
            "{key}={raw} should parse as Boolean {expected}",
        );
    }
}

/// Case, whitespace, and non-Boolean text stay raw strings on Boolean paths.
#[rstest]
#[case::capitalized_true("True")]
#[case::upper_true("TRUE")]
#[case::yes("yes")]
#[case::two("2")]
#[case::empty("")]
#[case::surrounded_by_spaces(" 1 ")]
#[case::trailing_space("1 ")]
fn boolean_paths_keep_rejected_spellings_as_strings(#[case] raw: &str) {
    for path in boolean_paths() {
        let key = format!("NETSUKE_{}", path.replace('.', "__").to_ascii_uppercase());
        let parsed = parse(&key, raw);
        assert_eq!(
            parsed.as_str(),
            Some(raw),
            "{key}={raw:?} should remain a raw string for the merge to reject",
        );
    }
}

/// Normalized case and key whitespace still select a Boolean path.
#[rstest]
#[case::lower_case("netsuke_json")]
#[case::surrounding_spaces(" NETSUKE_JSON ")]
fn normalized_aliases_select_the_boolean_path(#[case] key: &str) {
    assert_eq!(
        parse(key, "1"),
        Value::from(true),
        "{key:?} should normalize to the json Boolean path",
    );
}

/// Non-Boolean paths keep Figment's number and array parsing.
#[test]
fn non_boolean_paths_keep_figment_scalar_parsing() {
    assert!(
        matches!(parse("NETSUKE_JOBS", "1"), Value::Num(..)),
        "jobs should remain a number rather than becoming a Boolean",
    );
    assert_eq!(
        parse("NETSUKE_DEFAULT_TARGETS", "hello.txt").as_str(),
        Some("hello.txt"),
        "a scalar list value should remain a string",
    );
    assert_eq!(
        parse("NETSUKE_LOCALE", "TRUE").as_str(),
        Some("TRUE"),
        "a non-Boolean path should retain Figment's case-sensitive scalar parsing",
    );
    assert!(
        matches!(
            parse("NETSUKE_DEFAULT_TARGETS", r#"["hello.txt"]"#),
            Value::Array(..)
        ),
        "a serialized JSON array should remain an array",
    );
}

/// Non-Boolean scalar strings are trimmed by Figment's text parser.
///
/// This asymmetry with a quoted configuration-file value is deliberate and
/// documented: the trim belongs to the environment value parser, not to the
/// policy contract.
#[test]
fn non_boolean_string_values_are_trimmed() {
    assert_eq!(
        parse("NETSUKE_COLOR", " always ").as_str(),
        Some("always"),
        "an unquoted environment scalar should be trimmed before policy parsing",
    );
}

/// A nested path that ends in a Boolean name is not the Boolean field itself.
#[test]
fn nested_boolean_named_paths_are_not_normalized() {
    assert_eq!(
        parse("NETSUKE_CMDS__JSON", "1").to_u128(),
        Some(1),
        "a nested json path should keep its numeric value",
    );
}

/// The provider emits Booleans for top-level Boolean fields in defaults.
#[test]
fn provider_emits_booleans_only_for_boolean_paths() {
    let data = super::layer(&[
        ("NETSUKE_JSON", "1"),
        ("NETSUKE_JOBS", "1"),
        ("NETSUKE_VERBOSE", "yes"),
    ])
    .data()
    .expect("valid entries should produce provider data");
    let defaults = data
        .get(&Profile::Default)
        .expect("provider should emit the default profile");

    assert_eq!(
        defaults.get("json"),
        Some(&Value::from(true)),
        "json should be emitted as a Boolean",
    );
    assert_eq!(
        defaults.get("jobs").and_then(Value::to_u128),
        Some(1),
        "jobs should keep its numeric value",
    );
    assert_eq!(
        defaults.get("verbose").and_then(Value::as_str),
        Some("yes"),
        "a rejected Boolean spelling should remain a raw string",
    );
}

/// Transparent Boolean wrappers and every ordinary Boolean field are discovered.
#[test]
fn serialized_defaults_include_all_boolean_paths() {
    let paths = boolean_paths();
    for expected in [
        "verbose",
        "fetch_default_deny",
        "trust_project_fetch_policy",
        "json",
        "no_input",
    ] {
        assert!(
            paths.iter().any(|path| path == expected),
            "serialized defaults should register Boolean path {expected}"
        );
    }
}

/// Ignore nested Boolean values because environment coercion is top-level only.
#[test]
fn serialized_defaults_do_not_register_nested_booleans() {
    let defaults = serde_json::json!({ "cmds": { "build": { "enabled": false } } });
    assert!(
        boolean_paths_from_defaults(&defaults).is_empty(),
        "nested Boolean fields must not broaden the top-level environment contract"
    );
}
