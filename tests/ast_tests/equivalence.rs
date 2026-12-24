//! Old-versus-new acceptance and value equivalence for manifest entries.
//!
//! The hand-written deserializers exist only to keep Serde's field path, so
//! both entry points (a JSON value, as the loader uses, and `serde_saphyr`)
//! must accept exactly what the former derives accepted, with the same result.

use netsuke::ast::{Rule, StringOrList, Target};
use proptest::prelude::*;
use rstest::rstest;
use serde::{Serialize, de::DeserializeOwned};
use serde_json::{Map, Value, json};

use super::legacy_shapes::{LegacyRule, LegacyStringOrList, LegacyTarget};

/// Reduce a parse outcome to what a caller can observe on success.
fn observed<T: Serialize, E>(outcome: Result<T, E>) -> Option<Value> {
    outcome
        .ok()
        .and_then(|parsed| serde_json::to_value(parsed).ok())
}

/// Compare the two shapes on `yaml` through `serde_saphyr`.
fn yaml_outcomes<New, Old>(yaml: &str) -> (Option<Value>, Option<Value>)
where
    New: DeserializeOwned + Serialize,
    Old: DeserializeOwned + Serialize,
{
    (
        observed(serde_saphyr::from_str::<New>(yaml)),
        observed(serde_saphyr::from_str::<Old>(yaml)),
    )
}

/// Compare the two shapes on `value` through both entry points.
fn check_equivalent<New, Old>(value: &Value) -> Result<(), TestCaseError>
where
    New: DeserializeOwned + Serialize,
    Old: DeserializeOwned + Serialize,
{
    let new = observed(serde_json::from_value::<New>(value.clone()));
    let old = observed(serde_json::from_value::<Old>(value.clone()));
    prop_assert_eq!(new, old, "JSON value {}", value);
    let (new_yaml, old_yaml) = yaml_outcomes::<New, Old>(&value.to_string());
    prop_assert_eq!(new_yaml, old_yaml, "YAML {}", value);
    Ok(())
}

/// Generate the values a manifest field may be handed, mostly well formed.
fn field_value() -> impl Strategy<Value = Value> {
    let scalar = prop_oneof![
        Just(Value::Null),
        any::<bool>().prop_map(Value::from),
        (-3_i64..3).prop_map(Value::from),
        Just(json!(1.5)),
        prop::sample::select(vec![
            "", " ", "x", "42", "null", "shared", "isolated", "batch"
        ])
        .prop_map(Value::from),
    ];
    let wrapped = scalar.clone();
    prop_oneof![
        4 => scalar.clone(),
        2 => prop::collection::vec("[a-z]{0,3}".prop_map(Value::from), 0..4)
            .prop_map(Value::from),
        1 => prop::collection::vec(scalar.clone(), 0..4).prop_map(Value::from),
        1 => Just(json!({})),
        1 => prop::sample::select(vec!["shared", "isolated", "k"])
            .prop_flat_map(move |key| {
                wrapped.clone().prop_map(move |inner| json!({ (key): inner }))
            }),
        1 => Just(json!({ "shared": {} })),
    ]
}

/// Generate an entry: usually a mapping of known and unknown fields.
fn entry_value() -> impl Strategy<Value = Value> {
    let extra_fields = prop::sample::subsequence(
        vec![
            "command",
            "script",
            "rule",
            "command_isolation",
            "description",
            "sources",
            "deps",
            "order_only_deps",
            "dependency_order",
            "vars",
            "phony",
            "always",
            "console",
            "conditional",
            "bogus",
        ],
        0..5,
    );
    let mapping = (prop::option::weighted(0.9, field_value()), extra_fields)
        .prop_flat_map(|(name, keys)| {
            let values = prop::collection::vec(field_value(), keys.len());
            (Just(name), Just(keys), values)
        })
        .prop_map(|(name, keys, values)| {
            let mut entry = Map::new();
            if let Some(present) = name {
                entry.insert("name".to_owned(), present);
            }
            for (key, value) in keys.into_iter().zip(values) {
                entry.insert(key.to_owned(), value);
            }
            Value::Object(entry)
        });
    prop_oneof![
        9 => mapping,
        1 => field_value(),
        1 => prop::collection::vec(field_value(), 0..5).prop_map(Value::from),
    ]
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(2048))]

    /// The visitor accepts and builds what the untagged derive did.
    #[test]
    fn string_or_list_matches_the_former_derive(value in field_value()) {
        check_equivalent::<StringOrList, LegacyStringOrList>(&value)?;
    }

    /// `Rule` accepts and builds what the flattening derive did.
    #[test]
    fn rule_matches_the_former_derive(value in entry_value()) {
        check_equivalent::<Rule, LegacyRule>(&value)?;
    }

    /// `Target` accepts and builds what the flattening derive did.
    #[test]
    fn target_matches_the_former_derive(value in entry_value()) {
        check_equivalent::<Target, LegacyTarget>(&value)?;
    }
}

