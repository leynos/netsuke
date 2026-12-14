//! Property tests: the resolver inspects exactly the oracle's prefix.
//!
//! The oracle scans the candidate grid row-major and stops at the first cell
//! whose probe is a hit or a fault, exactly as the model in the Verus kernel
//! states. Expected candidate paths are built from literal fragments, never
//! from production's join, so a join change disagrees here. The recording
//! inspection panics on any path the oracle did not predict.

use crate::shell_selection::{HostFamily, ShellName, ShellSelection};
use crate::trusted_shell::error::{
    Inspection, ShellResolutionError, SystemLocationCause, SystemLocationFault, UnavailableCause,
};
use crate::trusted_shell::registry::ConfiguredShell;
use crate::trusted_shell::resolved::ResolvedSelection;
use crate::trusted_shell::resolver::{HostLookups, ShellResolver};
use crate::trusted_shell::search_path::TrustedEnvironment;
use camino::Utf8Path;
use proptest::prelude::*;
use proptest::test_runner::TestCaseError;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::ffi::OsString;
use std::io;
use std::rc::Rc;

/// Classify one probe outcome the oracle models.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Probe {
    /// A regular executable.
    Hit,
    /// Absent or unusable; the search continues.
    Miss,
    /// An inspection error; the search stops.
    Fault,
}

/// Draw a grid of one to four directories by one to four extensions.
fn grid_strategy() -> impl Strategy<Value = (usize, usize, Vec<Probe>)> {
    (1usize..=4, 1usize..=4).prop_flat_map(|(rows, columns)| {
        let cells = rows * columns;
        (
            Just(rows),
            Just(columns),
            prop::collection::vec(
                prop_oneof![Just(Probe::Hit), Just(Probe::Miss), Just(Probe::Fault)],
                cells..=cells,
            ),
        )
    })
}

/// The candidate path for one cell, built from literal fragments.
fn candidate(row: usize, column: usize) -> String {
    format!("C:\\d{row}\\tool.e{column}")
}

/// The Windows `PATH` for `rows` distinct directories.
fn path_value(rows: usize) -> String {
    (0..rows)
        .map(|row| format!("C:\\d{row}"))
        .collect::<Vec<_>>()
        .join(";")
}

/// The Windows `PATHEXT` for `columns` distinct extensions.
fn pathext_value(columns: usize) -> String {
    (0..columns)
        .map(|column| format!(".E{column}"))
        .collect::<Vec<_>>()
        .join(";")
}

/// The outcome the oracle predicts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Expected {
    /// The search resolves this executable.
    Found(String),
    /// The search stops at an inspection fault.
    Fault,
    /// Every candidate misses.
    Exhausted,
}

/// One table entry: a row, a column, and the probe at that cell.
type TableRow = (usize, usize, Probe);

/// The expected inspections and outcome for one grid.
///
/// The oracle selects the least decisive cell with `min_by_key` over an
/// unordered table, so it does not repeat the production traversal's loop
/// nesting. The inspected prefix is the table filtered to cells at or before
/// the decision and sorted by (row, column). Paths are built from literal
/// fragments, never from production's join.
pub(super) fn oracle(
    rows: usize,
    columns: usize,
    probes: &[Probe],
) -> Result<(Vec<String>, Expected), String> {
    let table = (0..rows)
        .flat_map(|row| (0..columns).map(move |column| (row, column)))
        .map(|(row, column)| {
            probes
                .get(row * columns + column)
                .copied()
                .map(|probe| (row, column, probe))
                .ok_or_else(|| format!("the grid has one probe per cell, missing {row} {column}"))
        })
        .collect::<Result<Vec<TableRow>, String>>()?;
    let decision = table
        .iter()
        .filter(|(_, _, probe)| *probe != Probe::Miss)
        .min_by_key(|(row, column, _)| (*row, *column));
    let Some((row, column, probe)) = decision.copied() else {
        let inspected = table
            .iter()
            .map(|(row, column, _)| candidate(*row, *column))
            .collect();
        return Ok((inspected, Expected::Exhausted));
    };
    let mut prefix: Vec<TableRow> = table
        .iter()
        .filter(|(at_row, at_column, _)| (*at_row, *at_column) <= (row, column))
        .copied()
        .collect();
    prefix.sort_by_key(|(at_row, at_column, _)| (*at_row, *at_column));
    let inspected = prefix
        .iter()
        .map(|(at_row, at_column, _)| candidate(*at_row, *at_column))
        .collect();
    let expected = match probe {
        Probe::Hit => Expected::Found(candidate(row, column)),
        Probe::Fault => Expected::Fault,
        Probe::Miss => return Err("the decisive cell must not be a miss".to_owned()),
    };
    Ok((inspected, expected))
}

/// Build the configured shell the property resolves.
fn configured() -> ConfiguredShell {
    ConfiguredShell {
        name: ShellName::parse("tool").expect("the fixture name is valid"),
        executable: "tool".to_owned(),
        args: vec!["-c".to_owned()],
    }
}

