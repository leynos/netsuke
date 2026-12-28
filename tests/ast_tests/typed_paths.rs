//! Field paths reported for typed failures from the production loader.
//!
//! Serde buffers flattened and untagged values, then deserializes them outside
//! the path tracker. These cases hold each recipe field and string-or-list
//! element to the exact path and cause.

use anyhow::{Context, Result, ensure};
use netsuke::manifest;
use proptest::prelude::*;
use rstest::rstest;
use test_support::{fluent::normalize_fluent_isolates, localizer::locale_localizer};

/// Prefix of the structure message for a manifest loaded from a string.
const PREFIX: &str = "Manifest structure error in Netsukefile: ";

/// Load `body` and return the path and cause named by the structure message.
///
/// # Errors
///
/// Return an error if the manifest loads or fails outside typed conversion.
fn structure_details(body: &str) -> Result<String> {
    let _locale = locale_localizer("en-US");
    let yaml = format!("netsuke_version: '1.0.0'\n{body}\n");
    let Err(error) = manifest::from_str(&yaml) else {
        anyhow::bail!("the manifest should be rejected: {yaml}");
    };
    error
        .chain()
        .map(|link| normalize_fluent_isolates(&link.to_string()))
        .find_map(|text| text.strip_prefix(PREFIX).map(str::to_owned))
        .with_context(|| format!("no structure error in {error:#}"))
}

/// Spell one manifest holding a single `section` entry with `fields`.
fn entry(section: &str, fields: &str) -> String {
    let targets = if section == "targets" {
        ""
    } else {
        "\ntargets: []"
    };
    format!("{section}: [{{name: a, {fields}}}]{targets}")
}

/// Name the recipe field that holds a value of the wrong type.
#[rstest]
#[case::command("command", "42", "a string or a list of strings")]
#[case::script("script", "42", "a string")]
#[case::rule("rule", "42", "a string or a list of strings")]
#[case::command_isolation("command_isolation", "42", "string or map")]
fn wrong_recipe_field_type_names_the_field(
    #[values("rules", "targets", "actions")] section: &str,
    #[case] field: &str,
    #[case] value: &str,
    #[case] expected: &str,
) -> Result<()> {
    let details = structure_details(&entry(section, &format!("{field}: {value}")))?;
    let cause = format!("invalid type: integer `{value}`, expected {expected}");
    let want = format!("{section}[0].{field}: {cause}");
    ensure!(details == want, "expected {want:?}, got {details:?}");
    Ok(())
}

/// Name the list element that is not a string.
#[rstest]
#[case::rule_command("rules", "command: [ok, 5]", "rules[0].command[1]")]
#[case::rule_rule("rules", "rule: [ok, 5]", "rules[0].rule[1]")]
#[case::target_command("targets", "command: [ok, 5]", "targets[0].command[1]")]
#[case::target_rule("targets", "rule: [ok, 5]", "targets[0].rule[1]")]
#[case::target_sources("targets", "command: x, sources: [ok, 5]", "targets[0].sources[1]")]
#[case::target_deps("targets", "command: x, deps: [ok, 5]", "targets[0].deps[1]")]
#[case::target_order_only(
    "targets",
    "command: x, order_only_deps: [ok, 5]",
    "targets[0].order_only_deps[1]"
)]
#[case::action_command("actions", "command: [ok, 5]", "actions[0].command[1]")]
#[case::action_deps("actions", "command: x, deps: [ok, 5]", "actions[0].deps[1]")]
fn bad_list_element_names_its_index(
    #[case] section: &str,
    #[case] fields: &str,
    #[case] path: &str,
) -> Result<()> {
    let details = structure_details(&entry(section, fields))?;
    let want = format!("{path}: invalid type: integer `5`, expected a string");
    ensure!(details == want, "expected {want:?}, got {details:?}");
    Ok(())
}

/// Name the mode whose payload is not empty, but the field when the mapping
/// itself is wrong.
#[rstest]
#[case::sequence_payload("{shared: [5]}", ".shared: invalid type: sequence, expected unit")]
#[case::map_payload("{isolated: {a: 1}}", ".isolated: invalid type: map, expected unit")]
#[case::scalar_payload("{shared: 5}", ".shared: invalid type: integer `5`, expected unit")]
#[case::no_mode("{}", ": invalid value: map, expected map with a single key")]
#[case::two_modes(
    "{isolated: ~, shared: ~}",
    ": invalid value: map, expected map with a single key"
)]
#[case::unknown_mode(
    "{other: ~}",
    ": unknown variant `other`, expected `shared` or `isolated`"
)]
fn wrong_isolation_mapping_names_the_mode_or_field(
    #[values("rules", "targets", "actions")] section: &str,
    #[case] mapping: &str,
    #[case] tail: &str,
) -> Result<()> {
    let fields = format!("command: [echo], command_isolation: {mapping}");
    let details = structure_details(&entry(section, &fields))?;
    let want = format!("{section}[0].command_isolation{tail}");
    ensure!(details == want, "expected {want:?}, got {details:?}");
    Ok(())
}

/// Name the bad element of a `name` list, and keep the `phony` control.
#[rstest]
#[case::target_name(
    "targets: [{name: [ok, 5], command: x}]",
    "targets[0].name[1]: invalid type: integer `5`, expected a string"
)]
#[case::action_name(
    "actions: [{name: [ok, 5], command: x}]\ntargets: []",
    "actions[0].name[1]: invalid type: integer `5`, expected a string"
)]
#[case::phony_control(
    "targets: [{name: a, command: x, phony: 7}]",
    "targets[0].phony: invalid type: integer `7`, expected a boolean"
)]
fn name_elements_and_plain_fields_keep_their_paths(
    #[case] body: &str,
    #[case] want: &str,
) -> Result<()> {
    let details = structure_details(body)?;
    ensure!(details == want, "expected {want:?}, got {details:?}");
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    /// The reported index is the bad element's, whatever the list length.
    #[test]
    fn bad_element_index_is_reported(
        (length, bad) in (1_usize..24).prop_flat_map(|length| (Just(length), 0..length)),
    ) {
        let items: Vec<&str> = (0..length)
            .map(|index| if index == bad { "5" } else { "ok" })
            .collect();
        let fields = format!("command: x, sources: [{}]", items.join(", "));
        let details = structure_details(&entry("targets", &fields))
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        prop_assert_eq!(
            details,
            format!("targets[0].sources[{bad}]: invalid type: integer `5`, expected a string")
        );
    }
}
