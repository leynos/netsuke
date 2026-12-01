//! Type-check the public hidden-output reference an embedder constructs.
//!
//! An external crate builds `Action` values directly, so the opt-in field and
//! the reserved variable it names are part of the public surface this fixture
//! pins. Nothing here runs; the module exists to be compiled.

use netsuke::ast::{CommandIsolation, Recipe, StringOrList};
use netsuke::ir::Action;

/// Build an action whose recipe asks to name its edge's phony output.
///
/// The fixture pins the IR surface only: the field is backend-neutral, so an
/// external crate can request it without importing anything Ninja-specific.
/// The recipe spells the variable a caller is documented to read.
#[must_use]
pub fn action_naming_hidden_output() -> Action {
    Action {
        recipe: Recipe::Command {
            command: StringOrList::String(
                "printf \"%s: input.h\\n\" \"$NETSUKE_PHONY_OUT\" > deps.d".to_owned(),
            ),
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