/// Run one grid through production and compare with the oracle.
///
/// Returns the first disagreement as a message so the property and the
/// enumeration can both report the exact grid.
pub(super) fn check(rows: usize, columns: usize, probes: &[Probe]) -> Result<(), String> {
    let resolver = resolver_for(rows, columns)?;
    let outcomes = outcomes_for(rows, columns, probes);
    let seen = Rc::new(RefCell::new(Vec::new()));
    let recorder = Rc::clone(&seen);
    let inspect = move |path: &Utf8Path| {
        let text = path.as_str().to_owned();
        recorder.borrow_mut().push(text.clone());
        match outcomes.get(&text) {
            Some(Ok(inspection)) => Ok(*inspection),
            Some(Err(kind)) => Err(io::Error::from(*kind)),
            None => Err(io::Error::other(format!("unexpected inspection of {text}"))),
        }
    };
    let lookups = HostLookups {
        inspect,
        locate_power_shell: || {
            Err(SystemLocationFault {
                expected: None,
                cause: SystemLocationCause::DirectoryUnusable,
            })
        },
    };
    let selection = ShellSelection::Named(ShellName::parse("tool").expect("valid name"));
    let result = resolver.resolve(&selection, &lookups);
    let (expected_seen, expected) = oracle(rows, columns, probes)?;
    let observed = seen.borrow().clone();
    compare(&observed, &expected_seen, expected, result)
}

/// Build the fixture resolver for one grid.
fn resolver_for(rows: usize, columns: usize) -> Result<ShellResolver, String> {
    let environment = TrustedEnvironment::new(
        HostFamily::Windows,
        Some(OsString::from(path_value(rows))),
        Some(OsString::from(pathext_value(columns))),
    );
    ShellResolver::new(environment, vec![configured()])
        .map_err(|error| format!("the fixture registry should be admissible: {error}"))
}

/// Build the declared outcome map for one grid.
fn outcomes_for(
    rows: usize,
    columns: usize,
    probes: &[Probe],
) -> BTreeMap<String, Result<Inspection, io::ErrorKind>> {
    (0..rows)
        .flat_map(|row| {
            (0..columns).map(move |column| {
                let probe = probes
                    .get(row * columns + column)
                    .copied()
                    .expect("the grid has one probe per cell");
                let outcome = match probe {
                    Probe::Hit => Ok(Inspection::Executable),
                    Probe::Miss => Ok(Inspection::Missing),
                    Probe::Fault => Err(io::ErrorKind::TimedOut),
                };
                (candidate(row, column), outcome)
            })
        })
        .collect()
}

/// Compare the recorded inspections and outcome with the oracle.
fn compare(
    seen: &[String],
    expected_seen: &[String],
    expected: Expected,
    result: Result<ResolvedSelection, ShellResolutionError>,
) -> Result<(), String> {
    if seen != expected_seen {
        return Err(format!("inspected {seen:?}, expected {expected_seen:?}"));
    }
    match expected {
        Expected::Found(wanted) => match result {
            Ok(ResolvedSelection::Shell(shell)) if shell.executable().as_str() == wanted => Ok(()),
            other => Err(format!(
                "expected the resolved shell at {wanted}, got {other:?}"
            )),
        },
        Expected::Fault => match result {
            Err(ShellResolutionError::Unavailable {
                cause: UnavailableCause::Inspection { .. },
                ..
            }) => Ok(()),
            other => Err(format!(
                "expected an inspection fault to stop the search, got {other:?}"
            )),
        },
        Expected::Exhausted => match result {
            Err(ShellResolutionError::Unavailable {
                cause: UnavailableCause::NotOnSearchPath { .. },
                ..
            }) => Ok(()),
            other => Err(format!("expected an exhausted search, got {other:?}")),
        },
    }
}

proptest! {
    /// The resolver inspects exactly the oracle's prefix and reports its result.
    #[test]
    fn the_resolver_inspects_the_oracle_prefix(
        (rows, columns, probes) in grid_strategy(),
    ) {
        if let Err(message) = check(rows, columns, &probes) {
            return Err(TestCaseError::fail(message));
        }
    }
}

/// A repeated directory is inspected twice and shares one outcome by path.
#[test]
fn a_duplicate_directory_is_inspected_per_position() {
    let environment = TrustedEnvironment::new(
        HostFamily::Windows,
        Some(OsString::from("C:\\d0;C:\\d0")),
        Some(OsString::from(".E0")),
    );
    let resolver = ShellResolver::new(environment, vec![configured()])
        .expect("the fixture registry is admissible");
    let seen = Rc::new(RefCell::new(Vec::new()));
    let recorder = Rc::clone(&seen);
    let inspect = move |path: &Utf8Path| {
        recorder.borrow_mut().push(path.as_str().to_owned());
        Ok(Inspection::Missing)
    };
    let lookups = HostLookups {
        inspect,
        locate_power_shell: || {
            Err(SystemLocationFault {
                expected: None,
                cause: SystemLocationCause::DirectoryUnusable,
            })
        },
    };
    let selection = ShellSelection::Named(ShellName::parse("tool").expect("valid name"));
    assert!(
        resolver.resolve(&selection, &lookups).is_err(),
        "two misses should exhaust the search"
    );
    assert_eq!(
        seen.borrow().clone(),
        vec!["C:\\d0\\tool.e0".to_owned(), "C:\\d0\\tool.e0".to_owned()],
        "each duplicated position should be inspected in order"
    );
}
