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

/// Build a manifest whose directory target selects a command-list rule.
///
/// The dependent target is the one that must produce a finding, so these cases
/// exercise the rule's target-level behaviour rather than the classifier.
fn command_list_manifest(commands: &[&str]) -> String {
    let list = commands.join(", ");
    format!(
        concat!(
            "netsuke_version: \"1.0.0\"\n",
            "rules:\n",
            "  - name: maker\n",
            "    command: [{list}]\n",
            "targets:\n",
            "  - name: build\n",
            "    rule: maker\n",
            "  - name: build/report.txt\n",
            "    deps: build\n",
            "    command: \"report > {{{{ outs }}}}\"\n",
        ),
        list = list
    )
}

/// A command-list target fires exactly when every entry creates the directory.
///
/// The all-`mkdir` case and the mixed case pin the two target-level outcomes an
/// `all`→`any` mutant would swap. An empty command list is not a valid target
/// recipe — loading rejects it — so the classifier's empty case above is the
/// only place that shape can be observed.
#[rstest]
#[case(&["mkdir -p build", "mkdir -p build/out"], 1)]
#[case(&["mkdir -p build", "stage > build/out"], 0)]
fn a_command_list_target_reports_only_when_every_entry_mkdirs(
    #[case] commands: &[&str],
    #[case] findings: usize,
) {
    let yaml = command_list_manifest(commands);
    crate::assert_lint_fires!(&yaml, "directory-dep-not-order-only", findings);
}
