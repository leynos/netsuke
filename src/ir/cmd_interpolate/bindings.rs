//! Prepare the path bindings one recipe shares across every command.
//!
//! A rule command list reuses the same input and output paths, so quoting is
//! performed once per recipe rather than once per entry. Each binding retains
//! an encoding for every shell quote context a marker can occupy, letting the
//! traversal select one without re-quoting.

#[cfg(test)]
use std::cell::Cell;

use camino::Utf8PathBuf;

use super::{BindingSite, IrGenError, Placeholder, QuoteContext, RecipeExpansionBudget};
use crate::recipe_shell::RecipeShell;
use crate::shell_word;

/// Contextual path substitutions prepared for one recipe.
///
/// A rule command list shares its input/output bindings, so lowering creates
/// this once and reuses it for every entry rather than re-quoting paths for
/// each command.
#[derive(Debug, Clone)]
pub(crate) struct CommandBindings {
    /// Selects the interpreter whose command syntax is valid after lowering.
    pub(super) shell: RecipeShell,
    /// Input paths encoded for unquoted, single-quoted, and double-quoted sites.
    pub(super) ins: PathSubstitutions,
    /// Output paths encoded for unquoted, single-quoted, and double-quoted sites.
    pub(super) outs: PathSubstitutions,
}

/// Retain path text for each shell quote context used during marker lowering.
///
/// POSIX and Bash traversals use their contextual encodings. PowerShell's
/// quoted-context fields reuse its standalone single-quoted path literal. That
/// representation is not safe inside an existing PowerShell string, so the
/// PowerShell traversal must reject markers at those sites.
#[derive(Debug, Clone)]
pub(crate) struct PathSubstitutions {
    /// Use when the marker is outside shell quotes.
    pub(super) unquoted: String,
    /// Use between existing POSIX single quotes; unsafe for PowerShell strings.
    pub(super) single_quoted: String,
    /// Use between existing POSIX double quotes; unsafe for PowerShell strings.
    pub(super) double_quoted: String,
}

impl CommandBindings {
    /// Quote the paths once for every command in one recipe.
    #[must_use]
    pub(crate) fn new(inputs: &[Utf8PathBuf], outputs: &[Utf8PathBuf], shell: RecipeShell) -> Self {
        record_binding_preparation();
        Self {
            shell,
            ins: PathSubstitutions::new(inputs, shell),
            outs: PathSubstitutions::new(outputs, shell),
        }
    }

    /// Select a binding encoded for the Netsuke marker's shell quote context.
    pub(super) fn substitution(&self, placeholder: Placeholder, context: QuoteContext) -> &str {
        let paths = match placeholder {
            Placeholder::Inputs => &self.ins,
            Placeholder::Outputs => &self.outs,
        };
        match context {
            QuoteContext::Unquoted => &paths.unquoted,
            // Every caller rejects an ANSI-C site before asking for a binding,
            // because no existing encoding is safe there. Sharing the ordinary
            // single-quoted value keeps the match total without claiming it is
            // safe.
            QuoteContext::Single(_) | QuoteContext::AnsiC => &paths.single_quoted,
            QuoteContext::Double(_) => &paths.double_quoted,
        }
    }
}

/// Pair one recipe's prepared bindings with the budget that charges appends.
pub(crate) struct BindingCharge<'bindings, 'budget> {
    /// Reuse the recipe's prepared path encodings.
    pub(crate) bindings: &'bindings CommandBindings,
    /// Charge every appended binding against the lowering pass's ceiling.
    pub(crate) budget: &'budget mut RecipeExpansionBudget,
}

impl BindingCharge<'_, '_> {
    /// Charge one binding and append it only when the charge succeeds.
    ///
    /// Binding append is the amplification point: the template carries a short
    /// marker, while the binding may repeat every input or output path.
    /// Charging before `push_str` keeps a rejected expansion from allocating
    /// at all.
    ///
    /// # Errors
    ///
    /// Returns [`IrGenError::RecipeExpansionBudgetExceeded`] when the binding
    /// would take the lowering pass past its shared byte ceiling.
    pub(super) fn append(
        &mut self,
        output: &mut String,
        site: BindingSite,
    ) -> Result<(), IrGenError> {
        let substitution = self.bindings.substitution(site.placeholder, site.context);
        self.budget.charge(substitution.len())?;
        output.push_str(substitution);
        Ok(())
    }
}

impl PathSubstitutions {
    /// Prepare path encodings used during Netsuke marker lowering.
    fn new(paths: &[Utf8PathBuf], shell: RecipeShell) -> Self {
        let unquoted = quote_paths(paths, shell).join(" ");
        if shell == RecipeShell::PowerShell {
            return Self {
                single_quoted: unquoted.clone(),
                double_quoted: unquoted.clone(),
                unquoted,
            };
        }
        Self {
            unquoted,
            single_quoted: paths
                .iter()
                .map(|path| path.as_str().replace('\'', "'\"'\"'"))
                .collect::<Vec<_>>()
                .join("' '"),
            double_quoted: paths
                .iter()
                .map(|path| quote_double_quoted_path(path.as_str()))
                .collect::<Vec<_>>()
                .join("\" \""),
        }
    }
}

#[cfg(test)]
thread_local! {
    static BINDING_PREPARATIONS: Cell<usize> = const { Cell::new(0) };
}

/// Count one binding preparation in test builds.
#[cfg(test)]
fn record_binding_preparation() {
    BINDING_PREPARATIONS.with(|count| count.set(count.get() + 1));
}

/// Skip binding-preparation counting outside test builds.
#[cfg(not(test))]
const fn record_binding_preparation() {}

/// Reset the test-only count of binding preparations on this thread.
#[cfg(test)]
pub(crate) fn reset_binding_preparations() {
    BINDING_PREPARATIONS.with(|count| count.set(0));
}

/// Report how many times this thread prepared command bindings.
#[cfg(test)]
pub(crate) fn binding_preparations() -> usize {
    BINDING_PREPARATIONS.with(Cell::get)
}

/// Quote each path for the selected legacy recipe interpreter.
fn quote_paths(paths: &[Utf8PathBuf], shell: RecipeShell) -> Vec<String> {
    paths.iter().map(|path| quote_path(path, shell)).collect()
}

/// Quote one path for the selected legacy recipe interpreter.
fn quote_path(path: &Utf8PathBuf, shell: RecipeShell) -> String {
    shell_word::quote_word(shell.dialect(), path.as_str())
}

/// Escape one path for insertion between existing POSIX double quotes.
fn quote_double_quoted_path(path: &str) -> String {
    path.chars()
        .flat_map(|ch| {
            matches!(ch, '\\' | '"' | '$' | '`')
                .then_some('\\')
                .into_iter()
                .chain([ch])
        })
        .collect()
}
