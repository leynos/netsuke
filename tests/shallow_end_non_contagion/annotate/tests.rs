//! Cases for the manifest annotator.
//!
//! The annotator's contract is that it adds exactly one declaration to exactly
//! one node, so a case asserts the added key and the absence of any other change.
//! The command-isolation case also shows the scalar-to-list rewrite, which is
//! that opt-in's own declaration rather than a neighbour's.

use super::{NodeKind, OptIn, annotate};
use anyhow::{Context, Result, ensure};
use rstest::rstest;
use serde_yaml::Value;

/// A minimal three-node base manifest.
const BASE: &str = concat!(
    "netsuke_version: \"1.0.0\"\n",
    "vars:\n",
    "  greeting: \"Hello\"\n",
    "targets:\n",
    "  - name: greeting.txt\n",
    "    command: \"echo '{{ greeting }}' > greeting.txt\"\n",
    "  - name: shout.txt\n",
    "    sources: greeting.txt\n",
    "    command: \"tr 'a-z' 'A-Z' < {{ ins }} > {{ outs }}\"\n",
);

/// The original `shout.txt` command the annotator must preserve.
const SHOUT_COMMAND: &str = "tr 'a-z' 'A-Z' < {{ ins }} > {{ outs }}";

/// Parse `BASE` as the expected document before one permitted annotation.
fn parsed_base() -> Result<Value> {
    serde_yaml::from_str(BASE).context("parse BASE")
}

/// Return the mutable `shout.txt` mapping in `document`.
fn shout_mapping_mut(document: &mut Value) -> Result<&mut serde_yaml::Mapping> {
    document
        .get_mut("targets")
        .and_then(Value::as_sequence_mut)
        .context("targets list")?
        .iter_mut()
        .find(|entry| entry.get("name") == Some(&Value::String("shout.txt".to_owned())))
        .context("shout.txt")?
        .as_mapping_mut()
        .context("shout.txt mapping")
}

#[rstest]
#[case(OptIn::Console, "console")]
#[case(OptIn::Always, "always")]
#[case(OptIn::OrderOnlyDeps, "order_only_deps")]
#[case(OptIn::DependencyOrderSerial, "dependency_order")]
fn annotating_a_target_adds_one_key(#[case] opt_in: OptIn, #[case] key: &str) -> Result<()> {
    let annotated = annotate(BASE, NodeKind::Target, "shout.txt", opt_in)?;
    let parsed: Value = serde_yaml::from_str(&annotated)?;
    let mut expected = parsed_base()?;
    let expected_shout = shout_mapping_mut(&mut expected)?;
    ensure!(
        expected_shout.get("command") == Some(&Value::String(SHOUT_COMMAND.to_owned())),
        "the expected manifest should retain the original shout.txt command"
    );
    expected_shout.insert(Value::String(key.to_owned()), opt_in.value());

    ensure!(
        parsed == expected,
        "annotating shout.txt should change only {key} on shout.txt; got {parsed:?}, expected {expected:?}"
    );
    Ok(())
}

#[test]
fn command_isolation_rewrites_a_scalar_command_into_a_list() -> Result<()> {
    let annotated = annotate(
        BASE,
        NodeKind::Target,
        "shout.txt",
        OptIn::CommandIsolationIsolated,
    )?;
    let parsed: Value = serde_yaml::from_str(&annotated)?;
    let mut expected = parsed_base()?;
    let expected_shout = shout_mapping_mut(&mut expected)?;
    ensure!(
        expected_shout.get("command") == Some(&Value::String(SHOUT_COMMAND.to_owned())),
        "the expected manifest should retain the original shout.txt command"
    );
    expected_shout.insert(
        Value::String("command".to_owned()),
        Value::Sequence(vec![Value::String(SHOUT_COMMAND.to_owned())]),
    );
    expected_shout.insert(
        Value::String("command_isolation".to_owned()),
        Value::String("isolated".to_owned()),
    );

    ensure!(
        parsed == expected,
        "isolating shout.txt should only wrap its original command and add command_isolation; got {parsed:?}, expected {expected:?}"
    );
    Ok(())
}

#[test]
fn annotating_an_absent_node_is_an_error() {
    let error = annotate(BASE, NodeKind::Target, "missing.txt", OptIn::Console)
        .expect_err("an absent node should fail");
    assert!(
        error.to_string().contains("missing.txt"),
        "the error should name the absent node, got {error}"
    );
}

#[test]
fn annotating_an_action_section_requires_actions() {
    let error = annotate(BASE, NodeKind::Action, "all", OptIn::Console)
        .expect_err("a manifest with no actions should fail");
    assert!(
        error.to_string().contains("actions"),
        "the error should name the missing actions list, got {error}"
    );
}

#[rstest]
fn every_opt_in_has_a_distinct_identifier() {
    let ids: std::collections::BTreeSet<&str> = OptIn::all().iter().map(|opt| opt.id()).collect();
    assert_eq!(
        ids.len(),
        OptIn::all().len(),
        "every opt-in should have a distinct catalogue identifier, got {ids:?}"
    );
}
