//! Pure policy for rebuilding and rebinding the manifest macro prelude.
//!
//! The prelude is a finite sequence of `(template, name)` import records. This
//! module rebuilds that sequence from the manifest's macro definitions, rebinds
//! selected records in place, and renders the result through the same format
//! helpers production registration uses. Nothing here touches `MiniJinja`, so
//! the rebinding rules can be checked against an independent oracle.

use std::collections::BTreeMap;

use crate::ast::MacroDefinition;
use crate::manifest::jinja_macros::imports::{import_statement, macro_template_name};
use crate::manifest::jinja_macros::parse_macro_name;

use super::MacroDoubleError;

/// One import record in the manifest macro prelude.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct ImportRecord {
    /// Template the record imports the macro from.
    pub(crate) template: String,
    /// Public macro name the record binds.
    pub(crate) name: String,
}

/// Rebuild the records production registration emits for `definitions`.
///
/// Registration has already parsed each signature, so a failure here means the
/// manifest definition list and the live prelude disagree; it is reported as
/// prelude drift rather than silently skipping the record.
///
/// # Errors
///
/// Returns [`MacroDoubleError::PreludeDrift`] when a signature cannot be
/// parsed.
pub(crate) fn rebuild_records(
    definitions: &[MacroDefinition],
) -> Result<Vec<ImportRecord>, MacroDoubleError> {
    definitions
        .iter()
        .enumerate()
        .map(|(index, definition)| {
            let name = parse_macro_name(&definition.signature).map_err(|error| {
                MacroDoubleError::PreludeDrift {
                    detail: format!("cannot rebuild `{}`: {error:#}", definition.signature),
                }
            })?;
            Ok(ImportRecord {
                template: macro_template_name(index, &name),
                name,
            })
        })
        .collect()
}

/// Render the import statements for an ordered record list.
pub(crate) fn render_prelude(records: &[ImportRecord]) -> String {
    records
        .iter()
        .map(|record| import_statement(&record.template, &record.name))
        .collect()
}

/// Rebind selected records in place and append records for unbound names.
///
/// A record at position `i` whose name is selected carries the wrapper named in
/// `wrappers`; every other record keeps its template. Appended records come
/// after every original position, so they cannot change an existing binding.
pub(crate) fn rebind(
    records: &[ImportRecord],
    wrappers: &BTreeMap<usize, String>,
    appended: &[(String, String)],
) -> Vec<ImportRecord> {
    let mut rebound: Vec<ImportRecord> = records
        .iter()
        .enumerate()
        .map(|(index, record)| ImportRecord {
            template: wrappers
                .get(&index)
                .map_or_else(|| record.template.clone(), Clone::clone),
            name: record.name.clone(),
        })
        .collect();
    rebound.extend(appended.iter().map(|(template, name)| ImportRecord {
        template: template.clone(),
        name: name.clone(),
    }));
    rebound
}
