//! Tests for the command-level build-budget telemetry scope.
//!
//! Only full build paths contribute the exhaustion counter and warning;
//! manifest-query commands must keep the redacted diagnostic without the usage
//! telemetry. These cases cover both the command mapping and complete runner
//! invocations through the real parser and promotion boundary.

use crate::cli::{
    BuildArgs, ColorChoice, Commands, GraphArgs, HelpArgs, HelpTargetsArgs, HelpTopic,
};
use crate::display_plan::{TerminalFacts, resolve_display_plan};
use crate::runner::budget_telemetry::{
    command_records_build_budget_telemetry, records_build_budget_telemetry,
};
use crate::test_tracing_capture::with_test_subscriber;
use anyhow::{Context, Result};
use camino::Utf8Path;
use metrics_util::{
    MetricKind,
    debugging::{DebugValue, DebuggingRecorder},
};
use ortho_config::Localizer;
use std::sync::Arc;
use tempfile::{TempDir, tempdir};
use test_support::{en_localizer, fs as test_fs};
use tracing_subscriber::filter::LevelFilter;

/// Number of delayed input markers in the generated recipe.
const MARKERS: usize = 4;
/// Exact byte length of the delayed-expansion input path.
const INPUT_BYTES: usize = 100;
/// Path prefix used to detect leaked path text.
const INPUT_PREFIX: &str = "secret-input-";
/// Fixed warning text emitted on a build-path exhaustion.
const WARNING_MESSAGE: &str = "delayed recipe expansion exhausted its manifest budget";
/// Metric name for manifest budget exhaustion events.
const BUDGET_COUNTER: &str = "netsuke_manifest_budget_exhausted_total";

/// One metric snapshot captured by the debugging recorder.
type MetricSnapshot = Vec<(
    metrics_util::CompositeKey,
    Option<metrics::Unit>,
    Option<metrics::SharedString>,
    DebugValue,
)>;

/// Everything one runner invocation produced for assertion.
struct RunOutcome {
    /// Result returned by the runner.
    result: Result<()>,
    /// WARN-and-above tracing event fields captured during the run.
    events: Vec<String>,
    /// Metric series captured during the run.
    metrics: MetricSnapshot,
    /// Workspace holding the manifest and any generated artefacts.
    workspace: TempDir,
}

/// Discovery queries must not contribute build usage telemetry.
#[test]
fn query_commands_exclude_build_budget_telemetry() {
    let help_targets = Commands::Help(HelpArgs {
        topic: Some(HelpTopic::Targets(HelpTargetsArgs::default())),
    });
    assert!(
        !command_records_build_budget_telemetry(&help_targets),
        "help targets is a manifest-query load"
    );
    #[cfg(feature = "lint")]
    assert!(
        !command_records_build_budget_telemetry(&Commands::Check(crate::cli::CheckArgs::default())),
        "check is a manifest-query load"
    );
}

/// An absent command defaults to a full build load.
#[test]
fn absent_command_defaults_to_build_budget_telemetry() {
    let _en = en_localizer();
    let localizer: Arc<dyn Localizer> =
        Arc::from(crate::cli_localization::build_localizer(Some("en-US")));
    let (cli, _) =
        crate::cli::parse_with_localizer_from(["netsuke"], &localizer, ColorChoice::Auto)
            .expect("parse the default command");
    assert!(
        records_build_budget_telemetry(&cli),
        "an absent command must keep build-budget telemetry"
    );
}

/// Every full build command keeps the exhaustion counter and warning.
#[test]
fn build_commands_keep_build_budget_telemetry() {
    for command in [
        Commands::Build(BuildArgs::default()),
        Commands::Generate { output: None },
        Commands::Graph(GraphArgs::default()),
        Commands::Clean,
        Commands::Help(HelpArgs { topic: None }),
    ] {
        assert!(
            command_records_build_budget_telemetry(&command),
            "{command:?} must keep build-budget telemetry"
        );
    }
}

