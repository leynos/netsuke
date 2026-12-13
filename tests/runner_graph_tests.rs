//! Integration tests for the in-process `graph` subcommand.
//!
//! The `graph` subcommand no longer shells out to `ninja -t graph`; it builds
//! the [`BuildGraph`] in-process and renders DOT directly. These tests verify
//! the dispatch works without Ninja installed and writes the artefact through
//! the shared file/stdout sinks.

use std::fmt::Write as _;

use anyhow::{Context, Result, bail, ensure};
use camino::Utf8PathBuf;
use netsuke::cli::{Cli, Commands, GraphArgs};
use netsuke::display_plan::{TerminalFacts, resolve_display_plan};
use netsuke::runner::run;
use rstest::rstest;
use serde_json::Value;
use test_support::fs as test_fs;
use test_support::{localizer_test_lock, set_en_localizer};

mod fixtures;
use fixtures::create_test_manifest;

/// Convert a test filesystem path into the UTF-8 CLI boundary type.
fn utf8_path(path: &std::path::Path) -> Result<Utf8PathBuf> {
    Utf8PathBuf::from_path_buf(path.to_path_buf())
        .map_err(|non_utf8| anyhow::anyhow!("test path is not valid UTF-8: {}", non_utf8.display()))
}

fn run_graph(cli: &Cli) -> Result<()> {
    let _lock = localizer_test_lock()
        .map_err(|e| anyhow::anyhow!("{e}"))
        .context("localizer test lock poisoned")?;
    let _guard = set_en_localizer();
    run(
        cli,
        resolve_display_plan(cli.display_policies(), TerminalFacts::default()),
    )
    .context("running graph subcommand")
}

/// Write a manifest whose one target crosses `outputs` names with `2 * deps`
/// dependency entries.
///
/// The lists are independent, so the projection expands their product while
/// the manifest itself stays linear in `outputs + deps`. Both list shapes are
/// ordinary manifest syntax, which is what makes the cross product a compact
/// input rather than a large graph.
fn write_cross_product_manifest(
    manifest_path: &std::path::Path,
    outputs: usize,
    deps: usize,
) -> Result<()> {
    let mut manifest = String::from("netsuke_version: \"1.0.0\"\ntargets:\n  - name:\n");
    for index in 0..outputs {
        writeln!(manifest, "      - \"out/{index:04}\"")?;
    }
    manifest.push_str("    sources:\n");
    for index in 0..deps {
        writeln!(manifest, "      - \"src/{index:04}\"")?;
    }
    manifest.push_str("    order_only_deps:\n");
    for index in 0..deps {
        writeln!(manifest, "      - \"ord/{index:04}\"")?;
    }
    manifest.push_str("    command: \"true\"\n");
    std::fs::write(manifest_path, manifest).with_context(|| {
        format!(
            "write cross-product manifest to {}",
            manifest_path.display()
        )
    })
}

#[rstest]
fn graph_with_output_writes_dot_file() -> Result<()> {
    let (temp, manifest_path) = create_test_manifest()?;
    let dot_path = temp.path().join("graph.dot");
    let cli = Cli {
        file: utf8_path(&manifest_path)?,
        directory: Some(utf8_path(temp.path())?),
        command: Some(Commands::Graph(GraphArgs {
            html: false,
            output: Some("graph.dot".into()),
        })),
        ..Cli::default()
    };
    run_graph(&cli)?;
    let written = std::fs::read_to_string(&dot_path)
        .with_context(|| format!("read graph.dot at {}", dot_path.display()))?;
    ensure!(
        written.starts_with("digraph netsuke {"),
        "DOT artefact should start with digraph header; got: {written:.80}"
    );
    ensure!(
        written.contains("\"hello\""),
        "DOT artefact should mention the `hello` target; got: {written}"
    );
    Ok(())
}

#[rstest]
fn json_graph_with_output_writes_file_and_result_document() -> Result<()> {
    let (temp, manifest_path) = create_test_manifest()?;
    let dot_path = temp.path().join("graph-json.dot");
    let output = assert_cmd::cargo::cargo_bin_cmd!("netsuke")
        .current_dir(temp.path())
        .arg("--json")
        .arg("--file")
        .arg(&manifest_path)
        .args(["graph", "--output", "graph-json.dot"])
        .output()
        .context("run netsuke --json graph --output graph-json.dot")?;

    ensure!(
        output.status.success(),
        "JSON graph file output should succeed; stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    ensure!(
        output.stderr.is_empty(),
        "JSON graph file output should keep stderr empty"
    );
    let dot = test_fs::read_to_string(&dot_path)
        .with_context(|| format!("read graph output at {}", dot_path.display()))?;
    ensure!(
        dot.contains("digraph netsuke"),
        "graph file should contain DOT output"
    );

    let stdout = String::from_utf8(output.stdout).context("stdout should be valid UTF-8")?;
    let result: Value =
        serde_json::from_str(&stdout).context("stdout should be one JSON result document")?;
    ensure!(
        result.pointer("/result/command").and_then(Value::as_str) == Some("graph"),
        "JSON result should identify the graph command: {result}"
    );
    ensure!(
        result
            .pointer("/result/content")
            .is_some_and(Value::is_null),
        "JSON result should omit inline graph content: {result}"
    );
    ensure!(
        !stdout.contains("digraph netsuke"),
        "JSON result should not duplicate the DOT graph"
    );
    Ok(())
}

