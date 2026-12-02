//! Regression tests for the delayed path-binding expansion budget.
//!
//! Manifest rendering bounds the template text that carries `{{ ins }}` and
//! `{{ outs }}` markers, but each marker is replaced later by a complete path
//! list. These cases pin that one aggregate ceiling spans every command entry,
//! target, and action, and that a charge is taken before action deduplication.

use super::super::*;

use crate::ir::cmd_interpolate::{binding_preparations, reset_binding_preparations};
use crate::ir::{INS_TOKEN, OUTS_TOKEN};
use crate::manifest;
use crate::recipe_shell::RecipeShell;

/// Render a manifest and lower it under one delayed-expansion ceiling.
fn lower_with_expansion_limit(yaml: &str, limit: usize) -> Result<BuildGraph, IrGenError> {
    let manifest = manifest::from_str(yaml).expect("the regression manifest must parse");
    BuildGraph::from_manifest_for_shell_with_limits(
        &manifest,
        RecipeShell::Posix,
        &crate::manifest::ManifestBudgetLimits {
            rendered_manifest_bytes: limit,
            ..crate::manifest::ManifestBudgetLimits::default()
        },
    )
}

/// Assert that lowering refused the expansion at the expected ceiling.
fn assert_budget_exceeded(result: Result<BuildGraph, IrGenError>, expected_limit: u64) {
    let error = result.expect_err("delayed binding expansion must exceed the ceiling");
    assert!(
        matches!(
            error,
            IrGenError::RecipeExpansionBudgetExceeded { limit, .. }
                if limit == expected_limit
        ),
        "unexpected error for a {expected_limit}-byte ceiling: {error:?}"
    );
}

/// A command that repeats one marker must charge every append.
#[test]
fn repeated_markers_in_one_command_share_one_ceiling() {
    let yaml = concat!(
        "netsuke_version: '1.0.0'\n",
        "targets:\n",
        "  - name: out.txt\n",
        "    sources: [a]\n",
        "    command: 'echo {{ ins }} {{ ins }}'\n",
    );
    assert_budget_exceeded(lower_with_expansion_limit(yaml, 1), 1);
}

/// Command-list entries draw from the same ceiling rather than one per entry.
#[test]
fn command_list_entries_share_one_ceiling() {
    let yaml = concat!(
        "netsuke_version: '1.0.0'\n",
        "targets:\n",
        "  - name: out.txt\n",
        "    sources: [a]\n",
        "    command:\n",
        "      - 'echo {{ ins }}'\n",
        "      - 'echo {{ ins }}'\n",
    );
    assert_budget_exceeded(lower_with_expansion_limit(yaml, 1), 1);
}

/// Two targets sharing a rule draw from the same ceiling.
#[test]
fn targets_sharing_a_rule_share_one_ceiling() {
    let yaml = concat!(
        "netsuke_version: '1.0.0'\n",
        "rules:\n",
        "  - name: copy\n",
        "    command: 'cp {{ ins }} {{ outs }}'\n",
        "targets:\n",
        "  - name: out1\n",
        "    sources: [a]\n",
        "    rule: copy\n",
        "  - name: out2\n",
        "    sources: [b]\n",
        "    rule: copy\n",
    );
    assert_budget_exceeded(lower_with_expansion_limit(yaml, 5), 5);
}

/// Equivalent actions are charged before deduplication.
#[test]
fn equivalent_actions_are_charged_before_deduplication() {
    let yaml = concat!(
        "netsuke_version: '1.0.0'\n",
        "rules:\n",
        "  - name: show\n",
        "    command: 'cat {{ ins }}'\n",
        "targets:\n",
        "  - name: out1\n",
        "    sources: [a]\n",
        "    rule: show\n",
        "  - name: out2\n",
        "    sources: [a]\n",
        "    rule: show\n",
    );
    assert_budget_exceeded(lower_with_expansion_limit(yaml, 1), 1);
}

/// A charge equal to the remaining allowance must be admitted.
#[test]
fn exact_ceiling_admits_the_expansion() {
    let yaml = concat!(
        "netsuke_version: '1.0.0'\n",
        "targets:\n",
        "  - name: out.txt\n",
        "    sources: [a]\n",
        "    command: 'echo {{ ins }} {{ ins }}'\n",
    );
    let graph = lower_with_expansion_limit(yaml, 2)
        .expect("an expansion equal to the ceiling must be admitted");
    assert_eq!(
        graph.actions.len(),
        1,
        "the admitted expansion must register its action"
    );
}

/// One recipe prepares its path bindings once even for many entries.
#[test]
fn large_command_list_prepares_path_bindings_once() {
    reset_binding_preparations();
    let entries = (0..64)
        .map(|index| format!("printf {index} {INS_TOKEN} {OUTS_TOKEN}"))
        .collect();
    let mut actions = IrHashMap::default();
    let mut budget = RecipeExpansionBudget::default();
    register_action(
        &mut actions,
        Recipe::Command {
            command: StringOrList::List(entries),
            isolation: crate::ast::CommandIsolation::Shared,
        },
        None,
        ActionBindings {
            inputs: &[Utf8PathBuf::from("input")],
            outputs: &[Utf8PathBuf::from("output")],
            shell: RecipeShell::Posix,
        },
        &mut budget,
    )
    .expect("shell-safe command list should lower");
    assert_eq!(
        binding_preparations(),
        1,
        "all entries in one recipe must reuse one prepared input/output binding set"
    );
}
