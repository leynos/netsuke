//! Steps for the unchanged-basic-workflow feature.
//!
//! These delegate to `test_support::shallow_end`, which stages an isolated
//! workspace and observes a real `netsuke` run. The step wording carries a
//! "shallow-end" or "proxy tripwire" prefix wherever a generic step would
//! otherwise collide with an existing one, because the suite already has steps
//! such as "netsuke is run without arguments" that drive a different harness.
//!
//! Suppression policy mirrors the other step modules: `rstest-bdd` generates a
//! wrapper whose presence makes `unnecessary_wraps` fire on a step that returns
//! `Result` but cannot fail, so only the two infallible setup steps carry
//! `#[expect(clippy::unnecessary_wraps)]`. A step that can fail through `?` does
//! not trip the lint and must not suppress it, or the `#[expect]` would be
//! unfulfilled and fail the build under `-D warnings`.

use anyhow::{Context, Result, ensure};
use rstest_bdd_macros::{given, then, when};
use test_support::shallow_end::{NinjaInvocation, ShallowEndObservation, ShallowEndWorkspace};

use super::super::fixtures::TestWorld;

/// What the corpus knows about one fixture: its utilities and declared outputs.
#[derive(Debug, Clone)]
struct FixtureSpec {
    /// Host utilities the fixture's recipes call.
    utilities: &'static [&'static str],
    /// Outputs the fixture declares.
    declared_outputs: &'static [&'static str],
}

impl FixtureSpec {
    /// Look up the fixture named `name`, defaulting to a fixture with no
    /// utilities or declared outputs.
    fn for_name(name: &str) -> Self {
        match name {
            "three-command" | "mixed-aggregate" => Self {
                utilities: &["tr"],
                declared_outputs: &["greeting.txt", "shout.txt", "report.txt"],
            },
            "quickstart-hello" => Self {
                utilities: &[],
                declared_outputs: &["hello.txt"],
            },
            "quickstart-vars" => Self {
                utilities: &[],
                declared_outputs: &["greeting.txt"],
            },
            _ => Self {
                utilities: &[],
                declared_outputs: &[],
            },
        }
    }
}

/// The scenario's shallow-end state.
///
/// A scenario sets the fixture in one step and asserts against it in later ones,
/// so the fixture's declared outputs are tracked beside the workspace rather than
/// repeated in every step.
#[derive(Default)]
struct ShallowEndState {
    /// The corpus fixture staged for this scenario.
    fixture: Option<FixtureSpec>,
    /// The staged workspace, once the fixture step has run.
    workspace: Option<ShallowEndWorkspace>,
    /// The observation of the scenario's run, once it has completed.
    observation: Option<ShallowEndObservation>,
    /// Whether the scenario skipped because Ninja was unavailable.
    skipped: bool,
}

impl ShallowEndState {
    /// Return the observation, failing when no run has completed.
    fn observation(&self) -> Result<&ShallowEndObservation> {
        self.observation
            .as_ref()
            .context("the shallow-end run should have produced an observation")
    }

    /// Return the staged workspace, failing when no fixture step has run.
    fn workspace(&self) -> Result<&ShallowEndWorkspace> {
        self.workspace
            .as_ref()
            .context("a shallow-end fixture should have been staged")
    }

    /// Return the first recorded Ninja invocation from the portable tier.
    fn invocation(&self) -> Result<&NinjaInvocation> {
        self.observation()?
            .ninja
            .first()
            .context("the portable tier should record one Ninja invocation")
    }

    /// Return the fixture's declared outputs.
    fn declared_outputs(&self) -> &'static [&'static str] {
        self.fixture
            .as_ref()
            .map_or(&[], |fixture| fixture.declared_outputs)
    }
}

/// Run `with` against the scenario's shallow-end state.
///
/// The BDD world has no field for this state, and adding one would edit the
/// shared fixture for a single feature, so the state lives in a thread-local
/// `RefCell` scoped to the scenario's own test thread. Each generated scenario
/// runs in its own test, and nextest runs each test in its own process, so the
/// state cannot leak between scenarios.
fn state<R>(with: impl FnOnce(&mut ShallowEndState) -> R) -> R {
    thread_local! {
        /// State for the current scenario thread.
        static STATE: std::cell::RefCell<ShallowEndState> =
            std::cell::RefCell::new(ShallowEndState::default());
    }
    STATE.with(|cell| with(&mut cell.borrow_mut()))
}

