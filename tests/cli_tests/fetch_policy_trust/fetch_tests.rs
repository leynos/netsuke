//! Exercise production `fetch()` with policy from the child-process merge.

use super::*;
use anyhow::{Context, Result, anyhow, bail, ensure};
use assert_cmd::cargo::cargo_bin_cmd;
use camino::Utf8PathBuf;
use cap_std::{ambient_authority, fs_utf8::Dir};
use minijinja::{Environment, context};
use netsuke::stdlib::StdlibConfig;
use std::io;
use tempfile::tempdir;
use test_support::http::{self, HttpResponse};
use test_support::{fluent::normalize_fluent_isolates, fs as test_fs};

/// Render `fetch()` using the network policy returned by the real CLI merge.
fn render_fetch(cli: &Cli, project: &TempDir, value: &str) -> Result<String> {
    let root = Utf8PathBuf::from_path_buf(project.path().to_path_buf())
        .map_err(|path| anyhow!("project path is not UTF-8: {}", path.display()))?;
    let directory = Dir::open_ambient_dir(&root, ambient_authority())
        .context("open merged project workspace")?;
    let config = StdlibConfig::new(directory)?
        .with_workspace_root_path(root)?
        .with_network_policy(cli.network_policy()?);
    let mut environment = Environment::new();
    netsuke::stdlib::register_with_config(&mut environment, config)
        .context("register stdlib with merged network policy")?;
    environment
        .add_template("fetch", "{{ fetch(url) }}")
        .context("register fetch template")?;
    environment
        .get_template("fetch")
        .context("load fetch template")?
        .render(context!(url => value))
        .context("render fetch template")
}

#[rstest::rstest]
fn project_chain_grants_cannot_reach_a_loopback_server_without_operator_trust() -> Result<()> {
    let (server_url, requests, server) =
        match http::spawn_http_server_expecting_no_requests(HttpResponse::new(200, "secret")) {
            Ok(fixture) => fixture,
            Err(err) if err.kind() == io::ErrorKind::PermissionDenied => return Ok(()),
            Err(err) => bail!("spawn loopback fetch fixture: {err}"),
        };
    let project = tempdir().context("create project workspace")?;
    let merged = merge_fetch_policy_in_project(
        &project,
        &FetchPolicyFileLayers {
            user: Some("fetch_default_deny = true\n"),
            project: Some("extends = \"policy.toml\"\n"),
            project_files: Some(vec![(
                "policy.toml",
                "fetch_allow_scheme = [\"http\"]\nfetch_allow_host = [\"127.0.0.1\"]\n",
            )]),
            ..FetchPolicyFileLayers::default()
        },
        &[],
        &["netsuke"],
    )?;

    let error = render_fetch(&merged, &project, &server_url)
        .expect_err("quarantined project grants must reject the loopback fetch");
    server
        .join()
        .map_err(|panic| anyhow!("loopback server thread panicked: {panic:?}"))?;
    ensure!(
        requests.lines().is_empty(),
        "policy rejection must happen before a loopback request: {:?}",
        requests.lines()
    );
    let error_chain = format!("{error:#}");
    ensure!(
        error_chain.contains("disallowed")
            && error_chain.contains("Scheme")
            && error_chain.contains("not allowed"),
        "fetch should report the scheme policy rejection: {error_chain}"
    );
    Ok(())
}

#[rstest::rstest]
fn operator_trust_allows_project_chain_fetch_to_loopback() -> Result<()> {
    let (server_url, requests, server) =
        match http::spawn_http_server_recording([HttpResponse::new(200, "fetched body")]) {
            Ok(fixture) => fixture,
            Err(err) if err.kind() == io::ErrorKind::PermissionDenied => return Ok(()),
            Err(err) => bail!("spawn loopback fetch fixture: {err}"),
        };
    let project = tempdir().context("create project workspace")?;
    let merged = merge_fetch_policy_in_project(
        &project,
        &FetchPolicyFileLayers {
            user: Some("trust_project_fetch_policy = true\nfetch_default_deny = true\n"),
            project: Some("extends = \"policy.toml\"\n"),
            project_files: Some(vec![(
                "policy.toml",
                "fetch_allow_scheme = [\"http\"]\nfetch_allow_host = [\"127.0.0.1\"]\n",
            )]),
            ..FetchPolicyFileLayers::default()
        },
        &[],
        &["netsuke"],
    )?;

    let body = render_fetch(&merged, &project, &server_url)?;
    server
        .join()
        .map_err(|panic| anyhow!("loopback server thread panicked: {panic:?}"))?;
    ensure!(body == "fetched body", "unexpected fetch body: {body}");
    ensure!(
        requests.lines().len() == 1,
        "trusted fetch must reach the loopback server exactly once: {:?}",
        requests.lines()
    );
    Ok(())
}

/// Run the real binary over a manifest that fetches `url` under `block_rule`.
fn generate_with_block_flag(url: &str, block_rule: &str) -> Result<std::process::Output> {
    let workspace = tempdir().context("create fetch CLI workspace")?;
    test_fs::write(workspace.path().join("operator.toml"), "")?;
    test_fs::write(
        workspace.path().join("Netsukefile"),
        format!(
            concat!(
                "netsuke_version: 1.0.0\n",
                "targets:\n",
                "  - name: fetched\n",
                "    command: \"echo {{{{ fetch('{}') }}}}\"\n",
            ),
            url
        ),
    )?;
    cargo_bin_cmd!("netsuke")
        .current_dir(workspace.path())
        .env_clear()
        .args(["--config", "operator.toml", "--locale", "en-US"])
        .args(["--fetch-allow-scheme", "http"])
        .args(["--fetch-block-host", block_rule])
        .args(["generate", "--output", "build.ninja"])
        .output()
        .context("run generate with a fetch block flag")
}

/// The block flag must apply a numeric spelling to the canonical address.
#[rstest::rstest]
fn cli_block_flag_stops_a_numeric_spelling_before_connecting() -> Result<()> {
    let (url, requests, server) =
        match http::spawn_http_server_expecting_no_requests(HttpResponse::new(200, "secret")) {
            Ok(fixture) => fixture,
            Err(err) if err.kind() == io::ErrorKind::PermissionDenied => return Ok(()),
            Err(err) => bail!("spawn loopback fetch fixture: {err}"),
        };

    let output = generate_with_block_flag(&url, "127.1")?;
    server
        .join()
        .map_err(|panic| anyhow!("loopback server thread panicked: {panic:?}"))?;
    let stderr = normalize_fluent_isolates(&String::from_utf8_lossy(&output.stderr));
    ensure!(!output.status.success(), "a blocked fetch must fail");
    ensure!(
        stderr.contains("Host '127.0.0.1' is blocked by policy."),
        "expected the blocklist diagnostic: {stderr}"
    );
    ensure!(
        requests.lines().is_empty(),
        "blocked host must receive no request: {:?}",
        requests.lines()
    );
    Ok(())
}