/// Spell values the ways only YAML can.
const YAML_SPELLINGS: &[&str] = &[
    "",
    "~",
    "null",
    "Null",
    "NULL",
    "true",
    "True",
    "yes",
    "on",
    "off",
    "n",
    "42",
    "-0",
    "0x1F",
    "0o17",
    "0b11",
    "1_000",
    "1.0",
    "1e3",
    ".nan",
    ".inf",
    "2024-01-01",
    "shared",
    "\"~\"",
    "\"null\"",
    "'42'",
    "!!str 42",
    "!!str null",
    "!!int 4",
    "!!null x",
    "!!bool yes",
    "!!float 1",
    "!!binary aGk=",
    "!!seq [a]",
    "{shared: ~}",
    "{shared: {}}",
    "{shared: []}",
    "{isolated: null}",
    "|-\n      text",
    ">\n      text",
    "&anchor a",
    "[]",
    "[[a]]",
    "{}",
];

/// Cover spellings only YAML has, in every field whose decoding changed.
///
/// A typed deserializer may coerce a plain scalar that a buffered one types
/// first, so each spelling is tried bare and as a list element. Custom tags
/// are the one deliberate difference, pinned in `custom_tags`.
#[rstest]
fn yaml_only_spellings_match_the_former_derives(
    #[values(
        "name",
        "command",
        "script",
        "rule",
        "command_isolation",
        "sources",
        "deps",
        "order_only_deps"
    )]
    field: &str,
) {
    let companion = if matches!(field, "command" | "script" | "rule") {
        ""
    } else {
        "\ncommand: [x]"
    };
    let name = if field == "name" { "" } else { "\nname: a" };
    for spelling in YAML_SPELLINGS {
        let documents = [
            format!("{field}: {spelling}{companion}{name}\n"),
            format!("{field}:\n  - {spelling}{companion}{name}\n"),
        ];
        for yaml in documents {
            let (new, old) = yaml_outcomes::<Target, LegacyTarget>(&yaml);
            assert_eq!(new, old, "target from {yaml:?}");
            let (new_rule, old_rule) = yaml_outcomes::<Rule, LegacyRule>(&yaml);
            assert_eq!(new_rule, old_rule, "rule from {yaml:?}");
        }
    }
}

/// Keep these tags on `command_isolation` reading as they always have.
///
/// The mode-named `!isolated` differs, and is pinned in `custom_tags`.
#[rstest]
fn tagged_isolation_matches_the_former_derives(
    #[values("!custom x", "!shared x", "!shared", "!custom [a]")] spelling: &str,
) {
    let yaml = format!("name: a\ncommand: [x]\ncommand_isolation: {spelling}\n");
    let (new, old) = yaml_outcomes::<Target, LegacyTarget>(&yaml);
    assert_eq!(new, old, "target from {yaml:?}");
}

/// Reject a positional sequence, which only a non-flattened derive accepts.
#[rstest]
#[case::rule(json!(["a", "echo", null, null, null, null]))]
#[case::target(json!([["a"], "echo", null, null, null]))]
fn positional_entries_stay_rejected(#[case] value: Value) {
    assert!(
        serde_json::from_value::<Rule>(value.clone()).is_err(),
        "rule accepted {value}"
    );
    assert!(
        serde_json::from_value::<Target>(value.clone()).is_err(),
        "target accepted {value}"
    );
}
