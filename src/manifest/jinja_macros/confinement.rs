//! Keeps a macro's supplied fields inside the declaration generated for them.
//!
//! Registration joins `signature` and `body` into `{% macro %}` source text, so
//! either field could otherwise close the declaration and add statements that
//! run while the manifest loads.

use crate::ast::MacroDefinition;
use minijinja::{Environment, Error};

/// Require each field to be complete `MiniJinja` syntax on its own.
///
/// A body whose blocks, comments and raw sections are balanced cannot close the
/// enclosing macro, and an expression cannot hold the `%}` that would end the
/// opening tag early. The engine's own parser decides, so delimiters inside
/// strings, comments and raw sections stay legal. Nothing is executed.
///
/// # Errors
///
/// Returns the engine's syntax error for the first incomplete field.
pub(super) fn check_confinement(
    env: &Environment,
    definition: &MacroDefinition,
) -> Result<(), Error> {
    env.compile_expression(&definition.signature)?;
    env.template_from_str(&definition.body)?;
    Ok(())
}
