//! Unchanged-basic-workflow acceptance (roadmap item 20.1.2, RM-a and RM-b).
//!
//! Each case runs the real `netsuke` binary and the real Ninja against a frozen
//! corpus fixture and checks what the run actually did: the Ninja invocation and
//! planned commands, the default diagnostics, the whole-workspace filesystem
//! change, the process closure, and the absence of any network attempt. Two
//! tiers are exercised where the host allows them — a portable shim on every Unix
//! host, and a Linux-only `strace` run that observes the kernel directly.

#![cfg(unix)]

mod shallow_end_acceptance;

use anyhow::{Context, Result, ensure};
use rstest::rstest;
use shallow_end_acceptance::observation::StateScaffolding;
use shallow_end_acceptance::{observation, snapshot, unrelated};
#[cfg(target_os = "linux")]
use shallow_end_acceptance::{process_closure, trace_closure};
use test_support::shallow_end::{ShallowEndObservation, ShallowEndWorkspace};

/// One corpus case: the fixture, its declared outputs and content, and the
/// commands Ninja is expected to plan.
struct Case {
    /// The fixture directory name under `tests/data/shallow_end/`.
    fixture: &'static str,
    /// The host utilities the fixture's recipes call, exposed on `PATH`.
    utilities: &'static [&'static str],
    /// The paths the run declares as outputs.
    outputs: &'static [&'static str],
    /// The commands Ninja is expected to plan.
    planned: &'static [&'static str],
    /// Each declared output's exact expected bytes.
    contents: &'static [(&'static str, &'static str)],
    /// Generated-state scaffolding the fixture's executable action may create.
    /// No file may appear beneath permitted directories.
    state_scaffolding: StateScaffolding,
}

/// The quickstart case, documented in three places and frozen here.
const QUICKSTART_HELLO: Case = Case {
    fixture: "quickstart-hello",
    utilities: &[],
    outputs: &["hello.txt"],
    planned: &["echo 'Hello from Netsuke!' > hello.txt"],
    contents: &[("hello.txt", "Hello from Netsuke!\n")],
    state_scaffolding: StateScaffolding::None,
};

/// The ordinary-variables case, quickstart step 4.
const QUICKSTART_VARS: Case = Case {
    fixture: "quickstart-vars",
    utilities: &[],
    outputs: &["greeting.txt"],
    planned: &["echo 'Hello, World!' > greeting.txt"],
    contents: &[("greeting.txt", "Hello, World!\n")],
    state_scaffolding: StateScaffolding::None,
};

/// The three-command case with an aggregate action and a real external program.
const THREE_COMMAND: Case = Case {
    fixture: "three-command",
    utilities: &["tr"],
    outputs: &["greeting.txt", "shout.txt", "report.txt"],
    planned: &[
        "echo 'Hello' > greeting.txt",
        "tr 'a-z' 'A-Z' < greeting.txt > shout.txt",
        "echo 'report' > report.txt",
        "echo 'all built'",
    ],
    contents: &[
        ("greeting.txt", "Hello\n"),
        ("shout.txt", "HELLO\n"),
        ("report.txt", "report\n"),
    ],
    state_scaffolding: StateScaffolding::ExecutablePhony,
};

/// The mixed aggregate: `three-command` with `console: true` on `shout.txt`.
const MIXED_AGGREGATE: Case = Case {
    fixture: "mixed-aggregate",
    utilities: &["tr"],
    outputs: &["greeting.txt", "shout.txt", "report.txt"],
    planned: THREE_COMMAND.planned,
    contents: THREE_COMMAND.contents,
    state_scaffolding: StateScaffolding::ExecutablePhony,
};

/// Assert every portable-tier closure obligation for `case`.
fn check_portable(case: &Case) -> Result<()> {
    if shallow_end_acceptance::skip_without_ninja() {
        return Ok(());
    }
    let mut workspace = ShallowEndWorkspace::from_fixture(case.fixture, case.utilities)?;
    let observation = workspace.run_portable(&[])?;
    observation.ensure_succeeded()?;
    observation::assert_portable_invocation(&observation, &workspace)?;
    observation::assert_filesystem_closure(&observation, case.outputs, case.state_scaffolding)?;
    observation::assert_no_network(&observation)?;
    observation::assert_default_diagnostics(&observation)?;
    observation::assert_planned_commands(&observation, case.planned)?;
    for (output, expected) in case.contents {
        observation::assert_output_contents(workspace.workspace(), output, expected)?;
    }
    Ok(())
}

