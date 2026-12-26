//! Negative controls proving each closure assertion observes a real violation.
//!
//! A clean corpus run passes every closure check; these controls show that the
//! checks fail for the intended reason when a run actually misbehaves. Each
//! control stages a fresh isolated workspace with one small manifest and runs
//! it through the real binary, so a detector that never fires would be exposed.
//!
//! Scope and reuse policy: local to the shallow-end acceptance crate. The
//! fixture manifests live beside this module under `controls/`.

use super::observation::{self, StateScaffolding};
#[cfg(target_os = "linux")]
use super::{process_closure, trace_closure};
use anyhow::{Context, Result, ensure};
use camino::Utf8PathBuf;
use test_support::shallow_end::ShallowEndWorkspace;

/// Read the control manifest named `name`.
fn manifest(name: &str) -> Result<String> {
    let path = Utf8PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/shallow_end_acceptance/controls")
        .join(name);
    test_support::fs::read_to_string(&path).with_context(|| format!("read control manifest {path}"))
}

/// Stage a workspace whose Netsukefile is `contents`.
fn staged(contents: &str, utilities: &[&str]) -> Result<ShallowEndWorkspace> {
    let workspace = ShallowEndWorkspace::from_fixture("quickstart-hello", utilities)?;
    test_support::fs::write(workspace.workspace().join("Netsukefile"), contents)?;
    Ok(workspace)
}

/// Send `contents` through a staged workspace and return its portable run.
fn portable(
    contents: &str,
    utilities: &[&str],
) -> Result<test_support::shallow_end::ShallowEndObservation> {
    let mut workspace = staged(contents, utilities)?;
    workspace.run_portable(&[])
}

#[test]
fn a_recipe_writing_generated_runtime_state_is_reported() -> Result<()> {
    if super::skip_without_ninja() {
        return Ok(());
    }
    let observation = portable(&manifest("state_record.yaml")?, &["mkdir"])?;
    let error =
        observation::assert_no_generated_runtime_state(&observation.delta, StateScaffolding::None)
            .expect_err("a .netsuke write must be reported as generated runtime state");

    ensure!(
        error.to_string().contains("generated runtime state"),
        "the failure should name generated runtime state, got {error}"
    );
    ensure!(
        error.to_string().contains(".netsuke/state"),
        "the failure should name the state path, got {error}"
    );
    Ok(())
}

#[test]
fn a_home_cache_write_is_reported_by_the_portable_tier() -> Result<()> {
    if super::skip_without_ninja() {
        return Ok(());
    }
    let observation = portable(&manifest("home_cache_write.yaml")?, &["mkdir"])?;
    let error =
        observation::assert_filesystem_closure(&observation, &["out.txt"], StateScaffolding::None)
            .expect_err("a write under HOME/.cache must fail the closure");

    ensure!(
        error.to_string().contains("home"),
        "the failure should name the observed home tree, got {error}"
    );
    Ok(())
}

/// Run the named control fixture through the trace tier and return the
/// write-closure failure message, or `None` when the tracer is unavailable.
#[cfg(target_os = "linux")]
#[expect(
    clippy::print_stderr,
    reason = "test harness: an unavailable tracer must report the skip in captured test output"
)]
fn traced_write_closure_error(fixture: &str, utilities: &[&str]) -> Result<Option<String>> {
    if super::skip_without_ninja() {
        return Ok(None);
    }
    let mut workspace = staged(&manifest(fixture)?, utilities)?;
    let Some(observation) = workspace.run_traced(&[])? else {
        eprintln!("skipping the trace control: tracer unavailable");
        return Ok(None);
    };
    let roots = trace_closure::allowed_write_roots(workspace.workspace(), workspace.tmp());
    let error = trace_closure::assert_trace_write_closure(&observation, &roots)
        .expect_err("the trace should report the control's write outside the permitted roots");
    Ok(Some(error.to_string()))
}

#[test]
fn a_create_and_delete_under_home_is_invisible_to_the_portable_tier() -> Result<()> {
    if super::skip_without_ninja() {
        return Ok(());
    }
    let observation = portable(&manifest("home_create_delete.yaml")?, &["rm"])?;
    observation::assert_filesystem_closure(&observation, &["out.txt"], StateScaffolding::None)
        .context("the portable tree snapshot should not see a transient write")?;
    Ok(())
}

