//! A4 negative controls in both double modes.
//!
//! NC1 replaces only the public global; NC2 imports the bare target. Both
//! render real text without journalling, so the mechanism verdict must reject
//! them in substitute and spy mode alike.

use anyhow::{Result as AnyResult, ensure};

use super::Probe;
use super::rebinding::{
    fixture_definitions, greet_stand_in, spy_expectation, substitute_expectation,
};
use super::support::{Expectation, RecordingObserver, check_observed, prepare, run, spy};
use crate::manifest::jinja_macros::{
    DoubleInstallation, MacroDouble, MacroDoubleError, install_bare_stand_in, install_globals_only,
};

/// The defective installation a negative control exercises.
#[derive(Clone, Copy)]
enum Control {
    /// Replace only the public global (NC1).
    GlobalOnly,
    /// Import the bare stand-in (NC2).
    BareImport,
}

impl Control {
    /// Install the control into `env`.
    fn install(
        self,
        env: &mut minijinja::Environment<'static>,
        installation: &DoubleInstallation<'_>,
    ) -> Result<(), MacroDoubleError> {
        match self {
            Self::GlobalOnly => install_globals_only(env, installation),
            Self::BareImport => install_bare_stand_in(env, installation),
        }
    }
}

/// One negative-control row.
struct ControlRow {
    /// Human-readable row label.
    label: &'static str,
    /// The control's defective installation.
    control: Control,
    /// The double the control installs.
    double: MacroDouble,
    /// Expected rendered text.
    rendered: &'static str,
    /// Expected probe counts.
    probes: Vec<(&'static str, usize)>,
    /// The mechanism expectation this control must fail.
    mechanism: Expectation,
}

/// The two negative controls in both double modes.
fn control_rows() -> Vec<ControlRow> {
    vec![
        ControlRow {
            label: "NC1 substitute",
            control: Control::GlobalOnly,
            double: greet_stand_in(),
            rendered: "Hello Ada",
            probes: vec![("original_greet", 1), ("stand_in_greet", 0)],
            mechanism: substitute_expectation(),
        },
        ControlRow {
            label: "NC2 substitute",
            control: Control::BareImport,
            double: greet_stand_in(),
            rendered: "Stand Ada",
            probes: vec![("stand_in_greet", 1), ("original_greet", 0)],
            mechanism: substitute_expectation(),
        },
        ControlRow {
            label: "NC1 spy",
            control: Control::GlobalOnly,
            double: spy("greet"),
            rendered: "Hello Ada",
            probes: vec![("original_greet", 1), ("stand_in_greet", 0)],
            mechanism: spy_expectation(),
        },
        ControlRow {
            label: "NC2 spy",
            control: Control::BareImport,
            double: spy("greet"),
            rendered: "Hello Ada",
            probes: vec![("original_greet", 1), ("stand_in_greet", 0)],
            mechanism: spy_expectation(),
        },
    ]
}

/// Each negative control renders real text with no observation.
#[test]
fn negative_controls_are_rejected_by_the_verdict() -> AnyResult<()> {
    for row in control_rows() {
        let observer = RecordingObserver::new();
        let counting_probe = Probe::default();
        let definitions = fixture_definitions();
        let (mut env, budget) = prepare(&definitions, &counting_probe)?;
        row.control
            .install(
                &mut env,
                &DoubleInstallation {
                    manifest_macros: &definitions,
                    doubles: &[row.double],
                    observer: observer.observer(),
                    budget: &budget,
                },
            )
            .map_err(|error| anyhow::anyhow!("{}: {error}", row.label))?;

        let outcome = run(&env, &observer, &counting_probe, "{{ greet('Ada') }}");
        check_observed(
            &outcome,
            &Expectation::renders(row.rendered)
                .observing(vec![])
                .probing(&row.probes),
        )
        .map_err(|error| anyhow::anyhow!("{}: {error}", row.label))?;
        ensure!(
            check_observed(&outcome, &row.mechanism).is_err(),
            "{} must not satisfy the mechanism verdict",
            row.label
        );
    }
    Ok(())
}
