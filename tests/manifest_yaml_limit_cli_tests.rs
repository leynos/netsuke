//! Check that a YAML parser-limit failure prints a bounded source excerpt.
//!
//! The parser stops at a location that can sit near the start of a very long
//! line. Both diagnostic formats must keep that location without copying the
//! line, or its neighbours, into the output.

use anyhow::{Context, Result, ensure};
use assert_cmd::cargo::cargo_bin_cmd;
use rstest::rstest;
use std::process::Output;
use tempfile::tempdir;
use test_support::{fluent::normalize_fluent_isolates, fs as test_fs};

/// Padding long enough that echoing one padded line breaks the output bound.
const PADDING: usize = 20_000;

/// Largest diagnostic a limit failure may print for the fixtures below.
const OUTPUT_BOUND: usize = 4_000;

/// Text placed far from the failing location, on the lines around it.
const SENTINEL: &str = "s3cr3t-far-from-the-failure";

/// A manifest whose third line the parser refuses, between two long lines.
struct Manifest(String);

impl Manifest {
    /// Put `line` between two long comment lines.
    fn with_line(line: &str) -> Self {
        let comment = format!("# {}{SENTINEL}\n", "y".repeat(PADDING));
        Self(format!(
            "netsuke_version: 1.0.0\n{comment}{line}\n{comment}targets: []\n"
        ))
    }

    /// Put `vars` entries on one long line between two long comment lines.
    fn with_vars(vars: &str) -> Self {
        let padding = "x".repeat(PADDING);
        Self::with_line(&format!("vars: {{{vars}, pad: '{padding}{SENTINEL}'}}"))
    }

    /// Nest `depth` sequences near the start of the long line.
    fn nested(depth: usize) -> Self {
        Self::with_vars(&format!(
            "nested: {}0{}",
            "[".repeat(depth),
            "]".repeat(depth)
        ))
    }

    /// Exceed the node budget while replaying aliases.
    fn replaying_aliases() -> Self {
        let fans: Vec<String> = [("b", "a"), ("c", "b"), ("d", "c"), ("e", "d"), ("f", "e")]
            .iter()
            .map(|(name, previous)| {
                let copies = vec![format!("*{previous}"); 10].join(", ");
                format!(", {name}: &{name} [{copies}]")
            })
            .collect();
        Self::with_vars(&format!(
            "a: &a [0, 0, 0, 0, 0, 0, 0, 0, 0, 0]{}",
            fans.concat()
        ))
    }

    /// Run `command` against this manifest in a fresh workspace.
    fn run(&self, command: Command, format: Format) -> Result<Output> {
        let workspace = tempdir().context("create YAML-limit workspace")?;
        test_fs::write(workspace.path().join("operator.toml"), "")?;
        test_fs::write(workspace.path().join("Netsukefile"), &self.0)?;
        let mut netsuke = cargo_bin_cmd!("netsuke");
        netsuke
            .current_dir(workspace.path())
            .env_clear()
            .args(["--config", "operator.toml", "--locale", "en-US"])
            .args(["--color", "never", "--emoji", "never"]);
        if matches!(format, Format::Json) {
            netsuke.arg("--json");
        }
        netsuke
            .args(command.args())
            .output()
            .with_context(|| format!("run {command:?} against the manifest"))
    }

    /// Run `command` and capture the refusal it must print.
    fn refusal(&self, command: Command, format: Format) -> Result<Refusal> {
        let output = self.run(command, format)?;
        ensure!(
            !output.status.success(),
            "the over-limit manifest must fail for {command:?}"
        );
        Ok(Refusal(normalize_fluent_isolates(
            &String::from_utf8_lossy(&output.stderr),
        )))
    }
}

/// The parser limit a fixture exceeds.
#[derive(Clone, Copy, Debug)]
enum Limit {
    /// The YAML depth budget.
    Depth,
    /// The node budget, reached during alias replay.
    ReplayedNodes,
    /// The scanner's own flow-nesting limit.
    ScannerNesting,
    /// The key-length limit, where the parser requires a key.
    BlockKey,
    /// The key-length limit inside a flow mapping, reported differently.
    FlowKey,
}

impl Limit {
    /// Build the manifest that exceeds this limit.
    fn manifest(self) -> Manifest {
        match self {
            Self::Depth => Manifest::nested(63),
            Self::ReplayedNodes => Manifest::replaying_aliases(),
            Self::ScannerNesting => Manifest::nested(300),
            Self::BlockKey => Manifest::with_line(&format!("{}{SENTINEL}: 1", "k".repeat(PADDING))),
            Self::FlowKey => Manifest::with_vars(&format!("{}: 1", "k".repeat(PADDING))),
        }
    }

