//! Stage an isolated workspace for a real `netsuke` run and observe the result.
//!
//! A shallow-end run is meant to need nothing beyond Netsuke and Ninja, and to
//! write nothing beyond its declared outputs. Proving that means giving the run
//! an environment where *everything else* is a fixture this module controls: a
//! private `HOME` and XDG directories, a private `TMPDIR`, an allowlisted
//! `PATH`, and a proxy tripwire. Every one of those is captured before and after
//! the run, so the observation reports the whole change the run made, not just
//! the files it was asked for.
//!
//! Scope and reuse policy: test-only, reached through [`super`]. It stages and
//! observes; which additions are permitted is the caller's policy, kept in the
//! acceptance tests rather than here.

mod environment;
mod layout;

pub(crate) use self::layout::locate_host_utility;

use self::environment::RunEnvironment;
use self::layout::{FixtureName, Layout, UtilityName, located_netsuke, real_ninja};
use super::recording_ninja::NinjaInvocation;
use super::trace_findings::TraceFindings;
#[cfg(target_os = "linux")]
use super::trace_findings::ensure_tracer_available;
#[cfg(target_os = "linux")]
use super::trace_run;
use super::tree::{TreeDelta, TreeSnapshot};
use super::tripwire::ProxyTripwire;
use crate::bounded_process::{self, COMPILE_DEADLINE};
use anyhow::{Context, Result, ensure};
use camino::{Utf8Path, Utf8PathBuf};
#[cfg(target_os = "linux")]
use mockable::DefaultEnv;
use std::process::{Command, ExitStatus, Output};
use tempfile::TempDir;

/// An isolated workspace for one shallow-end run.
///
/// Holds the temporary root that must outlive the run, so the workspace is kept
/// alive by the caller rather than reconstructed from a path.
#[derive(Debug)]
pub struct ShallowEndWorkspace {
    /// The temporary root that owns every directory below.
    root: TempDir,
    /// The staged directories the run uses.
    layout: Layout,
    /// The workspace's tree as it was before the last run.
    workspace_before: Option<TreeSnapshot>,
    /// Every other observed tree as it was before the last run.
    other_before: Option<Vec<(&'static str, TreeSnapshot)>>,
}

impl ShallowEndWorkspace {
    /// Stage a fresh workspace from the corpus fixture named `fixture`.
    ///
    /// `fixture` names a directory under `tests/data/shallow_end/`, resolved
    /// from the test crate's manifest directory, so an integration-test crate
    /// finds it without the harness knowing where the caller lives.
    /// `utilities` names host programs the `PATH` allowlist exposes beside the
    /// shim, so a recipe that calls one still works while a probe of anything
    /// else cannot resolve.
    ///
    /// # Errors
    ///
    /// Returns an error when the fixture directory cannot be copied, a directory
    /// cannot be created, or a utility cannot be linked.
    pub fn from_fixture(fixture: &str, utilities: &[&str]) -> Result<Self> {
        let root = tempfile::tempdir().context("create shallow-end root")?;
        let fixture_name = FixtureName::new(fixture);
        let utility_names: Vec<UtilityName> = utilities
            .iter()
            .map(|utility| UtilityName::new(utility))
            .collect();
        let mut layout = Layout::stage(&root, &fixture_name, &utility_names)?;
        layout.canonicalize()?;
        Ok(Self {
            root,
            layout,
            workspace_before: None,
            other_before: None,
        })
    }

    /// Return the directory the run builds in.
    #[must_use]
    pub fn workspace(&self) -> &Utf8Path {
        &self.layout.workspace
    }

    /// Return the private `HOME` the run observed.
    #[must_use]
    pub fn home(&self) -> &Utf8Path {
        &self.layout.home
    }

    /// Return the private `TMPDIR` the run observed.
    #[must_use]
    pub fn tmp(&self) -> &Utf8Path {
        &self.layout.tmp
    }

    /// Return the directory holding the recording shim and trace logs.
    #[must_use]
    pub fn log(&self) -> &Utf8Path {
        &self.layout.log
    }

    /// Return the staged root, so a caller can inspect the whole tree.
    #[must_use]
    pub fn root(&self) -> Utf8PathBuf {
        self.layout.workspace.parent().map_or_else(
            || {
                Utf8PathBuf::from_path_buf(self.root.path().to_path_buf())
                    .unwrap_or_else(|path| Utf8PathBuf::from(path.to_string_lossy().into_owned()))
            },
            Utf8Path::to_owned,
        )
    }