#[expect(
    clippy::unnecessary_wraps,
    reason = "rstest-bdd macro generates Result wrapper; FIXME: https://github.com/leynos/rstest-bdd/issues/381"
)]
#[given("an isolated environment providing only Netsuke and Ninja")]
pub(crate) fn isolated_environment(_world: &TestWorld) -> Result<()> {
    // The isolated environment is staged when the fixture is named, because the
    // workspace needs the fixture's utility allowlist. This step documents the
    // scenario's precondition and resets the state for the scenario.
    state(|state| *state = ShallowEndState::default());
    Ok(())
}

#[expect(
    clippy::unnecessary_wraps,
    reason = "rstest-bdd macro generates Result wrapper; FIXME: https://github.com/leynos/rstest-bdd/issues/381"
)]
#[given("a proxy tripwire that records network requests")]
pub(crate) fn proxy_tripwire(_world: &TestWorld) -> Result<()> {
    // The tripwire is started as part of `run_portable`, which reads its request
    // count into the observation. This step records the scenario's expectation.
    Ok(())
}

#[given("the shallow-end fixture {fixture:string}")]
pub(crate) fn shallow_end_fixture(_world: &TestWorld, fixture: &str) -> Result<()> {
    let spec = FixtureSpec::for_name(fixture);
    let workspace = ShallowEndWorkspace::from_fixture(fixture, spec.utilities)
        .with_context(|| format!("stage the shallow-end fixture {fixture}"))?;
    state(|state| {
        state.fixture = Some(spec);
        state.workspace = Some(workspace);
        state.observation = None;
    });
    Ok(())
}

#[when("netsuke is run without arguments in the shallow-end workspace")]
pub(crate) fn run_shallow_end(_world: &TestWorld) -> Result<()> {
    run_with(&[])
}

#[when("netsuke is run with arguments {args:string} in the shallow-end workspace")]
pub(crate) fn run_shallow_end_with(_world: &TestWorld, args: &str) -> Result<()> {
    let arguments: Vec<&str> = args.split_whitespace().collect();
    run_with(&arguments)
}

/// Run the staged workspace with `args` and record the observation.
#[expect(
    clippy::print_stderr,
    reason = "test harness: an unavailable Ninja must report the skip in captured test output"
)]
fn run_with(args: &[&str]) -> Result<()> {
    if let Err(error) = test_support::shallow_end::ensure_ninja_available() {
        eprintln!("skipping the shallow-end scenario: {error}");
        state(|state| state.skipped = true);
        return Ok(());
    }
    let observation = state(|state| -> Result<ShallowEndObservation> {
        let workspace = state
            .workspace
            .as_mut()
            .context("a shallow-end fixture should have been staged")?;
        workspace.run_portable(args)
    })?;
    state(|state| state.observation = Some(observation));
    Ok(())
}

#[then("the shallow-end file {path:string} should not exist")]
pub(crate) fn file_absent(_world: &TestWorld, path: &str) -> Result<()> {
    state(|state| -> Result<()> {
        if state.skipped {
            return Ok(());
        }
        let workspace = state.workspace()?;
        ensure!(
            !test_support::fs::exists(workspace.workspace().join(path)),
            "the file {path} should not exist after the run, but it does"
        );
        Ok(())
    })
}

#[then("the shallow-end run should succeed")]
pub(crate) fn run_succeeded(_world: &TestWorld) -> Result<()> {
    state(|state| -> Result<()> {
        if state.skipped {
            return Ok(());
        }
        state.observation()?.ensure_succeeded()
    })
}

#[then("Ninja should have planned exactly the command {command:string}")]
pub(crate) fn ninja_planned(_world: &TestWorld, command: &str) -> Result<()> {
    state(|state| -> Result<()> {
        if state.skipped {
            return Ok(());
        }
        let invocation = state.invocation()?;
        ensure!(
            invocation.planned_commands == vec![command.to_owned()],
            "Ninja should have planned exactly {command:?}, but planned {:?}",
            invocation.planned_commands
        );
        Ok(())
    })
}