/// Assert every trace-tier closure obligation for `case`.
#[cfg(target_os = "linux")]
#[expect(
    clippy::print_stderr,
    reason = "test harness: an unavailable tracer must report the skip in captured test output"
)]
fn check_traced(case: &Case) -> Result<()> {
    if shallow_end_acceptance::skip_without_ninja() {
        return Ok(());
    }
    let mut workspace = ShallowEndWorkspace::from_fixture(case.fixture, case.utilities)?;
    let Some(observation) = workspace.run_traced(&[])? else {
        eprintln!("skipping the traced tier: tracer unavailable");
        return Ok(());
    };
    observation.ensure_succeeded()?;
    observation::assert_filesystem_closure(&observation, case.outputs, case.state_scaffolding)?;
    observation::assert_no_network(&observation)?;
    observation::assert_default_diagnostics(&observation)?;
    process_closure::assert_process_closure(&observation, case.planned)?;
    let roots = trace_closure::allowed_write_roots(workspace.workspace(), workspace.tmp());
    trace_closure::assert_trace_write_closure(&observation, &roots)?;
    for (output, expected) in case.contents {
        observation::assert_output_contents(workspace.workspace(), output, expected)?;
    }
    let trace = observation
        .trace
        .as_ref()
        .context("the traced tier should carry findings")?;
    if case.fixture == "three-command" {
        ensure!(
            trace
                .programs
                .iter()
                .any(|program| program.program.ends_with("tr")),
            "the trace should show tr started as a recipe descendant, got {:?}",
            trace.programs
        );
    }
    Ok(())
}

#[rstest]
#[case::quickstart(&QUICKSTART_HELLO)]
#[case::vars(&QUICKSTART_VARS)]
#[case::three_command(&THREE_COMMAND)]
#[case::mixed_aggregate(&MIXED_AGGREGATE)]
fn the_corpus_builds_as_documented(#[case] case: &Case) -> Result<()> {
    check_portable(case)
}

#[cfg(target_os = "linux")]
#[rstest]
#[case::quickstart(&QUICKSTART_HELLO)]
#[case::vars(&QUICKSTART_VARS)]
#[case::three_command(&THREE_COMMAND)]
#[case::mixed_aggregate(&MIXED_AGGREGATE)]
fn the_traced_tier_observes_the_kernel(#[case] case: &Case) -> Result<()> {
    check_traced(case)
}

/// Assert that `observation` renders to the snapshot named `snapshot_name`.
fn assert_observation_snapshot(
    workspace: &ShallowEndWorkspace,
    observation: &ShallowEndObservation,
    snapshot_name: &str,
) {
    let rendered = snapshot::render(observation, workspace.workspace(), &workspace.root());
    let mut settings = insta::Settings::clone_current();
    settings.set_snapshot_path(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/shallow_end_acceptance/snapshots"
    ));
    settings.bind(|| {
        insta::assert_snapshot!(snapshot_name, rendered);
    });
}

/// Observe the quickstart fixture through `run` and assert the named snapshot.
fn snapshot_quickstart(
    snapshot_name: &str,
    run: impl FnOnce(&mut ShallowEndWorkspace) -> Result<Option<ShallowEndObservation>>,
) -> Result<()> {
    if shallow_end_acceptance::skip_without_ninja() {
        return Ok(());
    }
    let mut workspace = ShallowEndWorkspace::from_fixture("quickstart-hello", &[])?;
    let Some(observation) = run(&mut workspace)? else {
        return Ok(());
    };
    observation.ensure_succeeded()?;
    assert_observation_snapshot(&workspace, &observation, snapshot_name);
    Ok(())
}

#[test]
fn the_quickstart_observation_matches_its_snapshot() -> Result<()> {
    snapshot_quickstart("quickstart_hello_observation", |workspace| {
        workspace.run_portable(&[]).map(Some)
    })
}

#[cfg(target_os = "linux")]
#[expect(
    clippy::print_stderr,
    reason = "test harness: an unavailable tracer must report the skip in captured test output"
)]
#[test]
fn the_traced_quickstart_observation_matches_its_snapshot() -> Result<()> {
    snapshot_quickstart("quickstart_hello_traced_observation", |workspace| {
        let observation = workspace.run_traced(&[])?;
        if observation.is_none() {
            eprintln!("skipping the traced snapshot: tracer unavailable");
        }
        Ok(observation)
    })
}

#[test]
fn building_an_unrelated_target_matches_the_plain_project() -> Result<()> {
    // OBL-8: opting `shout.txt` into the console pool must not change what
    // building the unrelated `report.txt` does. Both fixtures are staged, the
    // same target is built in each, and the whole observation is compared.
    if shallow_end_acceptance::skip_without_ninja() {
        return Ok(());
    }
    let args = ["build", "report.txt"];
    let mut plain = ShallowEndWorkspace::from_fixture("three-command", &["tr"])?;
    let mut annotated = ShallowEndWorkspace::from_fixture("mixed-aggregate", &["tr"])?;
    let plain_observation = plain.run_portable(&args)?;
    let annotated_observation = annotated.run_portable(&args)?;
    plain_observation.ensure_succeeded()?;
    annotated_observation.ensure_succeeded()?;
    unrelated::assert_indistinguishable(&plain_observation, &annotated_observation, &[])?;

    // `shout.txt` must be absent afterwards, which shows the run avoided the
    // opted-in node rather than building it and matching anyway.
    for workspace in [&plain, &annotated] {
        let shout = workspace.workspace().join("shout.txt");
        ensure!(
            !test_support::fs::exists(&shout),
            "building report.txt should not create the opted-in shout.txt"
        );
    }

    #[cfg(target_os = "linux")]
    check_traced_unrelated(args)?;
    Ok(())
}

