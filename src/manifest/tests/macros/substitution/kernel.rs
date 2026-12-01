//! A3: the pure rebinding kernel against an independent oracle.
//!
//! The kernel keeps records in place, so a selected name binds to its own
//! wrapper at every prefix where the original binding existed, and an
//! unselected name never moves. The bounded-exhaustive case covers every
//! prelude up to four records over a three-name alphabet against every
//! selection, which is the completeness a Kani harness would give at the same
//! bound (see the plan's formal-verification decision).

use std::collections::BTreeMap;

use anyhow::{Result as AnyResult, ensure};

use super::{definition, macro_document};
use crate::ast::MacroDefinition;
use crate::manifest::jinja_macros::register_manifest_macros;
use crate::manifest::jinja_macros::{ImportRecord, rebind, rebuild_records, render_prelude};
use minijinja::Environment;

/// The names the exhaustive case draws from.
pub(super) const ALPHABET: [&str; 3] = ["m", "mm", "m_1"];

/// Return the index of the binding of `name` before `position`.
pub(super) fn binding_index(
    records: &[ImportRecord],
    position: usize,
    name: &str,
) -> Option<usize> {
    records
        .get(..position)?
        .iter()
        .rposition(|record| record.name == name)
}

/// Return the template bound to `name` before `position`.
pub(super) fn binding(records: &[ImportRecord], position: usize, name: &str) -> Option<String> {
    binding_index(records, position, name)
        .and_then(|index| records.get(index).map(|record| record.template.clone()))
}

/// Build a record sequence with synthetic template names.
pub(super) fn records_from(names: &[&str]) -> Vec<ImportRecord> {
    names
        .iter()
        .enumerate()
        .map(|(index, name)| ImportRecord {
            template: format!("t{index}"),
            name: (*name).to_owned(),
        })
        .collect()
}

/// Enumerate every name sequence of length at most `max_length`.
fn preludes(max_length: usize) -> Vec<Vec<&'static str>> {
    let mut all = vec![Vec::new()];
    let mut frontier = vec![Vec::new()];
    for _ in 0..max_length {
        let mut next = Vec::new();
        for prefix in &frontier {
            for name in ALPHABET {
                let mut extended = prefix.clone();
                extended.push(name);
                next.push(extended);
            }
        }
        all.extend(next.iter().cloned());
        frontier = next;
    }
    all
}

/// Enumerate every subset of `{m, mm, m_1, unbound}` as a selection.
fn selections() -> Vec<Vec<&'static str>> {
    let universe = [ALPHABET[0], ALPHABET[1], ALPHABET[2], "unbound"];
    (0_u8..16)
        .map(|mask| {
            universe
                .iter()
                .enumerate()
                .filter(|(bit, _name)| mask & (1 << bit) != 0)
                .map(|(_bit, name)| *name)
                .collect()
        })
        .collect()
}

/// Check INV-1: every record keeps its position and carries the expected
/// wrapper or its original template.
fn check_records(
    original: &[ImportRecord],
    rebound: &[ImportRecord],
    selected: &[&str],
) -> AnyResult<()> {
    ensure!(
        original.len() == rebound.len(),
        "rebinding must preserve the record count"
    );
    for (index, (before, after)) in original.iter().zip(rebound).enumerate() {
        ensure!(
            before.name == after.name,
            "record {index} changed its name from {:?} to {:?}",
            before.name,
            after.name
        );
        let expected = if selected.contains(&before.name.as_str()) {
            format!("w{index}")
        } else {
            before.template.clone()
        };
        ensure!(
            after.template == expected,
            "record {index} expected template {expected:?}, got {:?}",
            after.template
        );
    }
    Ok(())
}

/// Return every (prefix, name) pair the binding check covers.
fn prefix_cases(length: usize) -> impl Iterator<Item = (usize, &'static str)> {
    (0..=length).flat_map(|position| {
        ALPHABET
            .iter()
            .copied()
            .chain(["unbound"])
            .map(move |name| (position, name))
    })
}

/// Return the template `name` should bind at `position` after rebinding.
fn expected_binding(
    original: &[ImportRecord],
    position: usize,
    name: &str,
    selected: &[&str],
) -> Option<String> {
    match binding_index(original, position, name) {
        Some(index) if selected.contains(&name) => Some(format!("w{index}")),
        Some(_index) => binding(original, position, name),
        None => None,
    }
}

/// Check INV-2 and L-1: every prefix binds the wrapper of the record the
/// original prelude bound, and unselected names never move.
fn check_prefixes(
    original: &[ImportRecord],
    rebound: &[ImportRecord],
    selected: &[&str],
) -> AnyResult<()> {
    check_records(original, rebound, selected)?;
    for (position, name) in prefix_cases(original.len()) {
        let expected = expected_binding(original, position, name, selected);
        ensure!(
            binding(rebound, position, name) == expected,
            "prefix {position} name {name:?}: expected {expected:?}, got {:?}",
            binding(rebound, position, name)
        );
    }
    Ok(())
}

