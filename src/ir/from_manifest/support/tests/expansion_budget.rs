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
use anyhow::Result as AnyResult;
use rstest::rstest;

/// Render a manifest and lower it under one delayed-expansion ceiling.
fn lower_with_shell_and_limit(
    yaml: &str,
    shell: RecipeShell,
    limit: usize,
) -> AnyResult<BuildGraph> {
    let manifest = manifest::from_str(yaml)?;
    Ok(BuildGraph::from_manifest_for_shell_with_limits(
        &manifest,
        shell,
        &crate::manifest::ManifestBudgetLimits {
            rendered_manifest_bytes: limit,
            ..crate::manifest::ManifestBudgetLimits::default()
        },
    )?)
}

/// Render a manifest and lower it under one POSIX delayed-expansion ceiling.
fn lower_with_expansion_limit(yaml: &str, limit: usize) -> AnyResult<BuildGraph> {
    lower_with_shell_and_limit(yaml, RecipeShell::Posix, limit)
}

/// Assert that an expansion equal to the ceiling is admitted.
fn assert_exact_ceiling_admitted(yaml: &str, shell: RecipeShell, limit: usize) {
    let graph = lower_with_shell_and_limit(yaml, shell, limit)
        .expect("an expansion equal to the ceiling must be admitted");
    assert_eq!(
        graph.actions.len(),
        1,
        "the admitted expansion must register its action"
    );
}

/// Assert that lowering refused the expansion at the expected ceiling.
fn assert_budget_exceeded(result: AnyResult<BuildGraph>, expected_limit: usize, context: &str) {
    let expected_ceiling =
        u64::try_from(expected_limit).expect("a test budget ceiling must fit u64");
    let error = result.expect_err("delayed binding expansion must exceed the ceiling");
    let ir_error = error
        .downcast_ref::<IrGenError>()
        .expect("lowering must fail with an IR error");
    assert!(
        matches!(
            ir_error,
            IrGenError::RecipeExpansionBudgetExceeded { limit, .. }
                if *limit == expected_ceiling
        ),
        "unexpected error for {context} at a {expected_ceiling}-byte ceiling: {ir_error:?}"
    );
}

/// One manifest shape and the ceiling below its aggregate expansion.
#[derive(Clone, Copy, Debug)]
struct AggregateCase {
    /// Name the aggregate boundary the case exercises.
    description: &'static str,
    /// Manifest source that splits the expansion across the boundary.
    yaml: &'static str,
    /// Ceiling below the case's aggregate binding bytes.
    limit: usize,
}

/// A charge spans every command entry, target, and action in one lowering pass.
#[rstest]
#[case::repeated_markers(AggregateCase {
    description: "two markers in one command",
    yaml: concat!(
        "netsuke_version: '1.0.0'\n",
        "targets:\n",
        "  - name: out.txt\n",
        "    sources: [a]\n",
        "    command: 'echo {{ ins }} {{ ins }}'\n",
    ),
    limit: 1,
})]
#[case::command_list(AggregateCase {
    description: "two command-list entries",
    yaml: concat!(
        "netsuke_version: '1.0.0'\n",
        "targets:\n",
        "  - name: out.txt\n",
        "    sources: [a]\n",
        "    command:\n",
        "      - 'echo {{ ins }}'\n",
        "      - 'echo {{ ins }}'\n",
    ),
    limit: 1,
})]
#[case::shared_rule(AggregateCase {
    description: "two targets sharing a rule",
    yaml: concat!(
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
    ),
    limit: 5,
})]
#[case::equivalent_actions(AggregateCase {
    description: "two equivalent actions",
    yaml: concat!(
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
    ),
    limit: 1,
})]
#[case::mixed_markers(AggregateCase {
    description: "both marker kinds repeated in one command",
    yaml: concat!(
        "netsuke_version: '1.0.0'\n",
        "targets:\n",
        "  - name: out\n",
        "    sources: [a]\n",
        "    command: 'cp {{ ins }} {{ ins }} {{ outs }} {{ outs }}'\n",
    ),
    limit: 7,
})]
fn expansion_budget_is_aggregate_across_recipes(#[case] case: AggregateCase) {
    assert_budget_exceeded(
        lower_with_expansion_limit(case.yaml, case.limit),
        case.limit,
        case.description,
    );
}

