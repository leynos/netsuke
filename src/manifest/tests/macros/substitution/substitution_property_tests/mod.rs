//! A2 and A3 properties: rebuilt preludes and rebinding over larger inputs.
//!
//! The `property_tests` path segment is load-bearing: `make proptest` selects
//! modules whose final segment ends in `proptests` or `property_tests`, and a
//! misnamed module would be skipped without failing anything.

pub(crate) mod equivalence;
pub(crate) mod scanner;

use std::collections::BTreeMap;

use minijinja::Environment;
use proptest::prelude::*;

use super::kernel::{ALPHABET, binding, binding_index, records_from};
use super::support::{RecordingObserver, install_ok, substitute};
use super::{Probe, definition, macro_document, prelude};
use crate::ast::MacroDefinition;
use crate::manifest::jinja_macros::{
    rebind, rebuild_records, register_manifest_macros, render_prelude,
};

/// The macro names a generated manifest draws from.
const NAMES: [&str; 4] = ["m", "mm", "m_1", "compile_cmd"];

proptest! {
    /// INV-3: the rebuilt prelude equals the live registration for any macro
    /// list, including duplicates, and no macros means no prelude global.
    #[test]
    fn rebuilt_prelude_matches_the_live_registration(
        names in prop::collection::vec(prop::sample::select(NAMES.to_vec()), 0..=8),
    ) {
        let definitions: Vec<MacroDefinition> = names
            .iter()
            .map(|name| definition(&format!("{name}()"), "body"))
            .collect();
        let mut env = Environment::new();
        let document = macro_document(&definitions)
            .map_err(|error| TestCaseError::fail(format!("fixture document: {error}")))?;
        register_manifest_macros(&document, &mut env)
            .map_err(|error| TestCaseError::fail(format!("registration: {error}")))?;
        let records = rebuild_records(&definitions)
            .map_err(|error| TestCaseError::fail(format!("rebuild: {error}")))?;
        let live = prelude(&env);

        if definitions.is_empty() {
            prop_assert!(
                live.is_none(),
                "a manifest with no macros must not gain a prelude"
            );
        } else {
            let rebuilt = render_prelude(&records);
            prop_assert_eq!(
                live.as_deref(),
                Some(rebuilt.as_str()),
                "the rebuilt prelude should match the live registration"
            );
        }
    }

    /// L-1 and INV-2 over up to twelve records: every selected record binds its
    /// own wrapper at every prefix, and unselected records never move.
    #[test]
    fn rebinding_matches_the_binding_oracle(
        generated in prop::collection::vec(
            (prop::sample::select(ALPHABET.to_vec()), any::<bool>()),
            0..=12,
        ),
    ) {
        let names: Vec<&str> = generated.iter().map(|(name, _selected)| *name).collect();
        let original = records_from(&names);
        let wrappers: BTreeMap<usize, String> = generated
            .iter()
            .enumerate()
            .filter(|(_index, (_name, selected))| *selected)
            .map(|(index, _entry)| (index, format!("w{index}")))
            .collect();
        let rebound = rebind(&original, &wrappers, &[]);

        prop_assert_eq!(
            rebound.len(),
            original.len(),
            "rebinding must preserve the record count"
        );
        for (position, (before, after)) in original.iter().zip(&rebound).enumerate() {
            prop_assert_eq!(
                &after.name,
                &before.name,
                "record {} changed its name",
                position
            );
            let expected = wrappers
                .get(&position)
                .cloned()
                .unwrap_or_else(|| before.template.clone());
            prop_assert_eq!(
                &after.template,
                &expected,
                "record {} rebound to the wrong template",
                position
            );
        }
        for position in 0..=original.len() {
            for name in ALPHABET.iter().copied().chain(["unbound"]) {
                let expected = match binding_index(&original, position, name) {
                    Some(index) if wrappers.contains_key(&index) => Some(format!("w{index}")),
                    Some(_index) => binding(&original, position, name),
                    None => None,
                };
                prop_assert_eq!(
                    binding(&rebound, position, name),
                    expected,
                    "prefix {} name {:?} bound the wrong template",
                    position,
                    name
                );
            }
        }
    }
}

/// Return the callee for `index`, if the generated case has one.
///
/// A callee may be defined earlier or later; the property rejects cyclic
/// cases, so the model always terminates.
fn callee_of(callees: &[Option<usize>], index: usize, names_len: usize) -> Option<usize> {
    callees
        .get(index)
        .copied()
        .flatten()
        .filter(|target| *target < names_len && *target != index)
}