/// `help targets` keeps the diagnostic but records no usage telemetry.
#[test]
fn help_targets_failure_keeps_the_diagnostic_without_usage_telemetry() {
    let _en = en_localizer();
    let outcome = run_case(&["help", "targets"], crate::ir::INS_TOKEN)
        .expect("run help targets with a delayed-expansion ceiling");
    assert_query_failure(outcome);
}

/// `check` keeps the diagnostic but records no usage telemetry.
#[cfg(feature = "lint")]
#[test]
fn check_failure_keeps_the_diagnostic_without_usage_telemetry() {
    let _en = en_localizer();
    let outcome = run_case(&["check"], crate::ir::INS_TOKEN)
        .expect("run check with a delayed-expansion ceiling");
    assert_query_failure(outcome);
}

/// `generate` records the counter and warning for the build path.
#[test]
fn generate_failure_records_the_counter_and_warning() {
    let _en = en_localizer();
    let outcome = run_case(&["generate", "--output", "out.ninja"], "{{ ins }}")
        .expect("run generate with a delayed-expansion ceiling");
    assert_build_failure(outcome);
}

/// Run one real CLI command with a ceiling one byte below its expansion.
fn run_case(subcommand: &[&str], marker: &str) -> Result<RunOutcome> {
    let workspace = tempdir().context("create delayed-expansion workspace")?;
    test_fs::write(workspace.path().join("operator.toml"), "")?;
    test_fs::write(
        workspace.path().join("Netsukefile"),
        delayed_manifest(marker),
    )?;
    let config_path = workspace.path().join("operator.toml");
    let config = config_path.to_str().context("config path must be UTF-8")?;
    let directory = workspace
        .path()
        .to_str()
        .context("workspace path must be UTF-8")?;
    let limit = (host_expansion_bytes() - 1).to_string();
    let mut argv = vec![
        "netsuke",
        "--config",
        config,
        "--directory",
        directory,
        "--locale",
        "en-US",
        "--manifest-rendered-manifest-bytes",
        limit.as_str(),
    ];
    argv.extend_from_slice(subcommand);

    let localizer: Arc<dyn Localizer> =
        Arc::from(crate::cli_localization::build_localizer(Some("en-US")));
    let (cli, _) = crate::cli::parse_with_localizer_from(argv, &localizer, ColorChoice::Auto)
        .context("parse delayed-expansion CLI")?;
    let plan = resolve_display_plan(cli.display_policies(), TerminalFacts::default());
    let recorder = DebuggingRecorder::new();
    let snapshotter = recorder.snapshotter();
    let (result, events) = metrics::with_local_recorder(&recorder, || {
        with_test_subscriber(LevelFilter::WARN, |captured| {
            let result = crate::runner::run_with_ninja_program(&cli, plan, Utf8Path::new("ninja"));
            (result, captured.snapshot())
        })
    });
    Ok(RunOutcome {
        result,
        events,
        metrics: snapshotter.snapshot().into_vec(),
        workspace,
    })
}

/// Build a manifest whose rendered template is short but whose expansion is not.
fn delayed_manifest(marker: &str) -> String {
    let padding = INPUT_BYTES - INPUT_PREFIX.len();
    let input = format!("{INPUT_PREFIX}{}", "a".repeat(padding));
    format!(
        concat!(
            "netsuke_version: 1.0.0\n",
            "targets:\n",
            "  - name: out.txt\n",
            "    sources: {input}\n",
            "    command: 'echo {markers}'\n",
        ),
        input = input,
        markers = std::iter::repeat_n(marker, MARKERS)
            .collect::<Vec<_>>()
            .join(" "),
    )
}

/// Bytes the repeated markers expand to under the host recipe shell.
const fn host_expansion_bytes() -> usize {
    let overhead = if cfg!(windows) { 2 * MARKERS } else { 0 };
    INPUT_BYTES * MARKERS + overhead
}

