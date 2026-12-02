//! Command interpolation utilities for IR actions.
//!
//! Substitute the internal tokens emitted for `{{ ins }}` and `{{ outs }}`
//! markers in recipe commands and scripts. Shell variables such as `$in` and
//! `$out` remain unchanged. POSIX-compatible routes track quoting so paths are
//! encoded for their insertion context; PowerShell accepts markers only at
//! unquoted sites. Called by [`super::from_manifest`] during IR lowering.

#[cfg(test)]
use camino::Utf8PathBuf;

use super::IrGenError;
use crate::recipe_shell::RecipeShell;

mod bindings;
mod budget;

pub(crate) use bindings::{BindingCharge, CommandBindings};
#[cfg(test)]
pub(crate) use bindings::{PathSubstitutions, binding_preparations, reset_binding_preparations};
pub(crate) use budget::RecipeExpansionBudget;

mod case_nesting;

mod command_substitution;

mod posix_lexical;

mod rejection;

mod script_substitution;

mod substitution;

use rejection::{
    RejectionReason, invalid_command_error, invalid_heredoc_boundary_error,
    invalid_heredoc_delimiter_error,
};
use script_substitution::ScriptSubstitutionTraversal;
use substitution::SubstitutionTraversal;
pub(crate) use substitution::{PowerShellListCarry, interpolate_shared_power_shell_entry};

#[cfg(test)]
pub(crate) use substitution::shared_power_shell_entry_is_neutral;

/// Returns `true` when the command contains an odd number of backticks.
///
/// # Examples
/// ```rust,ignore
/// assert!(has_unmatched_backticks("echo`"));
/// assert!(!has_unmatched_backticks("`echo`"));
/// ```
fn has_unmatched_backticks(s: &str) -> bool {
    s.chars().filter(|&c| c == '`').count().rem_euclid(2) != 0
}

/// Interpolate `template` with an explicit legacy recipe shell for structural tests.
#[cfg(test)]
pub(crate) fn interpolate_command_with_shell(
    template: &str,
    inputs: &[Utf8PathBuf],
    outputs: &[Utf8PathBuf],
    shell: RecipeShell,
) -> Result<String, IrGenError> {
    let bindings = CommandBindings::new(inputs, outputs, shell);
    let mut budget = RecipeExpansionBudget::default();
    interpolate_command_with_bindings(template, &bindings, &mut budget)
}

/// Interpolate `template` with bindings prepared for its enclosing recipe.
pub(crate) fn interpolate_command_with_bindings(
    template: &str,
    bindings: &CommandBindings,
    budget: &mut RecipeExpansionBudget,
) -> Result<String, IrGenError> {
    let interpolated = substitute(template, BindingCharge { bindings, budget })?;
    if let Some(reason) = command_rejection(&interpolated, bindings.shell) {
        return Err(invalid_command_error(interpolated, reason));
    }
    Ok(interpolated)
}

/// Interpolate a script without requiring command-shaped shell syntax.
///
/// POSIX and Bash scripts may contain heredocs, comments, and other valid
/// shell text that `shlex` cannot parse as a command; their traversal preserves
/// the script-specific lexical rules. PowerShell scripts use the same
/// insertion-site rules as PowerShell commands: markers are valid only when
/// unquoted, and are rejected in quoted, escaped, or command-substitution
/// contexts or here-strings. PowerShell comment text isn't treated as an inert
/// region, so quote characters in a comment can make later markers fail closed.
/// This function does not apply the command-shaped `shlex` guard.
pub(crate) fn interpolate_script_with_bindings(
    template: &str,
    bindings: &CommandBindings,
    budget: &mut RecipeExpansionBudget,
) -> Result<String, IrGenError> {
    substitute_script(template, BindingCharge { bindings, budget })
}

/// Name the boundary `command` failed for the selected shell, if any.
///
/// Returns the reason rather than a Boolean so the diagnostic can say which
/// rule rejected the command without repeating it.
fn command_rejection(command: &str, shell: RecipeShell) -> Option<RejectionReason> {
    if shell == RecipeShell::PowerShell {
        return None;
    }
    if has_unmatched_backticks(command) {
        return Some(RejectionReason::UnmatchedBacktick);
    }
    shlex::split(command)
        .is_none()
        .then_some(RejectionReason::UnparseableCommand)
}

/// Name one marker's binding and the shell quote context it occupies.
#[derive(Debug, Clone, Copy)]
pub(super) struct BindingSite {
    /// Select the input or output binding.
    pub(super) placeholder: Placeholder,
    /// Select the encoding for the surrounding quote context.
    pub(super) context: QuoteContext,
}

/// Identifies the private token emitted for a Netsuke recipe marker.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Placeholder {
    /// Select the input-path binding.
    Inputs,
    /// Select the output-path binding.
    Outputs,
}

/// Records the active shell quote context surrounding a recipe marker.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum QuoteContext {
    /// The marker is outside shell quotes.
    Unquoted,
    /// The marker is inside single quotes.
    Single(char),
    /// The marker is inside double quotes.
    Double(char),
    /// The marker is inside a Bash ANSI-C string, where backslashes escape.
    ///
    /// The region is tracked only so markers there can be rejected: the
    /// ordinary encodings assume quote rules the string does not follow.
    AnsiC,
}