/// A charge equal to the remaining allowance must be admitted.
#[rstest]
#[case::scalar_command(
    concat!(
        "netsuke_version: '1.0.0'\n",
        "targets:\n",
        "  - name: out.txt\n",
        "    sources: [a]\n",
        "    command: 'echo {{ ins }} {{ ins }}'\n",
    ),
    RecipeShell::Posix,
    2
)]
#[case::command_list(
    concat!(
        "netsuke_version: '1.0.0'\n",
        "targets:\n",
        "  - name: out\n",
        "    sources: [a]\n",
        "    command:\n",
        "      - 'echo {{ ins }}'\n",
        "      - 'echo {{ ins }}'\n",
    ),
    RecipeShell::Posix,
    2
)]
#[case::posix_script(
    concat!(
        "netsuke_version: '1.0.0'\n",
        "targets:\n",
        "  - name: out\n",
        "    sources: [a]\n",
        "    script: 'echo {{ ins }} {{ outs }}'\n",
    ),
    RecipeShell::Posix,
    4
)]
#[case::heredoc_delimiter(
    concat!(
        "netsuke_version: '1.0.0'\n",
        "targets:\n",
        "  - name: out\n",
        "    script: |\n",
        "      cat <<{{ outs }}\n",
        "      body\n",
        "      out\n",
    ),
    RecipeShell::Posix,
    3
)]
#[case::power_shell_command(
    concat!(
        "netsuke_version: '1.0.0'\n",
        "targets:\n",
        "  - name: out\n",
        "    sources: [a]\n",
        "    command: 'Write-Output {{ ins }}'\n",
    ),
    RecipeShell::PowerShell,
    3
)]
#[case::power_shell_script(
    concat!(
        "netsuke_version: '1.0.0'\n",
        "targets:\n",
        "  - name: out\n",
        "    script: 'Write-Output {{ outs }}'\n",
    ),
    RecipeShell::PowerShell,
    5
)]
#[case::shared_power_shell_list(
    concat!(
        "netsuke_version: '1.0.0'\n",
        "targets:\n",
        "  - name: out\n",
        "    sources: [a]\n",
        "    command:\n",
        "      - 'Write-Output {{ ins }}'\n",
        "      - 'Write-Output {{ ins }}'\n",
    ),
    RecipeShell::PowerShell,
    6
)]
#[case::mixed_markers(
    concat!(
        "netsuke_version: '1.0.0'\n",
        "targets:\n",
        "  - name: out\n",
        "    sources: [a]\n",
        "    command: 'cp {{ ins }} {{ ins }} {{ outs }} {{ outs }}'\n",
    ),
    RecipeShell::Posix,
    8
)]
fn exact_ceiling_admits_the_expansion(
    #[case] yaml: &str,
    #[case] shell: RecipeShell,
    #[case] limit: usize,
) {
    assert_exact_ceiling_admitted(yaml, shell, limit);
}

/// A normal POSIX script append is charged before it can pass the ceiling.
#[test]
fn posix_script_rejects_an_expansion_over_the_ceiling() {
    let yaml = concat!(
        "netsuke_version: '1.0.0'\n",
        "targets:\n",
        "  - name: out\n",
        "    sources: [a, b]\n",
        "    script: 'echo {{ ins }} {{ ins }} {{ ins }}'\n",
    );
    assert_budget_exceeded(
        lower_with_expansion_limit(yaml, 8),
        8,
        "a POSIX script over its ceiling",
    );
}

/// The shared PowerShell list path charges every entry against one ceiling.
#[test]
fn shared_power_shell_list_rejects_one_byte_over_its_aggregate() {
    let yaml = concat!(
        "netsuke_version: '1.0.0'\n",
        "targets:\n",
        "  - name: out\n",
        "    sources: [a]\n",
        "    command:\n",
        "      - 'Write-Output {{ ins }}'\n",
        "      - 'Write-Output {{ ins }}'\n",
    );
    assert_budget_exceeded(
        lower_with_shell_and_limit(yaml, RecipeShell::PowerShell, 5),
        5,
        "a shared PowerShell list one byte over its aggregate",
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
            budget: &mut budget,
        },
    )
    .expect("shell-safe command list should lower");
    assert_eq!(
        binding_preparations(),
        1,
        "all entries in one recipe must reuse one prepared input/output binding set"
    );
}
