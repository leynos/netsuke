//! Classifying a lowering or load failure into the ledger's typed outcomes.
//!
//! Production reports errors through `anyhow` chains and localized messages, so
//! the classification here reads the error chain under the English localizer
//! and matches the schema rules and typed variants the corpus records. Keeping
//! it apart from observation keeps both files small, and it is the only place
//! that interprets an error's text.

use anyhow::{Context as _, Error, Result, bail};
use netsuke::ir::IrGenError;

use crate::ledger::{LoadRejection, LowerRejection};

/// Classify a load failure against the closed set of schema rules.
///
/// # Errors
///
/// Returns an error when the failure matches none of the corpus's expected
/// load rejections, which means a fixture is asserting a cause the ledger
/// cannot record.
pub(super) fn classify_load(path: &str, error: &Error) -> Result<LoadRejection> {
    let text = error_chain(error);
    let has = |needle: &str| text.contains(needle);
    if has("missing one of command, script, or rule") {
        Ok(LoadRejection::MissingRecipe)
    } else if has("are mutually exclusive") {
        Ok(LoadRejection::MutuallyExclusive)
    } else if has("requires a command-list recipe")
        || has("isolated commands require command lists")
    {
        Ok(LoadRejection::IsolationNeedsCommandList)
    } else {
        bail!("manifest {path}: unrecognised load failure: {text}")
    }
}

/// Classify a lowering failure against the closed set of typed errors.
///
/// # Errors
///
/// Returns an error for the variants no corpus manifest should produce, so a
/// fixture that drifts into an unrelated failure is reported rather than
/// recorded.
pub fn classify_lower(path: &str, error: &IrGenError) -> Result<LowerRejection> {
    match error {
        IrGenError::RuleNotFound {
            target_name,
            rule_name,
            ..
        } => Ok(LowerRejection::RuleNotFound {
            target: target_name.clone(),
            rule: rule_name.clone(),
        }),
        IrGenError::EmptyRule { target_name, .. } => Ok(LowerRejection::EmptyRule {
            target: target_name.clone(),
        }),
        IrGenError::MultipleRules {
            target_name, rules, ..
        } => Ok(LowerRejection::MultipleRules {
            target: target_name.clone(),
            rules: rules.clone(),
        }),
        IrGenError::DuplicateOutput { outputs, .. } => {
            Ok(LowerRejection::DuplicateOutput(outputs.clone()))
        }
        IrGenError::CircularDependency { cycle, .. } => Ok(LowerRejection::CircularDependency(
            cycle.iter().map(ToString::to_string).collect(),
        )),
        IrGenError::InvalidManifest { .. }
        | IrGenError::InvalidCommand { .. }
        | IrGenError::ActionSerialisation { .. }
        | IrGenError::AmbiguousSubstitutionBoundary { .. }
        // A resource ceiling, like the other out-of-corpus failures: no
        // corpus manifest approaches it, so reaching it is a fixture defect
        // rather than an observation the ledger can record.
        | IrGenError::RecipeExpansionBudgetExceeded { .. } => {
            bail!("manifest {path}: lowering failed for a reason outside the corpus: {error}")
        }
    }
}

/// Join an error and its sources into one searchable string.
///
/// Fluent wraps every placeable in direction-isolate marks, so a message that
/// quotes `command_isolation` does not contain that literal byte sequence.
/// Strip the Unicode formatting characters before matching, so classification
/// reads the prose rather than the renderer's bookkeeping.
fn error_chain(error: &Error) -> String {
    let mut text = error.to_string();
    for cause in error.chain().skip(1) {
        text.push_str(": ");
        text.push_str(&cause.to_string());
    }
    text.chars()
        .filter(|character| !is_isolate_or_format(*character))
        .collect()
}

/// Whether a character is a Fluent direction isolate or similar invisible
/// formatting mark.
///
/// The set is the Unicode bidi-control and format block plus the word joiner,
/// which together cover what a Fluent placeable introduces.
fn is_isolate_or_format(character: char) -> bool {
    matches!(
        character,
        '\u{2066}'..='\u{2069}' | '\u{200E}' | '\u{200F}' | '\u{200B}'..='\u{200D}' | '\u{FEFF}'
    )
}

/// Load one manifest with the corpus's empty environment.
///
/// # Errors
///
/// Returns an error when the manifest does not load.
pub fn load_manifest(yaml: &str) -> anyhow::Result<netsuke::ast::NetsukeManifest> {
    netsuke::manifest::from_str_with_env(yaml, &crate::observation::empty_env())
        .context("a generated manifest should load")
}
