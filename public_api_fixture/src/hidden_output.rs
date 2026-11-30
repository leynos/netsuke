//! Type-check the public hidden-output reference an embedder constructs.
//!
//! An external crate builds `Action` values directly, so the opt-in field and
//! the reserved variable it names are part of the public surface this fixture
//! pins. Nothing here runs; the module exists to be compiled.

use netsuke::ast::{CommandIsolation, Recipe, StringOrList};
use netsuke::ir::{Action, HIDDEN_OUTPUT_VARIABLE};

/// Build an action whose recipe names its edge's hidden executable output.
///
/// The recipe spells the reserved variable through the exported constant, so a
/// rename that missed either the constant or the field fails to compile here
/// rather than at a caller.
#[must_use]
pub fn action_naming_hidden_output() -> Action {
    Action {
        recipe: Recipe::Command {
            command: StringOrList::String(format!(
                "printf '%s\\n' \"${HIDDEN_OUTPUT_VARIABLE}\" > deps.d"
            )),
            isolation: CommandIsolation::Shared,
        },
        description: None,
        depfile: Some("deps.d".into()),
        deps_format: None,
        pool: None,
        restat: false,
        names_hidden_output: true,
    }
}