/// Every prelude up to four records rebinds positionally under every
/// selection.
#[test]
fn every_bounded_prelude_rebinds_positionally() -> AnyResult<()> {
    let cases = preludes(4);
    ensure!(
        cases.len() == 121,
        "expected 121 preludes, got {}",
        cases.len()
    );
    for names in &cases {
        let original = records_from(names);
        for selected in selections() {
            let wrappers: BTreeMap<usize, String> = original
                .iter()
                .enumerate()
                .filter(|(_index, record)| selected.contains(&record.name.as_str()))
                .map(|(index, _record)| (index, format!("w{index}")))
                .collect();
            let rebound = rebind(&original, &wrappers, &[]);
            check_prefixes(&original, &rebound, &selected)?;
        }
    }
    Ok(())
}

/// A duplicated name keeps every record, so an earlier caller still reaches
/// the earlier record.
#[test]
fn duplicate_names_keep_every_record() -> AnyResult<()> {
    let original = records_from(&["m", "mm", "m"]);
    let wrappers = BTreeMap::from([(0, "w0".to_owned()), (2, "w2".to_owned())]);
    let rebound = rebind(&original, &wrappers, &[]);

    ensure!(
        rebound.len() == 3,
        "all three records must survive, got {}",
        rebound.len()
    );
    ensure!(
        binding(&rebound, 2, "m").as_deref() == Some("w0"),
        "a caller after the first record should reach its wrapper"
    );
    ensure!(
        binding(&rebound, 3, "m").as_deref() == Some("w2"),
        "the whole prelude should bind the last record's wrapper"
    );
    Ok(())
}

/// Appended records come after every original position.
#[test]
fn appended_records_come_last() -> AnyResult<()> {
    let original = records_from(&["m"]);
    let appended = vec![("wa".to_owned(), "fresh".to_owned())];
    let rebound = rebind(&original, &BTreeMap::new(), &appended);

    ensure!(rebound.len() == 2, "the appended record must be added");
    ensure!(
        binding(&rebound, 1, "fresh").is_none(),
        "the appended record must not bind before its own position"
    );
    ensure!(
        binding(&rebound, 2, "fresh").as_deref() == Some("wa"),
        "the appended record must bind the whole prelude"
    );
    Ok(())
}

/// Rebuilding from macro definitions reproduces the production template names.
#[test]
fn rebuild_records_matches_production_names() -> AnyResult<()> {
    let definitions = vec![
        definition("alpha()", "a"),
        definition("beta(x)", "{{ x }}"),
        definition("alpha()", "again"),
    ];
    let records = rebuild_records(&definitions)?;
    let expected = vec![
        ImportRecord {
            template: "__manifest_macro_0_alpha".to_owned(),
            name: "alpha".to_owned(),
        },
        ImportRecord {
            template: "__manifest_macro_1_beta".to_owned(),
            name: "beta".to_owned(),
        },
        ImportRecord {
            template: "__manifest_macro_2_alpha".to_owned(),
            name: "alpha".to_owned(),
        },
    ];
    ensure!(
        records == expected,
        "rebuilt records should match production names: {records:?}"
    );
    ensure!(
        render_prelude(&records)
            == "{% from '__manifest_macro_0_alpha' import alpha %}{% from '__manifest_macro_1_beta' import beta %}{% from '__manifest_macro_2_alpha' import alpha %}",
        "the rendered prelude should concatenate one statement per record"
    );
    Ok(())
}

/// Rebuilding keeps every record of a duplicated name.
#[test]
fn rebuild_records_keeps_duplicate_names() -> AnyResult<()> {
    let definitions = [
        definition("m()", "first"),
        definition("mm()", "middle"),
        definition("m()", "last"),
    ];
    let records = rebuild_records(&definitions)?;
    ensure!(
        records.len() == 3,
        "all three records must be rebuilt, got {}",
        records.len()
    );
    ensure!(
        records.get(1).is_some_and(|record| record.name == "mm"),
        "the middle record must survive deduplication"
    );
    ensure!(
        records
            .get(2)
            .is_some_and(|record| record.template == "__manifest_macro_2_m"),
        "the later duplicate must keep its index"
    );
    Ok(())
}

/// Rebuilding agrees with the prelude the production registration installs.
#[test]
fn rebuild_records_matches_the_live_registration() -> AnyResult<()> {
    let mut env = Environment::new();
    let definitions = vec![definition("m()", "1"), definition("mm()", "2")];
    let document = macro_document(&definitions)?;
    register_manifest_macros(&document, &mut env)?;
    let records = rebuild_records(&definitions)?;
    let live = env
        .globals()
        .find_map(|(name, value)| {
            (name == "__netsuke_manifest_macro_imports")
                .then(|| value.as_str().map(str::to_owned))
                .flatten()
        })
        .unwrap_or_default();

    ensure!(
        render_prelude(&records) == live,
        "rebuilt prelude {rebuilt:?} should equal live prelude {live:?}",
        rebuilt = render_prelude(&records)
    );
    Ok(())
}

/// A malformed signature is reported as prelude drift, not skipped.
#[test]
fn malformed_signatures_are_reported_as_drift() -> AnyResult<()> {
    let definitions: Vec<MacroDefinition> = vec![definition("no_parameters", "x")];
    let error = rebuild_records(&definitions).expect_err("a malformed signature should fail");
    ensure!(
        matches!(
            error,
            crate::manifest::jinja_macros::MacroDoubleError::PreludeDrift { .. }
        ),
        "the rebuild failure should be prelude drift, got {error}"
    );
    Ok(())
}
