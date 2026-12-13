//! Command-list classification cases for the directory rule.
//!
//! A command list resolves to a directory only when every entry is `mkdir`, so
//! an `all`→`any` mutant must be caught here. The helpers keep the fixture
//! construction out of `tests.rs`, which also keeps that module's function
//! argument mix below the string-heavy threshold.

use crate::ast::{CommandIsolation, Recipe, Rule, StringOrList};
use rstest::rstest;

use super::classify::{DirectoryRules, NoScanObserver};

/// Build a rule whose recipe is a command list.
fn list_rule(name: &str, commands: &[&str]) -> Rule {
    Rule {
        name: name.to_owned(),
        recipe: Recipe::Command {
            isolation: CommandIsolation::Shared,
            command: StringOrList::List(
                commands
                    .iter()
                    .map(|command| (*command).to_owned())
                    .collect(),
            ),
        },
        description: None,
    }
}

/// A command list resolves to a directory only when every entry is `mkdir`.
#[rstest]
#[case(&["mkdir -p a", "mkdir -p b"], true)]
#[case(&["mkdir -p a", "stage > out"], false)]
#[case(&[], false)]
fn command_lists_classify_by_all_entries(#[case] commands: &[&str], #[case] expected: bool) {
    let rules = [list_rule("r", commands)];
    let mut observer = NoScanObserver;
    let classified = DirectoryRules::classify(&rules, &mut observer)
        .expect("the derived budget should complete");
    let selector = Recipe::Rule {
        rule: StringOrList::String("r".to_owned()),
    };
    assert_eq!(
        classified.creates_directory(&selector),
        expected,
        "command list {commands:?} should classify as {expected}"
    );
}