    /// Run Netsuke through the recording Ninja shim, observing the whole tree.
    ///
    /// Returns the observation with the portable tier's records filled in and the
    /// trace tier absent.
    ///
    /// # Errors
    ///
    /// Returns an error when the real Ninja or the workspace's tree cannot be
    /// observed, or when the run outlives its deadline.
    pub fn run_portable(&mut self, args: &[&str]) -> Result<ShallowEndObservation> {
        let ninja_binary = real_ninja()?;
        let shim = super::recording_ninja::RecordingNinja::install(
            &self.layout.bin,
            &self.layout.log,
            &ninja_binary,
        )?;
        let tripwire = ProxyTripwire::start()?;
        let shim_path = self.layout.bin.join("ninja");
        let environment = RunEnvironment::build(&self.layout, &tripwire, shim_path.as_str());
        self.workspace_before = Some(self.capture_workspace("before the run")?);
        self.other_before = Some(self.capture_other_trees("before the run")?);
        let output = self.spawn(args, &environment.as_pairs())?;
        let delta = self.capture_delta()?;
        let other_trees = self.capture_other_deltas()?;
        let proxy_requests = tripwire.request_count();
        let proxy_request_lines = tripwire.requests();
        let proxy_port = tripwire.port()?;
        tripwire.shutdown()?;
        Ok(ShallowEndObservation {
            status: output.status,
            stdout: decode(&output.stdout),
            stderr: decode(&output.stderr),
            ninja: shim.invocations()?,
            delta,
            other_trees,
            proxy_requests,
            proxy_request_lines,
            proxy_port,
            trace: None,
        })
    }

    /// Run Netsuke under `strace`, observing the whole tree and the kernel.
    ///
    /// The real Ninja is used directly, with no shim, so the process tree the
    /// trace records is the one Netsuke and Ninja really built. Returns
    /// `Ok(None)` only when the tracer is absent and `NETSUKE_REQUIRE_STRACE` is
    /// unset; otherwise an unavailable tracer is a failure.
    ///
    /// # Errors
    ///
    /// Returns an error when the tracer is required and unavailable, when the
    /// tree cannot be observed, or when the run outlives its deadline.
    #[cfg(target_os = "linux")]
    pub fn run_traced(&mut self, args: &[&str]) -> Result<Option<ShallowEndObservation>> {
        if ensure_tracer_available(&DefaultEnv).is_err() {
            return Ok(None);
        }
        let tripwire = ProxyTripwire::start()?;
        let ninja_binary = real_ninja()?;
        let environment = RunEnvironment::build(&self.layout, &tripwire, ninja_binary.as_str());
        let binary = located_netsuke()?;
        self.workspace_before = Some(self.capture_workspace("before the run")?);
        self.other_before = Some(self.capture_other_trees("before the run")?);
        let arguments: Vec<String> = args.iter().map(|arg| (*arg).to_owned()).collect();
        let environment_pairs = environment.as_pairs();
        let traced = trace_run::run_traced(trace_run::TracedRunRequest {
            program: &binary,
            arguments: &arguments,
            environment: &environment_pairs,
            working_directory: &self.layout.workspace,
            log_directory: &self.layout.log,
        })?;
        let delta = self.capture_delta()?;
        let other_trees = self.capture_other_deltas()?;
        let proxy_requests = tripwire.request_count();
        let proxy_request_lines = tripwire.requests();
        let proxy_port = tripwire.port()?;
        tripwire.shutdown()?;
        Ok(Some(ShallowEndObservation {
            status: traced.status,
            stdout: decode(&traced.stdout),
            stderr: decode(&traced.stderr),
            ninja: Vec::new(),
            delta,
            other_trees,
            proxy_requests,
            proxy_request_lines,
            proxy_port,
            trace: Some(traced.findings),
        }))
    }

    /// Run `netsuke` with `args` in the workspace, clearing the environment.
    fn spawn(&self, args: &[&str], environment: &[(String, String)]) -> Result<Output> {
        let binary = located_netsuke()?;
        let mut command = Command::new(binary.as_std_path());
        command
            .args(args)
            .current_dir(self.layout.workspace.as_std_path())
            .env_clear();
        for (name, value) in environment {
            command.env(name, value);
        }
        bounded_process::output_within(&mut command, COMPILE_DEADLINE)
            .with_context(|| format!("run netsuke {args:?} in the shallow-end workspace"))
    }

