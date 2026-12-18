//! Contracts for the command, configuration, workflow, and Rust examples in
//! the v0.1.0 migration guide.
//!
//! Commands and configuration files are run through the current binary where
//! that is hermetic. Examples that install software or need Windows are bound
//! instead to the source that owns the fact they state: the users' guide
//! example they repeat, the Makefile, the composite action, or the constant in
//! the runner. The Rust examples are compiled by the doctest hook in
//! `test_support/src/lib.rs`; this module holds the fence tags that hook relies on.

use super::documentation_example_assertions::assert_success;
use super::documentation_examples::{documented_example, manifest_workspace};
use anyhow::{Context, Result, ensure};
use rstest::rstest;
use serde_yaml::Value;
use tempfile::tempdir;
use test_support::fs as test_fs;
use test_support::netsuke::{NetsukeRun, run_netsuke_in, run_netsuke_in_with_env};

const CANDIDATE_ACTION: &str =
    include_str!("../../.github/actions/install-release-candidate/action.yml");
const CANDIDATE_ACTION_USE: &str = "leynos/netsuke/.github/actions/install-release-candidate@";
const DOCTEST_HOST: &str = include_str!("../../test_support/src/lib.rs");
const MAKEFILE: &str = include_str!("../../Makefile");
const RECIPE_SHELL_SOURCE: &str = include_str!("../../src/runner/recipe_shell/mod.rs");
const ACCEPTED_MANIFEST: &str = "migration-schema-after";

/// Identifiers of the command, configuration, workflow, and Rust examples.
pub const EXAMPLE_IDS: &[&str] = &[
    "migration-beta1-install-posix",
    "migration-beta1-install-powershell",
    "migration-blocklist-after",
    "migration-blocklist-before",
    "migration-crates-io-install",
    "migration-env-policy-config",
    "migration-env-policy-environment",
    "migration-help-targets",
    "migration-install-build-tools",
    "migration-release-candidate-steps",
    "migration-rust-action-key-after",
    "migration-rust-action-key-before",
    "migration-rust-invalid-command-after",
    "migration-rust-invalid-command-before",
    "migration-rust-request-after",
    "migration-rust-request-before",
    "migration-windows-bash-route",
    "migration-windows-help-install",
];

/// Run `netsuke generate` with a documented example as the project file.
///
/// The array rule binds the discovered `.netsuke.toml`, not a file an operator
/// names with `--config`, so the example is written where discovery finds it.
///
/// # Errors
///
/// Returns an error when the example or workspace cannot be prepared, or the
/// binary cannot be started.
fn generate_with_project_config(example_id: &str) -> Result<NetsukeRun> {
    let example = documented_example(example_id)?;
    ensure!(
        example.language == "toml",
        "{example_id} should be a TOML fence, got '{}'",
        example.language
    );
    let workspace = manifest_workspace(ACCEPTED_MANIFEST)?;
    test_fs::write(workspace.path().join(".netsuke.toml"), example.body)
        .with_context(|| format!("write project configuration for {example_id}"))?;
    run_netsuke_in(workspace.path(), &["--progress", "never", "generate"])
}

/// The migration guide must repeat the users' guide example it summarizes.
#[rstest]
#[case("migration-crates-io-install", "guide-crates-io-install")]
#[case("migration-windows-help-install", "guide-windows-help-install")]
fn migration_example_repeats_the_users_guide(
    #[case] migration_id: &str,
    #[case] guide_id: &str,
) -> Result<()> {
    let migration = documented_example(migration_id)?;
    let guide = documented_example(guide_id)?;
    ensure!(
        migration.language == guide.language,
        "{migration_id} and {guide_id} should share a fence language"
    );
    for line in migration.body.lines() {
        ensure!(
            guide.body.lines().any(|guide_line| guide_line == line),
            "{migration_id} line is absent from {guide_id}: {line}"
        );
    }
    Ok(())
}

/// The historical beta1 commands must keep every pin beta1 needs.
#[rstest]
#[case(
    "migration-beta1-install-posix",
    "sh",
    "RUSTFLAGS=-Zpolonius=next cargo "
)]
#[case(
    "migration-beta1-install-powershell",
    "powershell",
    "$env:RUSTFLAGS = \"-Zpolonius=next\"\n"
)]
fn beta1_install_example_keeps_its_pins(
    #[case] example_id: &str,
    #[case] language: &str,
    #[case] polonius_flag: &str,
) -> Result<()> {
    let example = documented_example(example_id)?;
    ensure!(
        example.language == language,
        "{example_id} should be a {language} fence"
    );
    for needle in [
        "rustup toolchain install nightly-2026-06-25\n",
        "cargo +nightly-2026-06-25 install netsuke-build --version 0.1.0-beta1 --locked\n",
        polonius_flag,
    ] {
        ensure!(
            example.body.contains(needle),
            "{example_id} should contain: {needle}"
        );
    }
    Ok(())
}

