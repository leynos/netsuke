//! Shared construction of the manifest macro-import prelude.
//!
//! Production registration and the test-only substitution installer must
//! produce the same template names and import statements. If they disagreed,
//! a rewritten prelude would silently describe records that no longer exist.
//! These helpers are therefore the only producers of that text; callers are
//! limited to `jinja_macros` and its descendants.
//!
//! The prelude stays a plain `String` in the [`MACRO_IMPORTS_GLOBAL`] global.
//! That keeps ordinary builds byte-identical and lets templates read the text,
//! whose length is charged to the source budget on every render.

use anyhow::Result;
use minijinja::Environment;

use super::MACRO_IMPORTS_GLOBAL;
use crate::localization::{self, keys};

/// Return the template name production registers for macro `index`.
///
/// The index keeps duplicate macro names distinct, and the public name is
/// retained so a diagnostic or a reader can identify the template without a
/// side table.
///
/// # Examples
///
/// ```rust,ignore
/// assert_eq!(
///     macro_template_name(2, "greet"),
///     "__manifest_macro_2_greet"
/// );
/// ```
pub(super) fn macro_template_name(index: usize, name: &str) -> String {
    format!("__manifest_macro_{index}_{name}")
}

/// Return one prelude import statement for `name` exported by `template`.
///
/// # Examples
///
/// ```rust,ignore
/// assert_eq!(
///     import_statement("__manifest_macro_0_greet", "greet"),
///     "{% from '__manifest_macro_0_greet' import greet %}"
/// );
/// ```
pub(super) fn import_statement(template: &str, name: &str) -> String {
    format!("{{% from '{template}' import {name} %}}")
}

/// Extract the macro identifier from a signature string.
///
/// The signature must follow the form `name(params)` where `name` is a valid
/// Jinja identifier and `params` is a parameter list (possibly empty).
///
/// # Errors
///
/// Returns an error if the signature is empty, lacks a parameter list, or the
/// identifier before `(` is empty.
///
/// # Examples
///
/// ```rust,ignore
/// let name = parse_macro_name("greet(name)").expect("valid signature");
/// assert_eq!(name, "greet");
/// ```
pub(crate) fn parse_macro_name(signature: &str) -> Result<String> {
    let trimmed = signature.trim();
    if trimmed.is_empty() {
        return Err(anyhow::anyhow!(
            "{}",
            localization::message(keys::MANIFEST_MACRO_SIGNATURE_MISSING_IDENTIFIER)
                .with_arg("signature", signature)
        ));
    }
    let Some((name_segment, _rest)) = trimmed.split_once('(') else {
        return Err(anyhow::anyhow!(
            "{}",
            localization::message(keys::MANIFEST_MACRO_SIGNATURE_MISSING_PARAMS)
                .with_arg("signature", signature)
        ));
    };
    let identifier = name_segment.trim();
    if identifier.is_empty() {
        return Err(anyhow::anyhow!(
            "{}",
            localization::message(keys::MANIFEST_MACRO_SIGNATURE_MISSING_IDENTIFIER)
                .with_arg("signature", signature)
        ));
    }
    Ok(identifier.to_owned())
}

/// Append a `from ... import` statement for one macro to the import global.
pub(super) fn register_macro_import(
    env: &mut Environment<'static>,
    template_name: &str,
    macro_name: &str,
) {
    let existing = macro_imports(env).unwrap_or_default();
    let import = import_statement(template_name, macro_name);
    env.add_global(MACRO_IMPORTS_GLOBAL, [existing, import].concat());
}

/// Read the accumulated macro-import statements from the environment, if any.
pub(super) fn macro_imports(env: &Environment) -> Option<String> {
    env.globals().find_map(|(name, value)| {
        (name == MACRO_IMPORTS_GLOBAL)
            .then(|| value.as_str().map(str::to_owned))
            .flatten()
    })
}

#[cfg(test)]
mod tests {
    //! Pin the two format helpers production and the installer share.

    use super::{import_statement, macro_template_name};

    #[test]
    fn template_names_carry_the_index_and_public_name() {
        assert_eq!(
            macro_template_name(0, "greet"),
            "__manifest_macro_0_greet",
            "the first template name should carry its index and macro name"
        );
        assert_eq!(
            macro_template_name(11, "shout"),
            "__manifest_macro_11_shout",
            "a multi-digit index should not be truncated"
        );
    }

    #[test]
    fn import_statements_quote_the_template_and_name_the_macro() {
        assert_eq!(
            import_statement("__manifest_macro_0_greet", "greet"),
            "{% from '__manifest_macro_0_greet' import greet %}",
            "the statement should match the production prelude format"
        );
    }
}
