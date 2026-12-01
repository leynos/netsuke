//! Shared harness for the substitution acceptance tests.
//!
//! The harness keeps three signals independent so a test cannot pass vacuously:
//! the rendered output, the observation journal, and the probe counts. The
//! negative controls run through the same verdict function as the real
//! mechanism.

use std::fmt;
use std::sync::{Arc, Mutex, PoisonError, TryLockError};

use anyhow::Result as AnyResult;
use minijinja::value::Value;
use minijinja::{Environment, Error, ErrorKind};
use rstest::fixture;

use super::{Probe, definition, register_definitions, render, strict_env};
use crate::ast::MacroDefinition;
use crate::manifest::budget::ManifestBudget;
use crate::manifest::jinja_macros::{
    DoubleInstallation, DoubleMode, MacroDouble, MacroDoubleError, MacroObservation, MacroObserver,
    install_macro_doubles,
};

/// Records each observation and can reject a run that dispatches too often.
///
/// The lock is taken with `try_lock`, so a re-entrant observation becomes a
/// typed error rather than a hang. Observation completes before the target is
/// called, so the lock is never held across delegation (TD-7).
#[derive(Clone, Default)]
pub(crate) struct RecordingObserver {
    /// Observations in dispatch order.
    observations: Arc<Mutex<Vec<MacroObservation>>>,
    /// Optional ceiling on dispatches since the last reset.
    ceiling: Option<usize>,
}

impl RecordingObserver {
    /// Construct an observer with no ceiling.
    pub(crate) fn new() -> Self {
        Self::default()
    }

    /// Construct an observer that rejects a dispatch beyond `ceiling`.
    pub(crate) fn with_ceiling(ceiling: usize) -> Self {
        Self {
            observations: Arc::default(),
            ceiling: Some(ceiling),
        }
    }

    /// Return the type-erased observer an installation registers.
    pub(crate) fn observer(&self) -> MacroObserver {
        let recorder = self.clone();
        Arc::new(move |observation| recorder.record(observation))
    }

    /// Record one observation or reject it.
    fn record(&self, observation: &MacroObservation) -> Result<(), Error> {
        let mut guard = self.observations.try_lock().map_err(|error| match error {
            TryLockError::WouldBlock => Error::new(
                ErrorKind::InvalidOperation,
                "the macro observer is already observing",
            ),
            TryLockError::Poisoned(_) => Error::new(
                ErrorKind::InvalidOperation,
                "the macro observer state is poisoned",
            ),
        })?;
        if self.ceiling.is_some_and(|ceiling| guard.len() >= ceiling) {
            return Err(Error::new(
                ErrorKind::InvalidOperation,
                "the macro observer dispatch ceiling was reached",
            ));
        }
        guard.push(observation.clone());
        Ok(())
    }

    /// Return the recorded observations.
    pub(crate) fn observations(&self) -> Vec<MacroObservation> {
        self.observations
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// Return the recorded public names in dispatch order.
    pub(crate) fn names(&self) -> Vec<String> {
        self.observations()
            .into_iter()
            .map(|observation| observation.name)
            .collect()
    }

    /// Forget every observation, resetting the dispatch ceiling.
    pub(crate) fn reset(&self) {
        self.observations
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clear();
    }
}

/// A fresh recording observer.
#[fixture]
pub(crate) fn observer() -> RecordingObserver {
    RecordingObserver::new()
}

/// Build a substitution double for `public_name`.
pub(crate) fn substitute(public_name: &str, signature: &str, body: &str) -> MacroDouble {
    MacroDouble {
        public_name: public_name.to_owned(),
        mode: DoubleMode::Substitute {
            stand_in: definition(signature, body),
        },
    }
}

/// Build a spy double for `public_name`.
pub(crate) fn spy(public_name: &str) -> MacroDouble {
    MacroDouble {
        public_name: public_name.to_owned(),
        mode: DoubleMode::Spy,
    }
}

/// The installed environment and its unmodified baseline.
pub(crate) struct Installed {
    /// Environment after installation.
    pub(crate) installed: Environment<'static>,
    /// Environment before installation.
    pub(crate) baseline: Environment<'static>,
}

/// Build the strict environment, install the probe, and register `definitions`.
pub(crate) fn prepare(
    definitions: &[MacroDefinition],
    probe: &Probe,
) -> AnyResult<(Environment<'static>, ManifestBudget)> {
    let mut env = strict_env();
    probe.install(&mut env);
    let budget = register_definitions(&mut env, definitions)?;
    Ok((env, budget))
}

/// Install `doubles`, failing the test if installation reports an error.
pub(crate) fn install_ok(
    definitions: &[MacroDefinition],
    doubles: &[MacroDouble],
    observer: &RecordingObserver,
    probe: &Probe,
) -> AnyResult<Installed> {
    let (mut env, budget) = prepare(definitions, probe)?;
    let baseline = env.clone();
    install_macro_doubles(
        &mut env,
        &DoubleInstallation {
            manifest_macros: definitions,
            doubles,
            observer: observer.observer(),
            budget: &budget,
        },
    )
    .map_err(|error| anyhow::anyhow!("installation should succeed: {error}"))?;
    Ok(Installed {
        installed: env,
        baseline,
    })
}

/// Install `doubles` and return the rejection.
pub(crate) fn install_error(
    definitions: &[MacroDefinition],
    doubles: &[MacroDouble],
    observer: &RecordingObserver,
    probe: &Probe,
) -> AnyResult<MacroDoubleError> {
    let (mut env, budget) = prepare(definitions, probe)?;
    match install_macro_doubles(
        &mut env,
        &DoubleInstallation {
            manifest_macros: definitions,
            doubles,
            observer: observer.observer(),
            budget: &budget,
        },
    ) {
        Ok(()) => anyhow::bail!("installation should have been rejected"),
        Err(error) => Ok(error),
    }
}

/// One expected observation record.
#[derive(Clone, Debug)]
pub(crate) struct ExpectedObservation {
    /// Public name that should be recorded.
    pub(crate) name: String,
    /// Bound arguments that should be recorded.
    pub(crate) args: Vec<Value>,
    /// Whether a call block should be reported.
    pub(crate) has_caller: bool,
}

/// Build one expected observation.
pub(crate) fn observed(name: &str, args: Vec<Value>, has_caller: bool) -> ExpectedObservation {
    ExpectedObservation {
        name: name.to_owned(),
        args,
        has_caller,
    }
}

/// One expected outcome of a dispatched call.
#[derive(Default)]
pub(crate) struct Expectation {
    /// Expected rendered text, if the call should succeed.
    pub(crate) rendered: Option<String>,
    /// Expected error kind, if the call should fail.
    pub(crate) error_kind: Option<ErrorKind>,
    /// Expected observation records.
    pub(crate) observations: Vec<ExpectedObservation>,
    /// Expected probe counts.
    pub(crate) probes: Vec<(String, usize)>,
}

impl Expectation {
    /// Expect the call to render `text`.
    pub(crate) fn renders(text: &str) -> Self {
        Self {
            rendered: Some(text.to_owned()),
            ..Self::default()
        }
    }