/// The build-tools example must name a target and variable the Makefile owns.
#[test]
fn build_tools_example_matches_the_makefile() -> Result<()> {
    let example = documented_example("migration-install-build-tools")?;
    ensure!(
        example.body.starts_with("make install-build-tools\n"),
        "the example should run the build-tools target first"
    );
    ensure!(
        MAKEFILE
            .lines()
            .any(|line| line.starts_with("install-build-tools:")),
        "the Makefile should define install-build-tools"
    );
    ensure!(
        example
            .body
            .contains("${BUILD_TOOLS_PREFIX:-$HOME/.local}/bin")
            && MAKEFILE
                .lines()
                .any(|line| line == "BUILD_TOOLS_PREFIX ?= $(HOME)/.local"),
        "the example's PATH entry should follow the Makefile's default prefix"
    );
    Ok(())
}

/// The candidate-install steps must satisfy the composite action's interface.
#[test]
fn release_candidate_steps_match_the_action() -> Result<()> {
    let example = documented_example("migration-release-candidate-steps")?;
    let steps: Value =
        serde_yaml::from_str(&example.body).context("parse documented workflow steps")?;
    let action: Value = serde_yaml::from_str(CANDIDATE_ACTION).context("parse action.yml")?;
    let install = steps.get(0).context("the example should hold steps")?;
    let uses = install.get("uses").and_then(Value::as_str);
    ensure!(
        uses.is_some_and(|target| target.starts_with(CANDIDATE_ACTION_USE)),
        "the first step should use the install-release-candidate action, got {uses:?}"
    );
    let supplied = install
        .get("with")
        .and_then(Value::as_mapping)
        .context("the install step should pass inputs")?;
    let inputs = action
        .get("inputs")
        .and_then(Value::as_mapping)
        .context("action.yml should declare inputs")?;
    for name in supplied.keys() {
        ensure!(
            inputs.contains_key(name),
            "the action declares no input named {name:?}"
        );
    }
    for (name, declaration) in inputs {
        let is_required = declaration.get("required").and_then(Value::as_bool) == Some(true);
        ensure!(
            !is_required || supplied.contains_key(name),
            "the example omits the required input {name:?}"
        );
    }
    let expected_version = supplied.get("expected-version").and_then(Value::as_str);
    ensure!(
        expected_version == Some(env!("CARGO_PKG_VERSION")),
        "the example should expect this release, got {expected_version:?}"
    );
    let reads_step_output = example.body.contains("${{ steps.netsuke.outputs.binary }}")
        && install.get("id").and_then(Value::as_str) == Some("netsuke");
    let declares_output = action
        .get("outputs")
        .and_then(|outputs| outputs.get("binary"))
        .is_some();
    ensure!(
        reads_step_output && declares_output,
        "the gate step should read the binary output the action declares"
    );
    Ok(())
}

/// The Bash-route example must set the variable the runner actually reads.
#[test]
fn windows_bash_route_names_the_runner_variable() -> Result<()> {
    let example = documented_example("migration-windows-bash-route")?;
    ensure!(
        example
            .body
            .contains("$env:NETSUKE_WINDOWS_SHELL = \"bash\"\n"),
        "the example should select the Bash route"
    );
    ensure!(
        RECIPE_SHELL_SOURCE.contains("const WINDOWS_SHELL_ENV: &str = \"NETSUKE_WINDOWS_SHELL\";"),
        "the runner should read NETSUKE_WINDOWS_SHELL"
    );
    Ok(())
}

/// The array-valued project blocklist must load exactly as the guide writes it.
#[test]
fn array_blocklist_is_accepted() -> Result<()> {
    let run = generate_with_project_config("migration-blocklist-after")?;
    assert_success(&run, "the array-valued project blocklist")
}

/// The non-array blocklist must be refused rather than read as empty.
#[test]
fn non_array_blocklist_is_refused() -> Result<()> {
    let run = generate_with_project_config("migration-blocklist-before")?;
    ensure!(
        !run.success && run.stderr.contains("env_block_var"),
        "a non-array blocklist should fail to load and name the key; stderr:\n{}",
        run.stderr
    );
    Ok(())
}

/// Variables the documented policy must admit or deny, and which it is.
///
/// The example allows `PACKAGE_REGISTRY_TOKEN` and blocks `GITHUB_TOKEN`; an
/// active allowlist also denies every name it does not list. A value that was
/// accepted but parsed as something other than these lists fails one of them.
const POLICY_OUTCOMES: &[(&str, bool)] = &[
    ("PACKAGE_REGISTRY_TOKEN", true),
    ("GITHUB_TOKEN", false),
    ("UNLISTED_NAME", false),
];