/// Assert one query failure kept its diagnostic and recorded no telemetry.
fn assert_query_failure(outcome: RunOutcome) {
    let RunOutcome {
        result,
        events,
        metrics,
        ..
    } = outcome;
    let error = result.expect_err("an over-budget query must fail");
    let rendered = format!("{error:#}");
    assert!(
        rendered.contains("Manifest resource budget exhausted")
            && rendered.contains("graph_construction"),
        "the query failure must keep its redacted diagnostic: {rendered}"
    );
    assert!(
        !rendered.contains(INPUT_PREFIX),
        "the query failure must not leak path text: {rendered}"
    );
    assert!(
        budget_counter_labels(&metrics).is_empty(),
        "a manifest-query failure must not record the build counter"
    );
    assert!(
        !events.iter().any(|event| event.contains(WARNING_MESSAGE)),
        "a manifest-query failure must not emit the build warning: {events:?}"
    );
}

/// Assert one build failure recorded both the counter and the bounded warning.
fn assert_build_failure(outcome: RunOutcome) {
    let RunOutcome {
        result,
        events,
        metrics,
        workspace,
    } = outcome;
    let error = result.expect_err("an over-budget build must fail");
    let rendered = format!("{error:#}");
    assert!(
        rendered.contains("Manifest resource budget exhausted")
            && rendered.contains("graph_construction"),
        "the build failure must keep its redacted diagnostic: {rendered}"
    );
    assert!(
        !workspace.path().join("out.ninja").exists(),
        "the build failure must precede generated output"
    );
    let labels = budget_counter_labels(&metrics);
    assert_eq!(
        labels.len(),
        1,
        "the build failure must record exactly one budget counter: {labels:?}"
    );
    let pairs = labels
        .first()
        .expect("the single recorded counter must be inspectable");
    assert!(
        pairs.contains(&("stage".to_owned(), "graph_construction".to_owned())),
        "the counter must name the graph-construction stage: {pairs:?}"
    );
    assert!(
        pairs.contains(&("budget".to_owned(), "recipe_expansion_bytes".to_owned())),
        "the counter must name the delayed-expansion budget: {pairs:?}"
    );
    assert_eq!(
        budget_counter_value(&metrics),
        Some(1),
        "the build failure must increment the budget counter once"
    );

    let warnings = events
        .iter()
        .map(String::as_str)
        .filter(|event| event.contains(WARNING_MESSAGE))
        .collect::<Vec<_>>();
    assert_eq!(
        warnings.len(),
        1,
        "the build failure must emit exactly one bounded warning: {events:?}"
    );
    let warning = warnings
        .first()
        .copied()
        .expect("the single recorded warning must be inspectable");
    let limit = host_expansion_bytes() - 1;
    assert!(
        warning.contains("stage=\"graph_construction\""),
        "the warning must carry the stage: {warning}"
    );
    assert!(
        warning.contains("budget=\"recipe_expansion_bytes\""),
        "the warning must carry the budget: {warning}"
    );
    assert!(
        warning.contains(&format!("limit={limit}")),
        "the warning must carry the numeric limit: {warning}"
    );
}

/// Return the recorded budget-exhaustion counter value, if any.
fn budget_counter_value(snapshot: &MetricSnapshot) -> Option<u64> {
    snapshot.iter().find_map(|(key, _, _, value)| match value {
        DebugValue::Counter(count)
            if key.kind() == MetricKind::Counter && key.key().name() == BUDGET_COUNTER =>
        {
            Some(*count)
        }
        _ => None,
    })
}

/// Return the label sets of every recorded budget-exhaustion counter.
fn budget_counter_labels(snapshot: &MetricSnapshot) -> Vec<Vec<(String, String)>> {
    snapshot
        .iter()
        .filter(|(key, _, _, _)| {
            key.kind() == MetricKind::Counter && key.key().name() == BUDGET_COUNTER
        })
        .map(|(key, _, _, _)| {
            key.key()
                .labels()
                .map(|label| (label.key().to_owned(), label.value().to_owned()))
                .collect()
        })
        .collect()
}
