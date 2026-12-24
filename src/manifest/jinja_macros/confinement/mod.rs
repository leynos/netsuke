//! Keeps a macro's supplied fields inside the declaration generated for them.
//!
//! Registration joins `signature` and `body` into `{% macro %}` source text, so
//! either field could otherwise close the declaration and add statements that
//! run while the manifest loads.

use crate::ast::MacroDefinition;
use minijinja::{Environment, Error};

/// Require each field to be unable to end the generated declaration early.
///
/// A body whose blocks, comments and raw sections are balanced cannot close the
/// enclosing macro. The signature is compiled inside a list in a `set` tag:
/// there a `%}` cannot end the tag, so it is a syntax error. Together with the
/// later compile of the whole declaration, which requires the opening tag to end
/// right after the parameter list, this leaves only the generated `%}` able to
/// end it. The engine's own parser decides, so delimiters inside strings,
/// comments and raw sections stay legal. Nothing is executed.
///
/// The signature must not go through `compile_expression`: `MiniJinja` panics
/// there on a `}}` outside brackets.
///
/// # Errors
///
/// Returns the engine's syntax error for the first field that fails.
pub(super) fn check_confinement(
    env: &Environment,
    definition: &MacroDefinition,
) -> Result<(), Error> {
    env.template_from_str(&["{% set _ = [", &definition.signature, "] %}"].concat())?;
    env.template_from_str(&definition.body)?;
    Ok(())
}

#[cfg(test)]
mod tests;