    /// Capture the workspace, labelled by when the capture was taken.
    fn capture_workspace(&self, when: &str) -> Result<TreeSnapshot> {
        TreeSnapshot::capture(&self.layout.workspace)
            .with_context(|| format!("capture the workspace {when}"))
    }

    /// Capture the workspace after a run and compare it to the before capture.
    fn capture_delta(&self) -> Result<TreeDelta> {
        let before = self
            .workspace_before
            .as_ref()
            .context("the workspace should have been captured before the run")?;
        Ok(before.delta(&self.capture_workspace("after the run")?))
    }

    /// Return every observed tree outside the workspace, by label.
    fn other_trees(&self) -> Vec<(&'static str, &Utf8Path)> {
        vec![
            ("home", &self.layout.home),
            ("xdg-config", &self.layout.xdg.config),
            ("xdg-cache", &self.layout.xdg.cache),
            ("xdg-data", &self.layout.xdg.data),
            ("xdg-state", &self.layout.xdg.state),
            ("tmp", &self.layout.tmp),
        ]
    }

    /// Capture every observed tree outside the workspace before a run.
    fn capture_other_trees(&self, when: &str) -> Result<Vec<(&'static str, TreeSnapshot)>> {
        self.other_trees()
            .into_iter()
            .map(|(name, path)| {
                TreeSnapshot::capture(path)
                    .with_context(|| format!("capture {name} {when}"))
                    .map(|snapshot| (name, snapshot))
            })
            .collect()
    }

    /// Capture and diff every observed tree outside the workspace after a run.
    fn capture_other_deltas(&self) -> Result<Vec<ObservedTreeDelta>> {
        let before = self
            .other_before
            .as_ref()
            .context("the observed trees should have been captured before the run")?;
        let mut deltas = Vec::new();
        for &(name, ref snapshot) in before {
            let after = TreeSnapshot::capture(self.other_path(name)?)
                .with_context(|| format!("capture {name} after the run"))?;
            deltas.push(ObservedTreeDelta {
                name,
                delta: snapshot.delta(&after),
            });
        }
        Ok(deltas)
    }

    /// Return the path of an observed tree outside the workspace by label.
    fn other_path(&self, name: &'static str) -> Result<&Utf8Path> {
        self.other_trees()
            .into_iter()
            .find_map(|(label, path)| (label == name).then_some(path))
            .with_context(|| format!("the observed tree {name} should exist"))
    }
}

/// The change one observed tree outside the workspace saw during a run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ObservedTreeDelta {
    /// The tree's label, such as `home` or `xdg-cache`.
    pub name: &'static str,
    /// The change the run made to that tree.
    pub delta: TreeDelta,
}

/// The result of one shallow-end run, across both observation tiers.
#[derive(Debug)]
pub struct ShallowEndObservation {
    /// The run's exit status.
    pub status: ExitStatus,
    /// The run's standard output.
    pub stdout: String,
    /// The run's standard error.
    pub stderr: String,
    /// The portable tier's recorded Ninja invocations.
    pub ninja: Vec<NinjaInvocation>,
    /// The change the run made to its workspace.
    pub delta: TreeDelta,
    /// The change the run made to every other observed tree.
    pub other_trees: Vec<ObservedTreeDelta>,
    /// How many requests the proxy tripwire received.
    pub proxy_requests: usize,
    /// The request lines the proxy tripwire recorded, in arrival order.
    pub proxy_request_lines: Vec<String>,
    /// The listener port the proxy variables pointed at.
    pub proxy_port: u16,
    /// The trace tier's kernel evidence, when that tier ran.
    pub trace: Option<TraceFindings>,
}

impl ShallowEndObservation {
    /// Require the run to have succeeded.
    ///
    /// # Errors
    ///
    /// Returns an error naming the status and standard error when it did not.
    pub fn ensure_succeeded(&self) -> Result<()> {
        ensure!(
            self.status.success(),
            "netsuke should succeed, got status {status}: {stderr}",
            status = self.status,
            stderr = self.stderr
        );
        Ok(())
    }
}

/// Return an error when no usable real Ninja binary is available.
///
/// The probe honours `NETSUKE_REQUIRE_NINJA`: an absent Ninja is a skippable
/// error when the variable is unset, and panics while it is set.
///
/// # Errors
///
/// Returns an error when Ninja cannot be found or probed.
pub fn ensure_ninja_available() -> Result<()> {
    real_ninja().map(drop)
}

/// Decode a captured stream as lossy UTF-8.
fn decode(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

#[cfg(test)]
mod tests;
