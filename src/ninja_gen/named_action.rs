//! Rendering of one IR action as a Ninja rule.
//!
//! The emitted rule text depends on both the action and the shell selected for
//! its legacy recipe, so the two travel together in [`NamedAction`]. Keeping the
//! rendering out of the parent module leaves the graph-level emission order in
//! `mod.rs` and the per-action text here.
//!
//! The recipe-to-shell-text step and the transport dispatch are free functions
//! because the hidden-output override renders the same recipe a second time
//! with a generator-owned prelude. Sharing them keeps the two renderings in
//! step for every recipe shape, isolation mode, and error policy.

use super::RecipeShell;
use super::command_list::command_list_shell_text;
use super::error::NinjaGenError;
use super::escape::{ShellText, escape_metadata_value};
use super::recipe_shell::{RenderedRecipeCommand, escape_posix_script};
use super::{InterpreterBinding, RecipeInterpreter};
use crate::ast::{CommandIsolation, Recipe, StringOrList};
use std::fmt::Write;

/// Wrapper struct to display a rule with its identifier.
pub(crate) struct NamedAction<'a> {
    /// The rule identifier bound to the action.
    pub(crate) id: &'a str,
    /// The IR action whose recipe and metadata are rendered.
    pub(crate) action: &'a crate::ir::Action,
    /// The explicit interpreter receiving this action's legacy recipe text.
    pub(crate) shell: RecipeShell,
}

impl NamedAction<'_> {
    /// Write the action's optional metadata bindings followed by a blank line.
    ///
    /// # Errors
    ///
    /// Returns [`NinjaGenError`] when a metadata binding cannot be escaped or
    /// the output writer fails.
    fn write_metadata<W: Write>(&self, f: &mut W) -> Result<(), NinjaGenError> {
        let description = escape_metadata_value(self.action.description.as_deref())?;
        let depfile = escape_metadata_value(self.action.depfile.as_deref())?;
        let deps_format = escape_metadata_value(self.action.deps_format.as_deref())?;
        let pool = escape_metadata_value(self.action.pool.as_deref())?;
        write_kv!(f, "description", &description);
        write_kv!(f, "depfile", &depfile);
        write_kv!(f, "deps", &deps_format);
        write_kv!(f, "pool", &pool);
        write_flag!(f, "restat", self.action.restat);
        writeln!(f)?;
        Ok(())
    }

    /// Panic in debug builds when `command` is not POSIX-shell parseable.
    pub(crate) fn assert_shell_command(command: &str) {
        // `shlex::split` approximates POSIX shell parsing; keep this debug-only
        // sanity guard to catch obviously malformed commands during development.
        debug_assert!(
            shlex::split(command).is_some(),
            "invalid command: {command}"
        );
    }

    /// Reject a recipe that references another rule.
    #[cold]
    #[expect(
        clippy::panic_in_result_fn,
        reason = "debug builds intentionally panic to expose rule recursion"
    )]
    #[expect(
        clippy::manual_assert,
        reason = "debug-only guard escalates to panic for visibility"
    )]
    fn reject_rule_recipe() -> Result<ShellText, NinjaGenError> {
        if cfg!(debug_assertions) {
            panic!("rules do not reference other rules");
        }
        Err(NinjaGenError::UnsafeNinjaValue)
    }

    /// Reject a command recipe that carries no entries.
    ///
    /// Deserialization rejects empty command recipes, so reaching here means an
    /// earlier stage constructed one directly. `Display::to_string` turns the
    /// returned error into a panic, so the fault still surfaces loudly without
    /// a hand-rolled debug-only panic.
    #[cold]
    const fn reject_empty_command_recipe() -> Result<ShellText, NinjaGenError> {
        Err(NinjaGenError::UnsafeNinjaValue)
    }

    /// Converts the action recipe into shell text before Ninja escaping.
    fn shell_text(&self) -> Result<ShellText, NinjaGenError> {
        recipe_shell_text(self.id, self.action, self.shell)
    }

    /// Writes this action's Ninja rule with one interpreter binding.
    ///
    /// # Errors
    ///
    /// Returns [`NinjaGenError`] when the recipe, metadata, or output cannot be
    /// rendered safely, or when the interpreter has no execution binding.
    pub(crate) fn write_into_with_interpreter<W: Write>(
        &self,
        output: &mut W,
        binding: InterpreterBinding<'_>,
    ) -> Result<(), NinjaGenError> {
        let shell_text = self.shell_text()?;
        let command = rendered_recipe_command(
            &self.action.recipe,
            &shell_text,
            RecipeInterpreter::new(self.shell, binding),
            ResponseFileNaming::RuleVariable,
        )?;
        writeln!(output, "rule {}", self.id)?;
        writeln!(output, "  command = {}", command.command())?;
        if let Some(content) = command.response_file_content() {
            writeln!(output, "  rspfile = $out.netsuke-{}.ps1", self.id)?;
            writeln!(output, "  rspfile_content = {content}")?;
        }
        self.write_metadata(output)
    }
}

