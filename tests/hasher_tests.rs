//! Tests for action hashing utilities.

use anyhow::{Result, ensure};
use netsuke::ast::{CommandIsolation, Recipe, StringOrList};
use netsuke::hasher::ActionHasher;
use netsuke::ir::Action;
use rstest::rstest;

#[rstest]
#[case(
    Action {
        recipe: Recipe::Command {
            command: "echo".into(),
            isolation: CommandIsolation::Shared,
        },
        description: Some("desc".into()),
        depfile: Some("$out.d".into()),
        deps_format: Some("gcc".into()),
        pool: None,
        restat: false,
        names_hidden_output: false,
    },
    "0fe3670f0746dcec34768df158d814ac099e416b6045e7e213d0aabd6aa761cb"
)]
#[case(
    Action {
        recipe: Recipe::Rule { rule: StringOrList::List(vec!["a".into(), "b".into()]) },
        description: None,
        depfile: None,
        deps_format: None,
        pool: None,
        restat: true,
        names_hidden_output: false,
    },
    "9b0289f92ea0e374eecdaf50c8c9080547635aaff38d07fe2a278af6894c3207"
)]
#[case(
    Action {
        recipe: Recipe::Command {
            command: StringOrList::String(String::new()),
            isolation: CommandIsolation::Shared,
        },
        description: None,
        depfile: None,
        deps_format: None,
        pool: None,
        restat: false,
        names_hidden_output: false,
    },
    "9733343b512253e636fbacfea40ef4f5771d49409fcda026aec7c7ce2f5405ec"
)]
#[case(
    Action {
        recipe: Recipe::Rule { rule: StringOrList::List(vec![]) },
        description: None,
        depfile: None,
        deps_format: None,
        pool: None,
        restat: false,
        names_hidden_output: false,
    },
    "9b53c477668394e59eca5b34416ef7ad7fb5799ca96dd283e81d7acda6c56006"
)]
#[case(
    Action {
        recipe: Recipe::Command {
            command: "特殊字符!@#$%^&*()".into(),
            isolation: CommandIsolation::Shared,
        },
        description: Some("desc\nwith\nnewlines".into()),
        depfile: Some(String::new()),
        deps_format: None,
        pool: None,
        restat: false,
        names_hidden_output: false,
    },
    "57023b1c00f7daf410d3d2077346e38014d3612c278aadef73a8484c94bdcb77"
)]
// Order of rule names influences the digest.
#[case(
    Action {
        recipe: Recipe::Rule { rule: StringOrList::List(vec!["b".into(), "a".into()]) },
        description: None,
        depfile: None,
        deps_format: None,
        pool: None,
        restat: true,
        names_hidden_output: false,
    },
    "d5f1a262a95b75db3a7a79a5855eb27b6b430833e7ba93538502a16ebd03f50b"
)]
fn hash_action_is_stable(#[case] action: Action, #[case] expected: &str) -> Result<()> {
    let digest = ActionHasher::hash(&action)?;
    ensure!(
        digest == expected,
        "unexpected digest: expected {expected}, got {digest}"
    );
    Ok(())
}

#[test]
fn isolated_command_list_has_a_distinct_action_hash() -> Result<()> {
    let shared = Action {
        recipe: Recipe::Command {
            command: StringOrList::List(vec!["cargo fmt".into()]),
            isolation: CommandIsolation::Shared,
        },
        description: None,
        depfile: None,
        deps_format: None,
        pool: None,
        restat: false,
        names_hidden_output: false,
    };
    let isolated = Action {
        recipe: Recipe::Command {
            command: StringOrList::List(vec!["cargo fmt".into()]),
            isolation: CommandIsolation::Isolated,
        },
        description: None,
        depfile: None,
        deps_format: None,
        pool: None,
        restat: false,
        names_hidden_output: false,
    };

    ensure!(
        ActionHasher::hash(&shared)? != ActionHasher::hash(&isolated)?,
        "action identity must include an isolated command-list mode"
    );
    Ok(())
}

#[test]
fn naming_the_hidden_output_has_a_distinct_action_hash() -> Result<()> {
    let default = Action {
        recipe: Recipe::Command {
            command: "cc -MF \"$NETSUKE_PHONY_OUT.d\" -o build/out src/out.c".into(),
            isolation: CommandIsolation::Shared,
        },
        description: None,
        depfile: Some("deps.d".into()),
        deps_format: None,
        pool: None,
        restat: false,
        names_hidden_output: false,
    };
    let opted_in = Action {
        names_hidden_output: true,
        ..default.clone()
    };

    ensure!(
        ActionHasher::hash(&default)? != ActionHasher::hash(&opted_in)?,
        "an action that names its hidden output must not deduplicate against \
         one that does not, because the two emit different commands"
    );
    Ok(())
}