#[rstest]
fn graph_with_invalid_manifest_reports_error() -> Result<()> {
    let temp = tempfile::tempdir().context("temp dir")?;
    let manifest_path = temp.path().join("Netsukefile");
    std::fs::copy("tests/data/invalid_version.yml", &manifest_path)
        .with_context(|| format!("copy invalid manifest to {}", manifest_path.display()))?;
    let cli = Cli {
        file: utf8_path(&manifest_path)?,
        command: Some(Commands::Graph(GraphArgs::default())),
        ..Cli::default()
    };
    let Err(_) = run_graph(&cli) else {
        bail!("expected graph to fail with invalid manifest");
    };
    Ok(())
}

#[rstest]
fn graph_rejects_environment_variable_blocked_by_cli_policy() -> Result<()> {
    const VARIABLE_NAME: &str = "NETSUKE_TEST_ENV";
    let temp = tempfile::tempdir().context("create temporary graph project")?;
    let manifest_path = temp.path().join("Netsukefile");
    std::fs::copy("tests/data/jinja_env.yml", &manifest_path).with_context(|| {
        format!(
            "copy Jinja environment manifest to {}",
            manifest_path.display()
        )
    })?;
    let cli = Cli {
        file: utf8_path(&manifest_path)?,
        command: Some(Commands::Graph(GraphArgs::default())),
        env_block_var: vec![String::from(VARIABLE_NAME)],
        ..Cli::default()
    };

    let error =
        run_graph(&cli).expect_err("blocked environment lookup should reject graph loading");
    let diagnostic = format!("{error:#}");
    ensure!(
        diagnostic.contains("Access to an environment variable is blocked."),
        "graph loading should preserve the bounded blocked diagnostic: {diagnostic}"
    );
    ensure!(
        !diagnostic.contains(VARIABLE_NAME),
        "graph loading must not disclose the blocked environment variable name"
    );
    Ok(())
}

#[rstest]
fn graph_html_writes_self_contained_document() -> Result<()> {
    let (temp, manifest_path) = create_test_manifest()?;
    let html_path = temp.path().join("graph.html");
    let cli = Cli {
        file: utf8_path(&manifest_path)?,
        directory: Some(utf8_path(temp.path())?),
        command: Some(Commands::Graph(GraphArgs {
            html: true,
            output: Some("graph.html".into()),
        })),
        ..Cli::default()
    };
    run_graph(&cli)?;
    let html = std::fs::read_to_string(&html_path).context("read graph.html")?;
    ensure!(html.starts_with("<!doctype html>"), "should be HTML doc");
    ensure!(html.contains("<svg"), "should contain SVG");
    ensure!(
        html.contains("<noscript>"),
        "should contain noscript fallback"
    );
    ensure!(
        !html.contains("href=\"http") && !html.contains("src=\"http"),
        "no external references"
    );
    Ok(())
}

#[rstest]
fn graph_with_output_dash_writes_to_stdout_and_not_file() -> Result<()> {
    // Subprocess-driven test: the `-` sentinel must route DOT to stdout and
    // not create any artefact on disk. Existing project precedent is
    // `generate_streams_to_stdout_by_default` in assert_cmd_tests uses
    // `assert_cmd::Command` for stdout capture.
    let (temp, manifest_path) = create_test_manifest()?;
    let output = assert_cmd::cargo::cargo_bin_cmd!("netsuke")
        .current_dir(temp.path())
        .arg("--file")
        .arg(&manifest_path)
        .arg("graph")
        .arg("--output")
        .arg("-")
        .env("PATH", "")
        .output()
        .context("run netsuke graph --output -")?;
    ensure!(
        output.status.success(),
        "graph --output - should succeed; stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    ensure!(
        stdout.starts_with("digraph netsuke {"),
        "stdout should carry DOT header; got: {stdout:.80}"
    );
    ensure!(
        !temp.path().join("-").exists(),
        "no file named '-' should be created"
    );
    Ok(())
}