    /// Expect the call to fail with `kind`.
    pub(crate) fn fails(kind: ErrorKind) -> Self {
        Self {
            error_kind: Some(kind),
            ..Self::default()
        }
    }

    /// Attach the expected observation records.
    pub(crate) fn observing(mut self, observations: Vec<ExpectedObservation>) -> Self {
        self.observations = observations;
        self
    }

    /// Attach the expected probe counts.
    pub(crate) fn probing(mut self, probes: &[(&str, usize)]) -> Self {
        self.probes = probes
            .iter()
            .map(|(name, count)| ((*name).to_owned(), *count))
            .collect();
        self
    }
}

/// One observed render result.
pub(crate) struct Outcome {
    /// The render result.
    pub(crate) rendered: Result<String, Error>,
    /// Observations recorded during the render.
    pub(crate) observations: Vec<MacroObservation>,
    /// Probe identifiers recorded during the render.
    pub(crate) probes: Vec<String>,
}

/// Render `template` and collect all three signals.
pub(crate) fn run(
    env: &Environment<'static>,
    observer: &RecordingObserver,
    probe: &Probe,
    template: &str,
) -> Outcome {
    let rendered = render(env, template);
    Outcome {
        rendered,
        observations: observer.observations(),
        probes: probe.calls(),
    }
}

/// The first way an outcome disagreed with its expectation.
#[derive(Debug)]
pub(crate) struct Mismatch(String);

impl fmt::Display for Mismatch {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl std::error::Error for Mismatch {}

/// Compare every signal in `outcome` with `expectation`.
///
/// # Errors
///
/// Returns [`Mismatch`] naming the first signal that disagreed.
pub(crate) fn check_observed(outcome: &Outcome, expectation: &Expectation) -> Result<(), Mismatch> {
    check_rendered(outcome, expectation)?;
    check_observations(&outcome.observations, &expectation.observations)?;
    check_probes(&outcome.probes, &expectation.probes)
}

/// Compare the rendered text or error kind.
fn check_rendered(outcome: &Outcome, expectation: &Expectation) -> Result<(), Mismatch> {
    if let Some(expected) = &expectation.rendered {
        return match &outcome.rendered {
            Ok(actual) if actual == expected => Ok(()),
            Ok(actual) => Err(Mismatch(format!(
                "expected rendered text {expected:?}, got {actual:?}"
            ))),
            Err(error) => Err(Mismatch(format!(
                "expected rendered text {expected:?}, got error {error}"
            ))),
        };
    }
    let Some(expected) = expectation.error_kind else {
        return Ok(());
    };
    match &outcome.rendered {
        Ok(actual) => Err(Mismatch(format!(
            "expected error {expected:?}, got rendered text {actual:?}"
        ))),
        Err(error) if error.kind() == expected => Ok(()),
        Err(error) => Err(Mismatch(format!(
            "expected error {expected:?}, got {:?}: {error}",
            error.kind()
        ))),
    }
}

/// Compare the observation journal.
fn check_observations(
    actual: &[MacroObservation],
    expected: &[ExpectedObservation],
) -> Result<(), Mismatch> {
    if actual.len() != expected.len() {
        return Err(Mismatch(format!(
            "expected {} observations, got {}: {actual:?}",
            expected.len(),
            actual.len()
        )));
    }
    for (index, (observation, wanted)) in actual.iter().zip(expected).enumerate() {
        let observed_key = (
            observation.name.as_str(),
            observation.args.as_slice(),
            observation.has_caller,
        );
        let wanted_key = (
            wanted.name.as_str(),
            wanted.args.as_slice(),
            wanted.has_caller,
        );
        if observed_key != wanted_key {
            return Err(Mismatch(format!(
                "observation {index} expected {wanted:?}, got {observation:?}"
            )));
        }
    }
    Ok(())
}

/// Compare the probe counts.
fn check_probes(actual: &[String], expected: &[(String, usize)]) -> Result<(), Mismatch> {
    for (identifier, count) in expected {
        let seen = actual
            .iter()
            .filter(|recorded| *recorded == identifier)
            .count();
        if seen != *count {
            return Err(Mismatch(format!(
                "expected probe {identifier:?} {count} times, got {seen}: {actual:?}"
            )));
        }
    }
    Ok(())
}