/// Compare the traced observations of building `args` in both fixtures.
#[cfg(target_os = "linux")]
#[expect(
    clippy::print_stderr,
    reason = "test harness: an unavailable tracer must report the skip in captured test output"
)]
fn check_traced_unrelated(args: [&str; 2]) -> Result<()> {
    if shallow_end_acceptance::skip_without_ninja() {
        return Ok(());
    }
    let mut plain = ShallowEndWorkspace::from_fixture("three-command", &["tr"])?;
    let mut annotated = ShallowEndWorkspace::from_fixture("mixed-aggregate", &["tr"])?;
    let Some(plain_observation) = plain.run_traced(&args)? else {
        eprintln!("skipping the traced unrelated case: tracer unavailable");
        return Ok(());
    };
    let Some(annotated_observation) = annotated.run_traced(&args)? else {
        eprintln!("skipping the traced unrelated case: tracer unavailable");
        return Ok(());
    };
    plain_observation.ensure_succeeded()?;
    annotated_observation.ensure_succeeded()?;
    unrelated::assert_indistinguishable(&plain_observation, &annotated_observation, &[])?;
    let expected = ["echo 'report' > report.txt"];
    for (workspace, observation) in [
        (&plain, &plain_observation),
        (&annotated, &annotated_observation),
    ] {
        process_closure::assert_process_closure(observation, &expected)?;
        observation::assert_no_network(observation)?;
        let roots = trace_closure::allowed_write_roots(workspace.workspace(), workspace.tmp());
        trace_closure::assert_trace_write_closure(observation, &roots)?;
    }
    Ok(())
}

#[test]
fn the_mixed_aggregate_binds_the_console_pool_only_on_the_opted_in_node() -> Result<()> {
    // The aggregate `all` on `mixed-aggregate` must succeed and produce every
    // output, and the recorded build file must bind `pool = console` on
    // `shout.txt` only, which shows the fixture is genuinely mixed.
    if shallow_end_acceptance::skip_without_ninja() {
        return Ok(());
    }
    let mut workspace = ShallowEndWorkspace::from_fixture("mixed-aggregate", &["tr"])?;
    let observation = workspace.run_portable(&[])?;
    observation.ensure_succeeded()?;
    for (output, expected) in THREE_COMMAND.contents {
        observation::assert_output_contents(workspace.workspace(), output, expected)?;
    }
    let invocation = observation
        .ninja
        .first()
        .context("the portable tier should record one Ninja invocation")?;
    let shout_binding =
        test_support::ninja_edge::edge_has_console_pool(&invocation.build_file, "shout.txt")
            .context("the build file should have a shout.txt edge")?;
    ensure!(shout_binding, "shout.txt should bind pool = console");
    for other in ["greeting.txt", "report.txt", "all"] {
        let edge = test_support::ninja_edge::edge_build_line(&invocation.build_file, other)
            .with_context(|| format!("the build file should have an edge for {other}"))?;
        ensure!(
            !edge.trim().is_empty(),
            "the build file should have a non-empty edge for {other}"
        );
        let binds = test_support::ninja_edge::edge_has_console_pool(&invocation.build_file, other)?;
        ensure!(
            !binds,
            "{other} should not bind pool = console; only the opted-in node should"
        );
    }
    Ok(())
}

#[cfg_attr(
    target_os = "linux",
    expect(
        clippy::print_stderr,
        reason = "test harness: an unavailable tracer must report the skip in captured test output"
    )
)]
#[test]
fn the_trace_would_report_a_real_write() -> Result<()> {
    // A control that proves the traced tier's path reader fires on a write, so a
    // clean corpus trace is evidence rather than a reader that sees nothing. It
    // traces a shell that writes outside any declared output and asserts the
    // reader reports it.
    #[cfg(target_os = "linux")]
    {
        use camino::Utf8Path;
        use test_support::shallow_end::{ensure_tracer_available, trace_run};
        use test_support::syscall_trace::path_io::Intent;
        match ensure_tracer_available(&mockable::DefaultEnv) {
            Ok(()) => {}
            Err(error) => {
                eprintln!("skipping the trace control: {error}");
                return Ok(());
            }
        }
        let temp_root = tempfile::tempdir()?;
        let root = camino::Utf8PathBuf::try_from(temp_root.path().to_path_buf())?;
        let workspace = root.join("workspace");
        let log = root.join("log");
        test_support::fs::create_dir_all(workspace.as_std_path())?;
        let run = trace_run::run_traced(trace_run::TracedRunRequest {
            program: Utf8Path::new("/bin/sh"),
            arguments: &["-c".to_owned(), "printf x > stray.txt".to_owned()],
            environment: &[],
            working_directory: &workspace,
            log_directory: &log,
        })?;
        ensure!(
            run.findings
                .paths
                .iter()
                .any(|attempt| attempt.intent == Intent::Write
                    && attempt
                        .resolved
                        .as_deref()
                        .is_some_and(|path| path.ends_with("stray.txt"))),
            "the trace reader should report the stray write, got {:?}",
            run.findings.paths
        );
    }
    Ok(())
}