/// Assert that a policy source admits exactly the names the guide says it does.
///
/// Each probe renders a manifest that reads one variable, with `arguments`,
/// `variables`, and an optional operator configuration supplying the policy.
/// The configuration is selected with `--config` because allow entries in a
/// discovered project file are quarantined, so they would grant nothing.
///
/// # Errors
///
/// Returns an error when a probe cannot run or its outcome contradicts
/// `POLICY_OUTCOMES`.
fn assert_policy_outcomes(
    arguments: &[&str],
    variables: &[(&str, &str)],
    operator_config: Option<&str>,
) -> Result<()> {
    for &(name, is_admitted) in POLICY_OUTCOMES {
        let workspace = tempdir().context("create policy probe workspace")?;
        let manifest = format!(
            "netsuke_version: \"1.0.0\"\ntargets:\n  - name: probe\n    command: echo {{{{ env(\"{name}\") }}}}\n"
        );
        test_fs::write(workspace.path().join("Netsukefile"), manifest)
            .context("write policy probe manifest")?;
        let config_path = workspace.path().join("operator.toml");
        let mut probe_arguments = Vec::new();
        if let Some(config) = operator_config {
            test_fs::write(&config_path, config).context("write policy probe configuration")?;
            let config_argument = config_path
                .to_str()
                .context("temporary config path should be UTF-8")?;
            probe_arguments.extend(["--config", config_argument]);
        }
        probe_arguments.extend_from_slice(arguments);
        let mut environment = variables.to_vec();
        environment.push((name, "probe-value"));
        let run = run_netsuke_in_with_env(workspace.path(), &probe_arguments, &environment)?;
        ensure!(
            run.success == is_admitted,
            "reading {name} should {}; stderr:\n{}",
            if is_admitted { "succeed" } else { "be denied" },
            run.stderr
        );
    }
    Ok(())
}

/// The configuration-file spelling must produce the policy the guide states.
#[test]
fn env_policy_config_example_applies_the_policy() -> Result<()> {
    let example = documented_example("migration-env-policy-config")?;
    assert_policy_outcomes(
        &["--progress", "never", "generate"],
        &[],
        Some(&example.body),
    )
}

/// The environment and flag spellings must produce the policy the guide states.
///
/// The fence is shell text, so its `export NAME='value'` lines and its
/// `netsuke` line are read here and handed to a child process directly.
#[test]
fn env_policy_environment_example_applies_the_policy() -> Result<()> {
    let example = documented_example("migration-env-policy-environment")?;
    let mut variables = Vec::new();
    let mut arguments = Vec::new();
    for line in example.body.lines() {
        if let Some(assignment) = line.strip_prefix("export ") {
            let (name, quoted) = assignment
                .split_once('=')
                .with_context(|| format!("export line should assign a value: {line}"))?;
            let value = quoted
                .strip_prefix('\'')
                .and_then(|rest| rest.strip_suffix('\''))
                .with_context(|| format!("export value should be single-quoted: {line}"))?;
            variables.push((name, value));
        } else if let Some(flags) = line.strip_prefix("netsuke ") {
            arguments.extend(flags.split(' '));
        } else {
            anyhow::bail!("unexpected line in the environment example: {line}");
        }
    }
    ensure!(
        variables.len() == 2 && arguments.len() == 4,
        "the example should set two variables and pass two flags"
    );
    arguments.extend(["--progress", "never", "generate"]);
    assert_policy_outcomes(&arguments, &variables, None)
}

/// The documented help command must list the manifest's targets.
#[test]
fn help_targets_example_lists_targets() -> Result<()> {
    let example = documented_example("migration-help-targets")?;
    let arguments = example
        .body
        .trim_end()
        .strip_prefix("netsuke ")
        .context("the example should invoke netsuke")?
        .split(' ')
        .collect::<Vec<_>>();
    let workspace = manifest_workspace(ACCEPTED_MANIFEST)?;
    let run = run_netsuke_in(workspace.path(), &arguments)?;
    assert_success(&run, "netsuke help targets")?;
    ensure!(
        run.stdout.contains("hello"),
        "target help should list the manifest's target; stdout:\n{}",
        run.stdout
    );
    Ok(())
}

/// The Rust fences must carry the tags the doctest hook compiles them under.
///
/// An "after" example tagged `no_run` must compile; a "before" example that
/// uses a removed name must be tagged `compile_fail`. Without the hook the
/// tags would be decoration, so its presence is asserted too.
#[rstest]
#[case("migration-rust-request-before", "rust,compile_fail")]
#[case("migration-rust-request-after", "rust,no_run")]
#[case("migration-rust-invalid-command-before", "rust,compile_fail")]
#[case("migration-rust-invalid-command-after", "rust,no_run")]
#[case("migration-rust-action-key-before", "rust,no_run")]
#[case("migration-rust-action-key-after", "rust,no_run")]
fn rust_example_is_compiled_by_the_doctest_hook(
    #[case] example_id: &str,
    #[case] language: &str,
) -> Result<()> {
    let example = documented_example(example_id)?;
    ensure!(
        example.language == language,
        "{example_id} should be tagged '{language}', got '{}'",
        example.language
    );
    ensure!(
        DOCTEST_HOST.contains("#[doc = include_str!(\"../../docs/v0-1-0-migration-guide.md\")]"),
        "test_support should compile the migration guide's Rust examples as doctests"
    );
    Ok(())
}
