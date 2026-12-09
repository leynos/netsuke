//! Warm the Kani mutation target before the timed patch sweep.
//!
//! The first Kani frontend compile builds a cold dependency graph. Running it
//! in its own Nextest invocation leaves the second invocation's per-test and
//! whole-run budgets for the incremental patch compiles.
//!
//! This is also the only place the compile-admission evidence is observed. A
//! contended host can spend the whole 900 s allowance with no compilation unit
//! admitted, and Nextest reports that exactly as it reports a build that
//! compiled for 900 s. The observer publishes counts while the child runs, so
//! the parent Make recipe can say which of the two happened after Nextest has
//! already killed the test. See [`super::prewarm_observer`].

use anyhow::{Result, bail};
use mockable::DefaultEnv;

use super::compile_guard::{SHARED_TARGET_DIR, ensure_sandbox_is_isolated, kani_command};
use super::discovery::{is_git_work_tree, manifest_dir};
use super::prewarm_observer::{ObserverConfig, print_summary, record_path_from_env, run_observed};
use super::sandbox::Sandbox;

/// Compile the unpatched sandbox to warm the target for the mutation sweep.
///
/// Uses the same fixed sandbox and target paths as the patch test, so Cargo can
/// reuse the cold dependency build in the following Nextest invocation. The
/// observed path spawns the identical Kani command; only the output handling
/// differs, and the record path is read from the injected environment rather
/// than the process environment.
///
/// # Errors
///
/// Returns an error if sandbox creation, isolation, or Kani compilation fails.
#[test]
#[ignore = "warms the shared Kani mutation target; run via `make test-kani-mutations`"]
fn prewarm_kani_mutation_target() -> Result<()> {
    if !is_git_work_tree(manifest_dir())? {
        tracing::warn!(
            "skipping: source tree is not a git checkout; \
             operation=prewarm Kani mutation compile target; \
             repository={path}",
            path = manifest_dir()
        );
        return Ok(());
    }

    let sandbox = Sandbox::create(manifest_dir())?;
    ensure_sandbox_is_isolated(&sandbox)?;
    let target_dir = manifest_dir().join(SHARED_TARGET_DIR);
    let config =
        ObserverConfig::for_prewarm(record_path_from_env(&DefaultEnv)?, target_dir.clone());
    let observed = run_observed(&mut kani_command(&sandbox, &target_dir), &config)?;
    print_summary(&observed.record);
    if let Some(error) = observed.publication_error {
        tracing::warn!(
            failure_kind = "record_publication",
            error = %error,
            "could not publish the finished prewarm record"
        );
    }
    if let Some(stderr) = observed.failure_text {
        bail!("the unpatched tree failed its Kani frontend warm-up: {stderr}");
    }
    Ok(())
}