    /// Name the parser's wording for this limit.
    const fn marker(self) -> &'static str {
        match self {
            Self::Depth => "Depth",
            Self::ReplayedNodes => "Nodes",
            Self::ScannerNesting => "recursion limit",
            Self::BlockKey => "simple key expected",
            Self::FlowKey => "while parsing a flow mapping",
        }
    }

    /// Report whether the parser places this failure at the start of the line.
    const fn starts_the_line(self) -> bool {
        matches!(self, Self::BlockKey)
    }
}

/// A production entry point that parses the manifest.
#[derive(Clone, Copy, Debug)]
enum Command {
    /// The build path.
    Generate,
    /// The discovery path.
    HelpTargets,
}

impl Command {
    /// Return the command-line arguments that select this path.
    const fn args(self) -> &'static [&'static str] {
        match self {
            Self::Generate => &["generate", "--output", "build.ninja"],
            Self::HelpTargets => &["help", "targets"],
        }
    }
}

/// A diagnostic output format.
#[derive(Clone, Copy, Debug)]
enum Format {
    /// The graphical terminal report.
    Human,
    /// The JSON diagnostic document.
    Json,
}

/// The normalized standard error of a refused run.
struct Refusal(String);

impl Refusal {
    /// Require a diagnostic that names `limit` without echoing the long lines.
    fn ensure_bounded(&self, limit: Limit) -> Result<()> {
        let Self(stderr) = self;
        ensure!(
            stderr.len() < OUTPUT_BOUND,
            "diagnostic is {} bytes long",
            stderr.len()
        );
        ensure!(
            stderr.contains(limit.marker()),
            "expected {limit:?} in {stderr}"
        );
        ensure!(
            !stderr.contains(SENTINEL),
            "diagnostic echoed distant source: {stderr}"
        );
        Ok(())
    }
}

#[rstest]
fn human_limit_diagnostic_is_bounded(
    #[values(
        Limit::Depth,
        Limit::ReplayedNodes,
        Limit::ScannerNesting,
        Limit::BlockKey,
        Limit::FlowKey
    )]
    limit: Limit,
    #[values(Command::Generate, Command::HelpTargets)] command: Command,
) -> Result<()> {
    let refusal = limit.manifest().refusal(command, Format::Human)?;
    refusal.ensure_bounded(limit)?;
    ensure!(
        refusal.0.contains("Netsukefile:3:"),
        "expected the failing location in {}",
        refusal.0
    );
    Ok(())
}

#[rstest]
fn json_limit_diagnostic_is_bounded(
    #[values(
        Limit::Depth,
        Limit::ReplayedNodes,
        Limit::ScannerNesting,
        Limit::BlockKey,
        Limit::FlowKey
    )]
    limit: Limit,
    #[values(Command::Generate, Command::HelpTargets)] command: Command,
) -> Result<()> {
    let refusal = limit.manifest().refusal(command, Format::Json)?;
    refusal.ensure_bounded(limit)?;
    let document: serde_json::Value =
        serde_json::from_str(&refusal.0).context("limit diagnostic must be valid JSON")?;
    let line = document
        .pointer("/diagnostics/0/labels/0/line")
        .and_then(serde_json::Value::as_u64);
    let column = document
        .pointer("/diagnostics/0/labels/0/column")
        .and_then(serde_json::Value::as_u64);
    ensure!(
        line == Some(3) && column.is_some_and(|value| (value == 1) == limit.starts_the_line()),
        "expected the failing location in {}",
        refusal.0
    );
    Ok(())
}

/// The deepest admitted manifest must load on the program's own main thread,
/// whose stack is smaller than a test thread's on some platforms.
#[test]
fn deepest_admitted_manifest_loads() -> Result<()> {
    let output = Manifest::nested(62).run(Command::HelpTargets, Format::Human)?;
    ensure!(
        output.status.success(),
        "a manifest at the depth limit must load: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    Ok(())
}

/// A syntax error on a line of ordinary length keeps the lines around it.
#[test]
fn human_syntax_diagnostic_keeps_the_surrounding_lines() -> Result<()> {
    let refusal = Manifest::with_line("broken: ]").refusal(Command::Generate, Format::Human)?;
    ensure!(
        refusal.0.contains(SENTINEL),
        "expected the ordinary source context in {}",
        refusal.0
    );
    Ok(())
}
