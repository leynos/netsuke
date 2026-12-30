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
/// enclosing macro. The signature's parameter list is compiled as the parameters
/// of a `call` block, which the engine reads with the grammar it uses for a
/// macro's own parameters. There an expression must follow the list, whereas in
/// the declaration, compiled later, the tag must end right after it. Text after
/// the list cannot satisfy both, so only the generated `%}` can end the tag. The engine's own parser decides, so delimiters inside strings,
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
    // Without a parenthesis there is no list to check, and the declaration
    // itself cannot compile.
    let parameters = definition
        .signature
        .find('(')
        .and_then(|start| definition.signature.get(start..))
        .unwrap_or_default();
    env.template_from_str(&["{% call", parameters, " _() %}{% endcall %}"].concat())?;
    env.template_from_str(&definition.body)?;
    Ok(())
}

#[cfg(test)]
mod tests;
