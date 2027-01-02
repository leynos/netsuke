//! Generate Ninja text and check generated dyndep sidecars for contagion.
//!
//! A `dependency_order: serial` annotation generates dyndep sidecars beside
//! the main build file. They are a declared global effect, so a changed, added,
//! or removed sidecar is permitted only under the case's declared state paths.

use crate::annotate::OptIn;
use crate::comparator::{AppliedCase, ContagionError};
use netsuke::ir::BuildGraph;
use netsuke::ninja_gen;
use std::collections::{BTreeMap, BTreeSet};

/// Generated build text together with any dyndep sidecars.
pub(super) struct GeneratedText {
    /// The main Ninja build file text.
    pub(super) build_file: String,
    /// Sidecar paths and contents keyed by relative path.
    sidecars: BTreeMap<String, String>,
}

/// Generate the build text and sidecars, using the bundle generator when the
/// case needs it.
///
/// A `dependency_order: serial` assignment is compared through the bundle
/// generator for *both* the baseline and the annotated graph, even when the
/// baseline has no dyndep work: the comparison must be apples-to-apples, and
/// generating the pair through one path is what makes a genuine byte difference
/// show.
pub(super) fn generate_text(
    graph: &BuildGraph,
    assignment: &[AppliedCase<'_>],
    label: &str,
) -> Result<GeneratedText, ContagionError> {
    let fail = |message: String| ContagionError::Load {
        node: label.to_owned(),
        message,
    };
    let uses_serial = assignment
        .iter()
        .any(|applied| applied.case.opt_in == OptIn::DependencyOrderSerial);
    if uses_serial {
        ninja_gen::generate_bundle(graph)
            .map(|bundle| GeneratedText {
                sidecars: bundle
                    .dyndep_files()
                    .iter()
                    .map(|file| (file.relative_path().to_string(), file.content().to_owned()))
                    .collect(),
                build_file: bundle.build_file().to_owned(),
            })
            .map_err(|error| fail(format!("{error}")))
    } else {
        ninja_gen::generate(graph)
            .map(|build_file| GeneratedText {
                build_file,
                sidecars: BTreeMap::new(),
            })
            .map_err(|error| fail(format!("{error}")))
    }
}

/// Require every changed, added, or removed sidecar to lie under a declared
/// generated-runtime-state path.
pub(super) fn check_sidecars(
    label: &str,
    baseline: &GeneratedText,
    annotated: &GeneratedText,
    assignment: &[AppliedCase<'_>],
) -> Result<(), ContagionError> {
    let declared_state_paths: Vec<&str> = assignment
        .iter()
        .flat_map(|applied| applied.case.declared_state_paths.iter().copied())
        .collect();
    let paths: BTreeSet<String> = baseline
        .sidecars
        .keys()
        .chain(annotated.sidecars.keys())
        .cloned()
        .collect();
    for path in paths {
        if baseline.sidecars.get(&path) == annotated.sidecars.get(&path) {
            continue;
        }
        let is_declared = declared_state_paths
            .iter()
            .any(|declared| path == *declared || path.starts_with(&format!("{declared}/")));
        if !is_declared {
            return Err(ContagionError::SidecarChanged {
                annotated: label.to_owned(),
                path,
            });
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    //! Unit cases for sidecar contagion rejection and acceptance.

    use super::{GeneratedText, check_sidecars};
    use crate::comparator::ContagionError;

    /// Build generated text with the supplied sidecars.
    fn generated(sidecars: &[(&str, &str)]) -> GeneratedText {
        GeneratedText {
            build_file: "build out: phony\n".to_owned(),
            sidecars: sidecars
                .iter()
                .map(|(path, content)| ((*path).to_owned(), (*content).to_owned()))
                .collect(),
        }
    }

    #[test]
    fn an_undeclared_sidecar_change_is_rejected() {
        let baseline = generated(&[]);
        let annotated = generated(&[(".netsuke/serial.dd", "content")]);
        let error = check_sidecars("case", &baseline, &annotated, &[])
            .expect_err("an added sidecar without a declared state path should be rejected");
        assert_eq!(
            error,
            ContagionError::SidecarChanged {
                annotated: "case".to_owned(),
                path: ".netsuke/serial.dd".to_owned(),
            },
            "the rejection should name the undeclared sidecar"
        );
    }

    #[test]
    fn identical_sidecars_are_accepted() {
        let baseline = generated(&[(".netsuke/serial.dd", "content")]);
        let annotated = generated(&[(".netsuke/serial.dd", "content")]);
        check_sidecars("case", &baseline, &annotated, &[])
            .expect("identical sidecars should be accepted");
    }
}
