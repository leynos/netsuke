//! A6: generated signatures and call shapes against the baseline.
//!
//! The baseline environment without substitution is the oracle: a spy must
//! return the same text or the same error kind on both dispatch paths, record
//! exactly the accepted calls, and record identical journals across paths.

use minijinja::{Environment, Error};
use proptest::prelude::*;

use super::super::support::{Outcome, RecordingObserver, install_ok, spy};
use super::super::{Probe, definition};
use crate::ast::MacroDefinition;

/// The values a generated call may pass: strings, integers, a list, and none.
const VALUES: [&str; 6] = ["'a'", "'b'", "1", "2", "[1, 2]", "none"];

/// Return whether two outcomes agree on text or on error kind.
fn same_outcome(baseline: &Result<String, Error>, spied: &Result<String, Error>) -> bool {
    match (baseline, spied) {
        (Ok(before), Ok(after)) => before == after,
        (Err(before), Err(after)) => before.kind() == after.kind(),
        _ => false,
    }
}

/// Build a macro signature and body for one generated style.
///
/// Style 0 has no caller, style 1 references an implicit caller, and style 2
/// declares `caller` as a parameter. `trailing_defaults` marks how many of the
/// final parameters carry a default, because Jinja syntax rejects a default
/// before a non-default parameter.
fn signature_and_body(parameters: usize, trailing_defaults: usize, style: u8) -> (String, String) {
    let first_default = parameters.saturating_sub(trailing_defaults);
    let mut names: Vec<String> = (0..parameters)
        .map(|index| {
            if index >= first_default {
                format!("p{index}='v'")
            } else {
                format!("p{index}")
            }
        })
        .collect();
    if style == 2 {
        names.push("caller".to_owned());
    }
    let signature = format!("m({})", names.join(", "));
    let mut body: Vec<String> = (0..parameters)
        .map(|index| format!("{{{{ p{index} }}}}"))
        .collect();
    if style != 0 {
        body.push("{{ caller() }}".to_owned());
    }
    (signature, body.join(":"))
}

/// Build a call's argument list from the generated positional prefix and
/// keyword subset.
fn call_arguments(positional: usize, keywords: &[(usize, &str)]) -> String {
    let mut arguments: Vec<String> = (0..positional)
        .map(|index| VALUES.get(index).copied().unwrap_or("'a'").to_owned())
        .collect();
    arguments.extend(
        keywords
            .iter()
            .map(|(index, value)| format!("p{index}={value}")),
    );
    arguments.join(", ")
}

/// Render `template` and collect the outcome and observation names.
fn run(
    env: &Environment<'static>,
    observer: &RecordingObserver,
    probe: &Probe,
    template: &str,
) -> Outcome {
    observer.reset();
    super::super::support::run(env, observer, probe, template)
}

proptest! {
    /// A spy preserves the baseline outcome on both paths and records exactly
    /// the accepted calls, with identical journals across the paths.
    #[test]
    fn spies_preserve_the_baseline_across_paths(
        parameters in 0..=3_usize,
        trailing_defaults in 0..=2_usize,
        style in 0..=2_u8,
        positional in 0..=4_usize,
        keywords in prop::collection::vec(
            (0..3_usize, prop::sample::select(VALUES.to_vec())),
            0..=3,
        ),
    ) {
        prop_assume!(
            keywords
                .iter()
                .map(|(index, _value)| *index)
                .collect::<std::collections::BTreeSet<_>>()
                .len()
                == keywords.len()
        );
        let trailing = if style == 2 { 0 } else { trailing_defaults };
        let (signature, body) = signature_and_body(parameters, trailing, style);
        let definitions: [MacroDefinition; 1] = [definition(&signature, &body)];
        let probe = Probe::default();
        let observer = RecordingObserver::new();
        let installed = install_ok(&definitions, &[spy("m")], &observer, &probe)
            .map_err(|error| TestCaseError::fail(format!("installation: {error}")))?;
        let arguments = call_arguments(positional, &keywords);
        let template = format!("{{{{ m({arguments}) }}}}");

        let arity = parameters + usize::from(style == 2);
        let duplicates = keywords
            .iter()
            .any(|(index, _value)| *index < positional);
        let unknown = keywords.iter().any(|(index, _value)| *index >= parameters);
        let accepted = positional <= arity && !duplicates && !unknown;

        let baseline = run(&installed.baseline, &observer, &probe, &template);
        let spied = run(&installed.installed, &observer, &probe, &template);
        prop_assert!(
            same_outcome(&baseline.rendered, &spied.rendered),
            "template path changed: baseline {:?}, spied {:?}",
            baseline.rendered,
            spied.rendered
        );
        prop_assert_eq!(
            spied.observations.len(),
            usize::from(accepted),
            "template path recorded the wrong number of calls"
        );

        prop_assert!(
            spied.observations.iter().all(|record| record.name == "m"),
            "every observation should name the public macro"
        );

        let baseline_expression = installed
            .baseline
            .compile_expression(&format!("m({arguments})"))
            .and_then(|expression| expression.eval(()))
            .map(|value| value.to_string());
        observer.reset();
        let spied_expression = installed
            .installed
            .compile_expression(&format!("m({arguments})"))
            .and_then(|expression| expression.eval(()))
            .map(|value| value.to_string());
        prop_assert!(
            same_outcome(&baseline_expression, &spied_expression),
            "expression path changed: baseline {:?}, spied {:?}",
            baseline_expression,
            spied_expression
        );
        prop_assert_eq!(
            observer.observations(),
            spied.observations,
            "the template and expression paths should record identical journals"
        );
    }

    /// A supplied call block preserves the baseline outcome, reports the block,
    /// and records exactly one accepted dispatch.
    #[test]
    fn call_blocks_preserve_the_baseline(
        parameters in 0..=2_usize,
        declared in any::<bool>(),
        positional in 0..=3_usize,
    ) {
        let style = if declared { 2 } else { 1 };
        let (signature, body) = signature_and_body(parameters, 0, style);
        let definitions: [MacroDefinition; 1] = [definition(&signature, &body)];
        let probe = Probe::default();
        let observer = RecordingObserver::new();
        let installed = install_ok(&definitions, &[spy("m")], &observer, &probe)
            .map_err(|error| TestCaseError::fail(format!("installation: {error}")))?;
        let arguments = call_arguments(positional, &[]);
        let template = format!("{{% call m({arguments}) %}}B{{% endcall %}}");
        let accepted = positional <= parameters;

        let baseline = run(&installed.baseline, &observer, &probe, &template);
        let spied = run(&installed.installed, &observer, &probe, &template);
        prop_assert!(
            same_outcome(&baseline.rendered, &spied.rendered),
            "the call block changed: baseline {:?}, spied {:?}",
            baseline.rendered,
            spied.rendered
        );
        prop_assert_eq!(
            spied.observations.len(),
            usize::from(accepted),
            "the call block recorded the wrong number of calls"
        );
        if let Some(record) = spied.observations.first() {
            prop_assert!(
                record.has_caller,
                "an accepted call block should be reported"
            );
            if declared {
                prop_assert!(
                    record.args.iter().any(|value| value.as_str() == Some("<caller>")),
                    "a declared caller should be replaced by the marker"
                );
            }
        }
    }
}