#[then("the shallow-end file {path:string} should contain exactly {contents:string}")]
pub(crate) fn file_contents(_world: &TestWorld, path: &str, contents: &str) -> Result<()> {
    state(|state| -> Result<()> {
        if state.skipped {
            return Ok(());
        }
        let workspace = state.workspace()?;
        let actual = test_support::fs::read_to_string(workspace.workspace().join(path))
            .with_context(|| format!("read the shallow-end file {path}"))?;
        let expected = unescape(contents);
        ensure!(
            actual == expected,
            "the file {path} should contain {expected:?}, but held {actual:?}"
        );
        Ok(())
    })
}

#[then("the workspace should gain only the declared outputs and Ninja's log")]
pub(crate) fn gain_only_outputs(_world: &TestWorld) -> Result<()> {
    state(|state| -> Result<()> {
        if state.skipped {
            return Ok(());
        }
        let observation = state.observation()?;
        let mut permitted: Vec<&str> = state.declared_outputs().to_vec();
        permitted.push(".ninja_log");
        let added = observation.delta.added_paths();
        let unexpected: Vec<_> = added
            .iter()
            .filter(|path| !permitted.iter().any(|declared| path.as_str() == *declared))
            .collect();
        ensure!(
            unexpected.is_empty(),
            "the run added {unexpected:?}, which are not the declared outputs {permitted:?}"
        );
        Ok(())
    })
}

#[then("no generated runtime state should exist")]
pub(crate) fn no_runtime_state(_world: &TestWorld) -> Result<()> {
    state(|state| -> Result<()> {
        if state.skipped {
            return Ok(());
        }
        let observation = state.observation()?;
        let state_paths: Vec<_> = observation
            .delta
            .added_paths()
            .into_iter()
            .filter(|path| path.as_str().starts_with(".netsuke/"))
            .collect();
        ensure!(
            state_paths.is_empty(),
            "the run created generated runtime state: {state_paths:?}"
        );
        Ok(())
    })
}

#[then("the proxy tripwire should have recorded no requests")]
pub(crate) fn no_proxy_requests(_world: &TestWorld) -> Result<()> {
    state(|state| -> Result<()> {
        if state.skipped {
            return Ok(());
        }
        let observation = state.observation()?;
        ensure!(
            observation.proxy_requests == 0,
            "the tripwire recorded {} request(s)",
            observation.proxy_requests
        );
        Ok(())
    })
}

#[then("the recorded build file should bind {binding:string} only on {output:string}")]
pub(crate) fn build_file_binding(_world: &TestWorld, binding: &str, output: &str) -> Result<()> {
    state(|state| -> Result<()> {
        if state.skipped {
            return Ok(());
        }
        let invocation = state.invocation()?;
        // The helper scopes the lookup to the named edge, so a binding on a
        // neighbouring edge cannot satisfy it, which is what makes "only on"
        // true.
        let bindings = test_support::ninja_edge::edge_pool_bindings(&invocation.build_file, output)
            .with_context(|| format!("the build file should have an edge for {output}"))?;
        ensure!(
            bindings.iter().any(|line| line.as_str() == binding),
            "the edge for {output} should bind {binding:?}, but binds {bindings:?}"
        );
        let binding_edges = count_edges_binding(invocation, binding);
        ensure!(
            binding_edges == 1,
            "exactly one edge should bind {binding:?}, but {binding_edges} do"
        );
        Ok(())
    })
}

/// Count the build edges in `invocation` whose local bindings include `binding`.
fn count_edges_binding(invocation: &NinjaInvocation, binding: &str) -> usize {
    invocation
        .build_file
        .lines()
        .filter_map(|line| line.trim_start().strip_prefix("build "))
        .filter_map(|rest| rest.split(':').next())
        .filter_map(|outputs| outputs.split_whitespace().next())
        .filter(|output| {
            test_support::ninja_edge::edge_pool_bindings(&invocation.build_file, output)
                .is_ok_and(|found| found.iter().any(|line| line.as_str() == binding))
        })
        .count()
}

/// Interpret the `\n` escapes a Gherkin string carries as real newlines.
fn unescape(value: &str) -> String {
    value.replace("\\n", "\n")
}