#[cfg(target_os = "linux")]
#[rstest::rstest]
#[case::home_cache("home_cache_write.yaml", &["mkdir"], "permitted roots")]
#[case::home_create_delete("home_create_delete.yaml", &["rm"], "/y")]
fn trace_tier_reports_writes_outside_home(
    #[case] fixture: &str,
    #[case] utilities: &[&str],
    #[case] expected: &str,
) -> Result<()> {
    let Some(failure) = traced_write_closure_error(fixture, utilities)? else {
        return Ok(());
    };
    ensure!(
        failure.contains(expected),
        "the failure should mention {expected:?}, got {failure}"
    );
    Ok(())
}

#[cfg(target_os = "linux")]
#[expect(
    clippy::print_stderr,
    reason = "test harness: an unavailable tracer must report the skip in captured test output"
)]
#[test]
fn a_template_shell_helper_is_reported_as_a_probe() -> Result<()> {
    if super::skip_without_ninja() {
        return Ok(());
    }
    let mut workspace = staged(&manifest("shell_helper.yaml")?, &["sh", "tr"])?;
    let Some(observation) = workspace.run_traced(&[])? else {
        eprintln!("skipping the trace control: tracer unavailable");
        return Ok(());
    };
    observation.ensure_succeeded()?;
    let trace = observation
        .trace
        .as_ref()
        .context("the traced control should carry findings")?;
    let netsuke_pid = trace
        .programs
        .iter()
        .find(|program| program.program.ends_with("netsuke"))
        .context("the trace should record Netsuke as the root program")?
        .pid;
    let extra_child = trace.tree.children_of(netsuke_pid).into_iter().find(|pid| {
        trace
            .programs
            .iter()
            .find(|program| program.pid == *pid)
            .is_some_and(|program| !program.program.ends_with("ninja"))
    });
    ensure!(
        extra_child.is_some(),
        "the shell helper should add a direct child of Netsuke that is not Ninja"
    );
    let error = process_closure::assert_process_closure(&observation, &[])
        .expect_err("the extra Netsuke child must fail the process closure");
    ensure!(
        error.to_string().contains("direct child"),
        "the failure should report Netsuke's direct children, got {error}"
    );
    Ok(())
}

#[test]
fn a_fetch_control_reaches_the_proxy_tripwire() -> Result<()> {
    if super::skip_without_ninja() {
        return Ok(());
    }
    let observation = portable(&manifest("fetch_tripwire.yaml")?, &[])?;
    ensure!(
        !observation.status.success(),
        "a refused fetch should make Netsuke exit non-zero"
    );
    ensure!(
        observation.proxy_requests >= 1,
        "the tripwire should record the fetch's CONNECT request, got {}",
        observation.proxy_requests
    );
    ensure!(
        observation
            .proxy_request_lines
            .iter()
            .any(|line| line.starts_with("CONNECT shallow-end-tripwire.invalid:443")),
        "the tripwire should record CONNECT shallow-end-tripwire.invalid:443, got {:?}",
        observation.proxy_request_lines
    );
    Ok(())
}

#[cfg(target_os = "linux")]
#[expect(
    clippy::print_stderr,
    reason = "test harness: an unavailable tracer must report the skip in captured test output"
)]
#[test]
fn a_fetch_control_reaches_the_network_in_the_trace() -> Result<()> {
    if super::skip_without_ninja() {
        return Ok(());
    }
    let mut workspace = staged(&manifest("fetch_tripwire.yaml")?, &[])?;
    let Some(observation) = workspace.run_traced(&[])? else {
        eprintln!("skipping the trace control: tracer unavailable");
        return Ok(());
    };
    ensure!(
        !observation.status.success(),
        "a refused fetch should make Netsuke exit non-zero"
    );
    ensure!(
        observation.proxy_requests >= 1,
        "the tripwire should record the fetch's CONNECT request"
    );
    let trace = observation
        .trace
        .as_ref()
        .context("the traced control should carry findings")?;
    let port = observation.proxy_port;
    let port_pattern = format!("htons({port})");
    ensure!(
        trace.network.iter().any(|attempt| {
            attempt.family.starts_with("AF_INET") && attempt.address.contains(&port_pattern)
        }),
        "the trace should show an AF_INET connect to the tripwire port {port}, got {:?}",
        trace.network
    );
    Ok(())
}