/// Convert one action's recipe into shell text before Ninja escaping.
///
/// The action identifier only reaches the failure attribution of a rendered
/// command list, so it travels with the recipe exactly as the rule writer
/// needs it. The hidden-output override renders the same text and then
/// decorates it, which is why the step is shared instead of duplicated.
///
/// # Errors
///
/// Returns [`NinjaGenError`] when a programmatic recipe is empty or refers to
/// another rule, or when a command-list entry cannot be represented safely.
pub(in crate::ninja_gen) fn recipe_shell_text(
    action_id: &str,
    action: &crate::ir::Action,
    shell: RecipeShell,
) -> Result<ShellText, NinjaGenError> {
    let command = match &action.recipe {
        Recipe::Command {
            command: StringOrList::String(scalar_command),
            ..
        } => {
            if shell != RecipeShell::PowerShell {
                NamedAction::assert_shell_command(scalar_command);
            }
            ShellText::new(scalar_command.clone())
        }
        Recipe::Command {
            command: StringOrList::List(items),
            isolation,
        } => command_list_shell_text(action_id, items, *isolation, shell)?,
        Recipe::Command {
            command: StringOrList::Empty,
            ..
        } => return NamedAction::reject_empty_command_recipe(),
        Recipe::Script { script } => script_shell_text(shell, script),
        Recipe::Rule { .. } => return NamedAction::reject_rule_recipe(),
    };
    Ok(command)
}

/// Wraps a multi-line script in a one-line shell command for Ninja.
fn script_shell_text(shell: RecipeShell, script: &str) -> ShellText {
    if shell == RecipeShell::PowerShell {
        return ShellText::new(script.to_owned());
    }
    // Ninja commands must be single-line. The wrapper reconstructs the
    // original script with `printf %b` piped into a fresh shell so expected
    // expansions still happen at execution time.
    //
    // Three parsers stand between the encoded text and the final interpreter:
    // the outer shell's double-quoted word, the inner shell's single-quoted
    // `%b` operand, and `printf %b` itself. `escape_posix_script` encodes one
    // layer per parser, composing from the innermost outwards. It relies on
    // this exact quoting structure; changing either the wrapper or the layer
    // order invalidates the contract.
    let escaped = escape_posix_script(script);
    let cmd = format!("/bin/sh -e -c \"printf %b '{escaped}' | /bin/sh -e\"");
    // Scripts are allowed to contain shell constructs such as heredocs and
    // comments that `shlex` cannot model, so only command recipes use the
    // debug parser guard.
    ShellText::new(cmd)
}

/// How a rendered recipe names the response file an oversized command needs.
#[derive(Clone, Copy)]
pub(in crate::ninja_gen) enum ResponseFileNaming<'a> {
    /// Reference Ninja's `$rspfile` variable, as a rule does.
    RuleVariable,
    /// Spell `path` literally, as an edge-level command override must.
    Literal(&'a str),
}

/// Render completed recipe text through the transport its recipe shape needs.
///
/// Rule rendering and the hidden-output override share this dispatch, so both
/// select the isolated PowerShell error policy for the same recipe. The
/// response-file naming differs between them because an edge-level binding
/// cannot expand `$rspfile`.
///
/// # Errors
///
/// Returns [`NinjaGenError`] when the selected renderer rejects the text or the
/// transport exceeds a supported limit.
pub(in crate::ninja_gen) fn rendered_recipe_command(
    recipe: &Recipe,
    script: &ShellText,
    interpreter: RecipeInterpreter<'_>,
    response_file: ResponseFileNaming<'_>,
) -> Result<RenderedRecipeCommand, NinjaGenError> {
    let shell = interpreter.shell;
    let binding = interpreter.binding;
    let is_isolated_power_shell_list = matches!(
        recipe,
        Recipe::Command {
            command: StringOrList::List(_),
            isolation: CommandIsolation::Isolated,
        }
    ) && shell == RecipeShell::PowerShell;
    match (is_isolated_power_shell_list, response_file) {
        (true, ResponseFileNaming::RuleVariable) => {
            shell.isolated_command_list_value(script, binding)
        }
        (true, ResponseFileNaming::Literal(path)) => {
            shell.isolated_command_list_value_with_literal_response_file(script, binding, path)
        }
        (false, ResponseFileNaming::RuleVariable) => {
            shell.command_value_with_interpreter(script, binding)
        }
        (false, ResponseFileNaming::Literal(path)) => {
            shell.command_value_with_literal_response_file(script, binding, path)
        }
    }
}
