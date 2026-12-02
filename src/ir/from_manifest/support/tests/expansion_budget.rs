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
use proptest::prelude::*;
use rstest::rstest;
use std::fmt::Write as _;

/// Manifest repeating the input marker in one scalar command.
const REPEATED_INS: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/src/test_data/expansion_budget/repeated_ins.yml"
));
/// Manifest with two command-list entries that each use the input marker.
const COMMAND_LIST: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/src/test_data/expansion_budget/command_list.yml"
));
/// Manifest with two targets sharing one rule and distinct outputs.
const SHARED_RULE: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/src/test_data/expansion_budget/shared_rule.yml"
));
/// Manifest with two targets resolving to the same action.
const EQUIVALENT_ACTIONS: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/src/test_data/expansion_budget/equivalent_actions.yml"
));
/// Manifest repeating both marker kinds in one command.
const MIXED_MARKERS: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/src/test_data/expansion_budget/mixed_markers.yml"
));
/// Manifest whose POSIX script uses both marker kinds.
const POSIX_SCRIPT: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/src/test_data/expansion_budget/posix_script.yml"
));
/// Manifest whose heredoc delimiter uses the output marker.
const HEREDOC_DELIMITER: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/src/test_data/expansion_budget/heredoc_delimiter.yml"
));
/// Manifest with a PowerShell command using the input marker.
const POWER_SHELL_COMMAND: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/src/test_data/expansion_budget/power_shell_command.yml"
));
/// Manifest with a PowerShell script using the output marker.
const POWER_SHELL_SCRIPT: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/src/test_data/expansion_budget/power_shell_script.yml"
));
/// Manifest with a shared PowerShell command list using the input marker twice.
const SHARED_POWER_SHELL_LIST: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/src/test_data/expansion_budget/shared_power_shell_list.yml"
));
/// Manifest whose POSIX script expansion exceeds a small ceiling.
const POSIX_SCRIPT_OVER_CEILING: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/src/test_data/expansion_budget/posix_script_over_ceiling.yml"
));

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
    yaml: REPEATED_INS,
    limit: 1,
})]
#[case::command_list(AggregateCase {
    description: "two command-list entries",
    yaml: COMMAND_LIST,
    limit: 1,
})]
#[case::shared_rule(AggregateCase {
    description: "two targets sharing a rule",
    yaml: SHARED_RULE,
    limit: 5,
})]
#[case::equivalent_actions(AggregateCase {
    description: "two equivalent actions",
    yaml: EQUIVALENT_ACTIONS,
    limit: 1,
})]
#[case::mixed_markers(AggregateCase {
    description: "both marker kinds repeated in one command",
    yaml: MIXED_MARKERS,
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
#[case::scalar_command(REPEATED_INS, RecipeShell::Posix, 2)]
#[case::command_list(COMMAND_LIST, RecipeShell::Posix, 2)]
#[case::posix_script(POSIX_SCRIPT, RecipeShell::Posix, 4)]
#[case::heredoc_delimiter(HEREDOC_DELIMITER, RecipeShell::Posix, 3)]
#[case::power_shell_command(POWER_SHELL_COMMAND, RecipeShell::PowerShell, 3)]
#[case::power_shell_script(POWER_SHELL_SCRIPT, RecipeShell::PowerShell, 5)]
#[case::shared_power_shell_list(SHARED_POWER_SHELL_LIST, RecipeShell::PowerShell, 6)]
#[case::mixed_markers(MIXED_MARKERS, RecipeShell::Posix, 8)]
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
    assert_budget_exceeded(
        lower_with_expansion_limit(POSIX_SCRIPT_OVER_CEILING, 8),
        8,
        "a POSIX script over its ceiling",
    );
}

/// The shared PowerShell list path charges every entry against one ceiling.
#[test]
fn shared_power_shell_list_rejects_one_byte_over_its_aggregate() {
    assert_budget_exceeded(
        lower_with_shell_and_limit(SHARED_POWER_SHELL_LIST, RecipeShell::PowerShell, 5),
        5,
        "a shared PowerShell list one byte over its aggregate",
    );
}

/// Build a manifest whose targets each repeat an input marker.
fn generated_manifest(targets: usize, markers: usize, path_bytes: usize) -> String {
    let mut yaml = String::from("netsuke_version: 1.0.0\ntargets:\n");
    for index in 0..targets {
        let input = format!("in-{index}-{}", "a".repeat(path_bytes.saturating_sub(5)));
        let repeated_markers = std::iter::repeat_n("{{ ins }}", markers)
            .collect::<Vec<_>>()
            .join(" ");
        writeln!(
            yaml,
            concat!(
                "  - name: out-{index}.txt\n",
                "    sources: {input}\n",
                "    command: 'echo {repeated_markers}'",
            ),
            index = index,
            input = input,
            repeated_markers = repeated_markers,
        )
        .expect("writing to a String cannot fail");
    }
    yaml
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 48, ..ProptestConfig::default() })]

    /// Lowering admits a generated manifest exactly when its bindings fit.
    ///
    /// Every target contributes one source path per repeated `{{ ins }}`
    /// marker, so the aggregate binding bytes are the target count, marker
    /// count, and path length multiplied together.
    #[test]
    fn generated_manifests_are_admitted_exactly_when_binding_bytes_fit(
        targets in 1usize..=3,
        markers in 0usize..=3,
        path_bytes in 5usize..=16,
        limit in 0usize..=144,
    ) {
        let yaml = generated_manifest(targets, markers, path_bytes);
        let binding_bytes = targets * markers * path_bytes;
        match lower_with_expansion_limit(&yaml, limit) {
            Ok(_) => prop_assert!(
                binding_bytes <= limit,
                "a {binding_bytes}-byte expansion was admitted under a {limit}-byte ceiling"
            ),
            Err(error) => {
                prop_assert!(
                    binding_bytes > limit,
                    "a {binding_bytes}-byte expansion was refused under a {limit}-byte ceiling: {error:?}"
                );
                let ir_error = error
                    .downcast_ref::<IrGenError>()
                    .expect("lowering must fail with an IR error");
                prop_assert!(
                    matches!(
                        ir_error,
                        IrGenError::RecipeExpansionBudgetExceeded { limit: reported, .. }
                            if *reported == u64::try_from(limit).expect("a limit fits u64")
                    ),
                    "a refusal must report the configured ceiling {limit}: {ir_error:?}"
                );
            }
        }
    }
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