/// Return whether the generated call graph contains a cycle.
///
/// Kahn's algorithm over the generated edges: a graph is acyclic exactly when
/// every node can be removed with its incoming edges.
fn introduces_cycle(callees: &[Option<usize>]) -> bool {
    let mut indegree = indegrees(callees);
    removable_count(callees, &mut indegree) < callees.len()
}

/// Count the incoming generated edges for each node.
fn indegrees(callees: &[Option<usize>]) -> Vec<usize> {
    let mut indegree = vec![0_usize; callees.len()];
    for target in callees.iter().flatten().copied() {
        if let Some(slot) = indegree.get_mut(target) {
            *slot += 1;
        }
    }
    indegree
}

/// Remove nodes with no incoming edge and return how many were removed.
fn removable_count(callees: &[Option<usize>], indegree: &mut [usize]) -> usize {
    let mut ready: Vec<usize> = (0..indegree.len())
        .filter(|index| indegree.get(*index) == Some(&0))
        .collect();
    let mut removed = 0;
    while let Some(index) = ready.pop() {
        removed += 1;
        release_target(callees, indegree, index, &mut ready);
    }
    removed
}

/// Drop one incoming edge from `index`'s target and queue it when it reaches 0.
fn release_target(
    callees: &[Option<usize>],
    indegree: &mut [usize],
    index: usize,
    ready: &mut Vec<usize>,
) {
    let Some(Some(target)) = callees.get(index).copied() else {
        return;
    };
    let Some(slot) = indegree.get_mut(target) else {
        return;
    };
    *slot = slot.saturating_sub(1);
    if *slot == 0 {
        ready.push(target);
    }
}

/// Return the sentinel a direct call should render and the macro it observes.
fn expected_sentinel(
    names: &[&'static str],
    callees: &[Option<usize>],
    selected: &[bool],
    index: usize,
) -> (String, Option<&'static str>) {
    let name = names.get(index).copied().unwrap_or_default();
    if selected.get(index).copied().unwrap_or(false) {
        return (format!("S{name}"), names.get(index).copied());
    }
    if let Some(target) = callee_of(callees, index, names.len()) {
        return expected_sentinel(names, callees, selected, target);
    }
    (format!("O{name}"), None)
}

proptest! {
    /// The bridge to MJ-2 and MJ-8: in a real environment every selected name
    /// renders its stand-in, and a caller observes whichever state its callee
    /// chain is in, regardless of registration order.
    #[test]
    fn real_environment_sentinels_follow_the_model(
        names in prop::sample::subsequence(ALPHABET.to_vec(), 0..=3),
        selected in prop::collection::vec(any::<bool>(), 0..=3),
        callees in prop::collection::vec(prop::option::of(0..3_usize), 0..=3),
    ) {
        prop_assume!(!introduces_cycle(&callees));
        let definitions: Vec<MacroDefinition> = names
            .iter()
            .enumerate()
            .map(|(index, name)| {
                let body = callee_of(&callees, index, names.len()).map_or_else(
                    || format!("{{% do probe('original_{name}') %}}O{name}"),
                    |target| {
                        let callee = names.get(target).copied().unwrap_or_default();
                        format!("{{% do probe('original_{name}') %}}{{{{ {callee}() }}}}")
                    },
                );
                definition(&format!("{name}()"), &body)
            })
            .collect();
        let doubles: Vec<_> = names
            .iter()
            .enumerate()
            .filter(|(index, _name)| selected.get(*index).copied().unwrap_or(false))
            .map(|(_index, name)| {
                substitute(
                    name,
                    &format!("stub_{name}()"),
                    &format!("{{% do probe('stand_{name}') %}}S{name}"),
                )
            })
            .collect();
        let probe = Probe::default();
        let observer = RecordingObserver::new();
        let installed = install_ok(&definitions, &doubles, &observer, &probe)
            .map_err(|error| TestCaseError::fail(format!("installation: {error}")))?;

        for (index, name) in names.iter().enumerate() {
            observer.reset();
            let rendered = super::render(
                &installed.installed,
                &format!("{{{{ {name}() }}}}"),
            )
            .map_err(|error| TestCaseError::fail(format!("render {name}: {error}")))?;
            let (expected, observed) = expected_sentinel(&names, &callees, &selected, index);
            prop_assert_eq!(
                rendered,
                expected,
                "name {:?} rendered the wrong sentinel",
                name
            );
            let forwarded = observed.map_or_else(Vec::new, |target| vec![target.to_owned()]);
            prop_assert_eq!(
                observer.names(),
                forwarded,
                "name {:?} observed the wrong calls",
                name
            );
        }
    }
}
