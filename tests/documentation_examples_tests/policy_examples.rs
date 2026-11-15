//! Behavioural contracts for the users' guide policy and file-reading examples.
//!
//! These examples configure what a manifest may read. Registering their
//! identifiers proves only that the fences exist, so each is applied here as
//! written and the access it grants or refuses is observed.

use super::*;

/// The diagnostic `env()` raises when the access policy refuses a name.
const BLOCKED: &str = "Access to an environment variable is blocked.";

/// Write a manifest whose only recipe echoes one Jinja expression.
fn expression_workspace(expression: &str) -> Result<tempfile::TempDir> {
    let workspace = tempfile::tempdir().context("create expression workspace")?;
    let manifest = format!(
        concat!(
            "netsuke_version: \"1.0.0\"\n",
            "targets:\n",
            "  - name: out.txt\n",
            "    command: \"echo {expression} > out.txt\"\n",
        ),
        expression = expression
    );
    test_fs::write(workspace.path().join("Netsukefile"), manifest)
        .context("write expression manifest")?;
    Ok(workspace)
}

/// Report whether `generate` succeeded, returning the output that explains it.
fn generate_outcome(
    workspace: &Path,
    args: &[&str],
    environment: &[(&str, &str)],
) -> Result<(bool, String)> {
    let mut arguments = vec!["--json", "--locale", "en-US"];
    arguments.extend_from_slice(args);
    arguments.push("generate");
    let run = run_netsuke_in_with_env(workspace, &arguments, environment)?;
    let output = if run.success { run.stdout } else { run.stderr };
    Ok((run.success, normalize_fluent_isolates(&output)))
}

/// Assert the documented policy: `CI` readable, a blocked and an unlisted name refused.
fn assert_documented_environment_policy(
    args: &[&str],
    policy_environment: &[(&str, &str)],
    context: &str,
) -> Result<()> {
    let mut environment = vec![("CI", "yes"), ("GITHUB_TOKEN", "secret"), ("LANG", "C")];
    environment.extend_from_slice(policy_environment);

    let allowed = expression_workspace("{{ env('CI') }}")?;
    let (success, output) = generate_outcome(allowed.path(), args, &environment)?;
    ensure!(
        success && output.contains("echo yes > out.txt"),
        "{context}: an allowed variable should be readable, got:\n{output}"
    );

    for refused in ["GITHUB_TOKEN", "LANG"] {
        let workspace = expression_workspace(&format!("{{{{ env('{refused}') }}}}"))?;
        let (was_read, refusal) = generate_outcome(workspace.path(), args, &environment)?;
        ensure!(
            !was_read && refusal.contains(BLOCKED),
            "{context}: {refused} should be refused by the policy, got:\n{refusal}"
        );
    }
    Ok(())
}

#[test]
fn environment_policy_file_example_restricts_env_lookups() -> Result<()> {
    let example = documented_example("guide-manifest-environment-policy")?;
    ensure!(
        example.language == "toml",
        "the policy file example should be TOML"
    );
    let config_directory = tempfile::tempdir().context("create policy config directory")?;
    let config_path = config_directory.path().join("policy.toml");
    test_fs::write(&config_path, example.body).context("write documented policy file")?;
    let config = config_path
        .to_str()
        .context("temporary policy path should be UTF-8")?;
    assert_documented_environment_policy(&["--config", config], &[], "policy file")
}

#[test]
fn environment_policy_cli_example_restricts_env_lookups() -> Result<()> {
    let example = documented_example("guide-manifest-environment-policy-cli")?;
    let command = example.body.replace("\\\n", " ");
    let mut words = command.split_whitespace();
    ensure!(
        words.next() == Some("netsuke"),
        "the CLI policy example should invoke netsuke"
    );
    let arguments = words.collect::<Vec<_>>();
    assert_documented_environment_policy(&arguments, &[], "policy flags")
}

#[test]
fn environment_policy_variable_example_restricts_env_lookups() -> Result<()> {
    let example = documented_example("guide-manifest-environment-policy-env")?;
    let mut assignments = Vec::new();
    for line in example.body.lines() {
        let (name, quoted) = line
            .split_once('=')
            .with_context(|| format!("policy variable line should assign a value: {line}"))?;
        let value = quoted
            .strip_prefix('\'')
            .and_then(|rest| rest.strip_suffix('\''))
            .with_context(|| format!("policy variable value should be single-quoted: {line}"))?;
        assignments.push((name, value));
    }
    ensure!(
        assignments.len() == 2,
        "the example should set the allow and block variables"
    );
    assert_documented_environment_policy(&[], &assignments, "policy variables")
}

/// The `max_bytes` example narrows the read budget for that one call.
#[rstest]
#[case::within_the_limit(512, true)]
#[case::over_the_limit(2048, false)]
fn file_max_bytes_example_bounds_one_read(
    #[case] file_bytes: usize,
    #[case] expect_success: bool,
) -> Result<()> {
    let example = documented_example("guide-file-max-bytes-expression")?;
    ensure!(
        example.body == "{{ 'fixtures/big.bin' | hash(max_bytes=1024) }}\n",
        "the max_bytes example drifted"
    );
    let workspace = expression_workspace(example.body.trim_end())?;
    test_fs::create_dir(workspace.path().join("fixtures"))?;
    test_fs::write(
        workspace.path().join("fixtures/big.bin"),
        vec![0_u8; file_bytes],
    )?;
    let (success, output) = generate_outcome(workspace.path(), &[], &[])?;
    ensure!(
        success == expect_success,
        "a {file_bytes}-byte file under max_bytes=1024 should {}, got:\n{output}",
        if expect_success {
            "be hashed"
        } else {
            "be refused"
        }
    );
    if !expect_success {
        ensure!(
            output.contains("exceeded the read limit of 1024 bytes"),
            "the refusal should name the narrowed limit, got:\n{output}"
        );
    }
    Ok(())
}

/// The `follow_symlinks` example reads through a link the default refuses.
#[cfg(unix)]
#[test]
fn file_follow_symlinks_example_reads_through_a_sibling_link() -> Result<()> {
    let example = documented_example("guide-file-follow-symlinks-expression")?;
    ensure!(
        example.body == "{{ 'generated/version.txt' | contents(follow_symlinks=true) }}\n",
        "the follow_symlinks example drifted"
    );
    let populate = |workspace: &Path| -> Result<()> {
        test_fs::create_dir(workspace.join("generated"))?;
        test_fs::write(workspace.join("generated/real.txt"), "1.2.3")?;
        test_fs::symlink("real.txt", workspace.join("generated/version.txt"))
            .context("link the version file to its sibling")
    };

    let following = expression_workspace(example.body.trim_end())?;
    populate(following.path())?;
    let (success, output) = generate_outcome(following.path(), &[], &[])?;
    ensure!(
        success && output.contains("echo 1.2.3 > out.txt"),
        "the documented expression should read through the link, got:\n{output}"
    );

    let refusing = expression_workspace("{{ 'generated/version.txt' | contents }}")?;
    populate(refusing.path())?;
    let (was_read, refusal) = generate_outcome(refusing.path(), &[], &[])?;
    ensure!(
        !was_read,
        "without the opt-in a final symlink should be refused, got:\n{refusal}"
    );
    Ok(())
}