/// Write a manifest whose rule description is amplified across many outputs.
///
/// The projection charges the description once per edge, so the modelled
/// projection stays small while the renderer repeats the description for
/// every node.
fn write_render_budget_manifest(
    manifest_path: &std::path::Path,
    description_len: usize,
    outputs: usize,
) -> Result<()> {
    let description = "a".repeat(description_len);
    let mut manifest =
        String::from("netsuke_version: \"1.0.0\"\nrules:\n  - name: big\n    description: \"");
    manifest.push_str(&description);
    manifest.push_str("\"\n    command: \"true\"\ntargets:\n  - name:\n");
    for index in 0..outputs {
        writeln!(manifest, "      - \"out/{index:04}\"")?;
    }
    manifest.push_str("    rule: big\n");
    std::fs::write(manifest_path, manifest).with_context(|| {
        format!(
            "write render-budget manifest to {}",
            manifest_path.display()
        )
    })
}

/// A publication-budget refusal must fail before any success payload reaches
/// stdout.
///
/// The shared rule description fits the projection's modelled byte ceiling,
/// but repeating it across 1,000 output nodes pushes the DOT artefact past the
/// 16 MiB publication ceiling.
#[rstest]
#[case::stdout_text(&[])]
#[case::json_document(&["--json"])]
fn graph_refuses_publication_above_the_render_budget(#[case] leading: &[&str]) -> Result<()> {
    let temp = tempfile::tempdir().context("create temporary graph project")?;
    let manifest_path = temp.path().join("Netsukefile");
    write_render_budget_manifest(&manifest_path, 131_072, 1_000)?;
    let output = assert_cmd::cargo::cargo_bin_cmd!("netsuke")
        .current_dir(temp.path())
        .args(leading)
        .args(["--locale", "en-US"])
        .arg("--file")
        .arg(&manifest_path)
        .arg("graph")
        .env("PATH", "")
        .output()
        .context("run netsuke graph for an oversized artefact")?;

    ensure!(
        !output.status.success(),
        "an oversized rendered artefact must be refused; stdout: {}",
        String::from_utf8_lossy(&output.stdout)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    ensure!(
        stdout.trim().is_empty(),
        "a publication refusal must emit no success payload: {stdout:.120}"
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    ensure!(
        stderr.contains("rendered graph artefact") && stderr.contains("16777216"),
        "the refusal should name the render ceiling: {stderr}"
    );
    Ok(())
}

/// A compact manifest must not expand an unbounded dependency-output cross
/// product just because both lists are independently small enough for the
/// manifest loader's budgets.
///
/// 320 outputs crossed with 640 dependency entries is 204,800 projected edges,
/// which exceeds the fixed 100,000-edge projection ceiling. The manifest is
/// under two thousand lines and well inside every loader budget, so only a
/// graph-projection bound can refuse it.
#[rstest]
fn graph_refuses_projection_above_the_edge_budget() -> Result<()> {
    let temp = tempfile::tempdir().context("create temporary graph project")?;
    let manifest_path = temp.path().join("Netsukefile");
    write_cross_product_manifest(&manifest_path, 320, 320)?;
    let output = assert_cmd::cargo::cargo_bin_cmd!("netsuke")
        .current_dir(temp.path())
        .args(["--locale", "en-US"])
        .arg("--file")
        .arg(&manifest_path)
        .args(["graph", "--output", "graph.dot"])
        .env("PATH", "")
        .output()
        .context("run netsuke graph for an oversized projection")?;

    ensure!(
        !output.status.success(),
        "an oversized graph projection must be refused; stdout: {}",
        String::from_utf8_lossy(&output.stdout)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    ensure!(
        stdout.trim().is_empty(),
        "a refused projection must emit no success payload: {stdout:.120}"
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    ensure!(
        stderr.contains("Graph projection")
            && stderr.contains("204800")
            && stderr.contains("100000"),
        "the refusal should name the projection ceiling and required size: {stderr}"
    );
    ensure!(
        !temp.path().join("graph.dot").exists(),
        "a refused projection must not publish an artefact"
    );
    Ok(())
}

#[rstest]
fn graph_is_deterministic_across_repeated_runs() -> Result<()> {
    let (temp, manifest_path) = create_test_manifest()?;
    let mut outputs: Vec<String> = Vec::new();
    for tag in ["first", "second"] {
        let dot_path = temp.path().join(format!("graph-{tag}.dot"));
        let cli = Cli {
            file: utf8_path(&manifest_path)?,
            directory: Some(utf8_path(temp.path())?),
            command: Some(Commands::Graph(GraphArgs {
                html: false,
                output: Some(format!("graph-{tag}.dot").into()),
            })),
            ..Cli::default()
        };
        run_graph(&cli)?;
        outputs.push(std::fs::read_to_string(&dot_path).context("read DOT artefact")?);
    }
    let mut iter = outputs.iter();
    let first = iter.next().context("first DOT output")?;
    let second = iter.next().context("second DOT output")?;
    ensure!(
        first == second,
        "repeated DOT renders should be byte-identical"
    );
    Ok(())
}