/// Find an internal recipe token at `pos`.
///
/// # Examples
/// ```rust,ignore
/// let chars: Vec<char> = INS_TOKEN.chars().collect();
/// let res = find_substitution(&chars, 0);
/// assert!(matches!(res, Some((Placeholder::Inputs, _))));
/// ```
pub(super) fn find_substitution(chars: &[char], pos: usize) -> Option<(Placeholder, usize)> {
    (chars.get(pos) == Some(&'_')).then_some(()).and_then(|()| {
        try_match_token(chars, pos, INS_TOKEN, Placeholder::Inputs)
            .or_else(|| try_match_token(chars, pos, OUTS_TOKEN, Placeholder::Outputs))
    })
}

/// Find an internal token at `pos` while traversing a script.
pub(super) fn find_script_substitution(chars: &[char], pos: usize) -> Option<(Placeholder, usize)> {
    find_substitution(chars, pos)
}

/// Return the replacement and matched length when `token` starts at `pos`.
fn try_match_token(
    chars: &[char],
    pos: usize,
    token: &str,
    placeholder: Placeholder,
) -> Option<(Placeholder, usize)> {
    let token_len = token.chars().count();
    if pos + token_len > chars.len() {
        return None;
    }

    let mut matched_len = 0;
    for (i, token_ch) in token.chars().enumerate() {
        if chars.get(pos + i) != Some(&token_ch) {
            return None;
        }
        matched_len += 1;
    }

    Some((placeholder, matched_len))
}

/// Replace input and output tokens using the selected shell's backtick semantics.
///
/// A placeholder inside backticks cannot be safely lowered because command
/// substitution shields it from the normal replacement path. Reject it during
/// the same traversal so malformed commands never reach the Ninja backend.
fn substitute(template: &str, charge: BindingCharge<'_, '_>) -> Result<String, IrGenError> {
    let chars: Vec<char> = template.chars().collect();
    let traversal = SubstitutionTraversal::new(template, &chars, charge);
    drive_traversal(traversal, chars.len())
}

/// Replace script placeholders using the traversal for their selected shell.
///
/// PowerShell reuses command traversal because its path bindings are safe only
/// at unquoted insertion sites. POSIX and Bash retain script-aware handling for
/// comments, heredocs, escapes, and quoted marker insertion.
fn substitute_script(template: &str, charge: BindingCharge<'_, '_>) -> Result<String, IrGenError> {
    match charge.bindings.shell {
        RecipeShell::PowerShell => substitute(template, charge),
        RecipeShell::Posix | RecipeShell::Bash => substitute_posix_script(template, charge),
    }
}

/// Substitute POSIX script markers while preserving comments and heredocs.
fn substitute_posix_script(
    template: &str,
    charge: BindingCharge<'_, '_>,
) -> Result<String, IrGenError> {
    let chars: Vec<char> = template.chars().collect();
    let traversal = ScriptSubstitutionTraversal::new(template, &chars, charge);
    drive_traversal(traversal, chars.len())
}

/// Drive one placeholder traversal over every source position.
fn drive_traversal(
    mut traversal: impl PlaceholderTraversal,
    source_len: usize,
) -> Result<String, IrGenError> {
    let mut pos = 0;
    while pos < source_len {
        pos = traversal.append_substitution_at_position(pos)?;
    }
    Ok(traversal.finish())
}

/// Name the operations both recipe traversals expose to their driver.
trait PlaceholderTraversal {
    /// Append the substitution or source character beginning at `pos`.
    fn append_substitution_at_position(&mut self, pos: usize) -> Result<usize, IrGenError>;

    /// Finish the traversal and return the generated shell text.
    fn finish(self) -> String;
}

/// Internal token emitted for the `{{ ins }}` marker during manifest rendering and
/// consumed during command interpolation; it is not general template syntax.
pub const INS_TOKEN: &str = "__NETSUKE_INS_PLACEHOLDER__";

/// Internal token emitted for the `{{ outs }}` marker during manifest rendering and
/// consumed during command interpolation; it is not general template syntax.
pub const OUTS_TOKEN: &str = "__NETSUKE_OUTS_PLACEHOLDER__";

const _: () = assert!(
    matches!(INS_TOKEN.as_bytes().first(), Some(b'_'))
        && matches!(OUTS_TOKEN.as_bytes().first(), Some(b'_')),
    "the token matcher in find_substitution only runs at underscore positions",
);

#[cfg(test)]
mod property_tests;

#[cfg(kani)]
mod verification;

#[cfg(test)]
mod tests;

#[cfg(test)]
mod power_shell_tests;

#[cfg(test)]
mod powershell_script_tests;

#[cfg(test)]
mod lexical_boundary_tests;

#[cfg(test)]
mod backslash_marker_tests;

#[cfg(test)]
mod ansi_c_marker_tests;

#[cfg(test)]
mod call_sites;
