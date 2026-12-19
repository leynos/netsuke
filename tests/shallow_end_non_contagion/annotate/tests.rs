//! Cases for the manifest annotator.
//!
//! The annotator's contract is that it adds exactly one declaration to exactly
//! one node, so a case asserts the added key and the absence of any other change.
//! The command-isolation case also shows the scalar-to-list rewrite, which is
//! that opt-in's own declaration rather than a neighbour's.

use super::{NodeKind, OptIn, annotate};
use anyhow::{Context, Result, ensure};
use rstest::rstest;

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

#[rstest]
#[case(OptIn::Console, "console")]
#[case(OptIn::Always, "always")]
#[case(OptIn::OrderOnlyDeps, "order_only_deps")]
#[case(OptIn::DependencyOrderSerial, "dependency_order")]
fn annotating_a_target_adds_one_key(#[case] opt_in: OptIn, #[case] key: &str) -> Result<()> {
    let annotated = annotate(BASE, NodeKind::Target, "shout.txt", opt_in)?;
    let parsed: serde_yaml::Value = serde_yaml::from_str(&annotated)?;
    let targets = parsed
        .get("targets")
        .and_then(serde_yaml::Value::as_sequence)
        .context("targets list")?;

    let shout = targets
        .iter()
        .find(|entry| entry.get("name") == Some(&serde_yaml::Value::String("shout.txt".to_owned())))
        .context("shout.txt")?;
    ensure!(
        shout.get(key) == Some(&opt_in.value()),
        "annotating shout.txt should add {key} = {:?}",
        opt_in.value()
    );
    let greeting = targets
        .iter()
        .find(|entry| {
            entry.get("name") == Some(&serde_yaml::Value::String("greeting.txt".to_owned()))
        })
        .context("greeting.txt")?;
    ensure!(
        greeting.get(key).is_none(),
        "annotating shout.txt must not add {key} to greeting.txt"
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
    let parsed: serde_yaml::Value = serde_yaml::from_str(&annotated)?;
    let targets = parsed
        .get("targets")
        .and_then(serde_yaml::Value::as_sequence)
        .context("targets list")?;
    let shout = targets
        .iter()
        .find(|entry| entry.get("name") == Some(&serde_yaml::Value::String("shout.txt".to_owned())))
        .context("shout.txt")?;

    let command = shout
        .get("command")
        .and_then(serde_yaml::Value::as_sequence)
        .context("a command list")?;
    ensure!(
        command.len() == 1,
        "the scalar command should become one list element, got {command:?}"
    );
    ensure!(
        shout.get("command_isolation") == Some(&serde_yaml::Value::String("isolated".to_owned())),
        "the opt-in should add command_isolation: isolated"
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
