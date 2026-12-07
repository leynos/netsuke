//! Bind an executable `phony` edge's hidden output into its own recipe.
//!
//! An executable `phony` edge runs its recipe against a hidden output beneath
//! `.netsuke/phony`, and Ninja compares every output fact about that edge —
//! including a Makefile-style depfile's primary target — against the hidden
//! path. No recipe can spell that path, so an action that opts in receives it
//! in the backend's reserved [`HIDDEN_OUTPUT_VARIABLE`] instead.
//!
//! This module owns the second rendering of such an action's recipe. It
//! decorates the recipe with a shell prelude and renders it through the same
//! transport the rule uses, then hands the result to [`DisplayEdge`] as an
//! edge-level `command` override. The override carries literal text only:
//! Ninja evaluates edge bindings in file scope, so `$out`, `$in`, `$rspfile`,
//! and any variable declared on the edge expand to nothing there. An oversized
//! PowerShell recipe therefore spells its response-file path literally, and the
//! matching `rspfile` binding names the same literal path.
//!
//! [`DisplayEdge`]: super::display_edge::DisplayEdge

use super::escape::{NinjaValue, ShellText, escape_ninja_value};
use super::named_action::{ResponseFileNaming, recipe_shell_text, rendered_recipe_command};
use super::recipe_shell::with_hidden_output_prelude;
use super::{NinjaGenError, RecipeInterpreter, RecipeShell};
use crate::ir::Action;
use camino::Utf8Path;

/// Reserved environment variable carrying an executable `phony` hidden output.
///
/// The generator assigns this variable in a prelude prepended to the recipe of
/// an edge whose action sets [`crate::ir::Action::names_hidden_output`], and
/// exports it before the recipe runs. POSIX and Bash recipes read
/// `"$NETSUKE_PHONY_OUT"`; PowerShell recipes read `$env:NETSUKE_PHONY_OUT`.
/// The variable is reserved for this purpose, so a recipe must not expect an
/// inherited value of its own to survive.
///
/// The name belongs to the backend, not to the IR: the domain records only that
/// a recipe asks to reach its phony output, and this is how Ninja satisfies it.
/// See [ADR-0088](https://github.com/leynos/netsuke/blob/main/docs/adrs/adr-0088-name-an-executable-phony-hidden-output-from-its-recipe.md).
///
/// # Examples
///
/// ```
/// use netsuke::ninja_gen::HIDDEN_OUTPUT_VARIABLE;
///
/// assert_eq!(HIDDEN_OUTPUT_VARIABLE, "NETSUKE_PHONY_OUT");
/// ```
pub const HIDDEN_OUTPUT_VARIABLE: &str = "NETSUKE_PHONY_OUT";

/// Suffix naming the response file an oversized override writes.
///
/// The action identifier keeps two opted-in edges of one action from sharing a
/// response file, and the hidden prefix keeps every such file inside the
/// reserved namespace Ninja prepares for the statement's output.
const RESPONSE_FILE_SUFFIX_SCHEMA: &str = "netsuke-";

/// The edge-level recipe override that names a hidden executable output.
pub(super) struct HiddenOutputCommand {
    /// Text for the hidden statement's `command` binding.
    command: NinjaValue,
    /// Response-file bindings the override must also write, when needed.
    response_file: Option<HiddenResponseFile>,
    /// Whether the statement must clear a rule-level response file.
    ///
    /// Ninja evaluates edge bindings in file scope, so an override that runs
    /// directly cannot inherit the rule's `rspfile` expansion. Only a
    /// PowerShell rule can declare one, so only that shell clears the pair.
    clears_response_file: bool,
}

/// The literal response-file bindings one override writes.
struct HiddenResponseFile {
    /// Path spelled in both the command and the `rspfile` binding.
    path: NinjaValue,
    /// Encoded bootstrap Ninja writes into that path before the command runs.
    content: NinjaValue,
}

impl HiddenOutputCommand {
    /// Borrow the override's command text.
    pub(super) const fn command(&self) -> &NinjaValue {
        &self.command
    }

    /// Borrow the response-file path and content, when the transport needs one.
    pub(super) const fn response_file(&self) -> Option<(&NinjaValue, &NinjaValue)> {
        match &self.response_file {
            Some(response_file) => Some((&response_file.path, &response_file.content)),
            None => None,
        }
    }

    /// Return whether the statement must clear inherited response-file bindings.
    pub(super) const fn clears_response_file(&self) -> bool {
        self.clears_response_file
    }
}

/// Render the override that names `hidden_output` from inside `action`.
///
/// # Errors
///
/// Returns [`NinjaGenError`] when the recipe cannot be rendered safely, the
/// selected interpreter has no execution binding, or the transport exceeds a
/// supported limit.
pub(super) fn override_command(
    action_id: &str,
    action: &Action,
    hidden_output: &Utf8Path,
    interpreter: RecipeInterpreter<'_>,
) -> Result<HiddenOutputCommand, NinjaGenError> {
    let script = recipe_shell_text(action_id, action, interpreter.shell)?;
    let decorated = with_hidden_output_prelude(interpreter.shell, hidden_output.as_str(), &script);
    let response_file_path = response_file_path(hidden_output, action_id);
    let rendered = rendered_recipe_command(
        &action.recipe,
        &decorated,
        interpreter,
        ResponseFileNaming::Literal(response_file_path.as_str()),
    )?;
    assemble(rendered, interpreter.shell, &response_file_path)
}

/// Assemble the override from one rendered command and its naming policy.
fn assemble(
    rendered: super::recipe_shell::RenderedRecipeCommand,
    shell: RecipeShell,
    response_file_path: &str,
) -> Result<HiddenOutputCommand, NinjaGenError> {
    match rendered {
        super::recipe_shell::RenderedRecipeCommand::Direct(command) => Ok(HiddenOutputCommand {
            command,
            response_file: None,
            clears_response_file: shell == RecipeShell::PowerShell,
        }),
        super::recipe_shell::RenderedRecipeCommand::ResponseFile { command, content } => {
            Ok(HiddenOutputCommand {
                command,
                response_file: Some(HiddenResponseFile {
                    path: escape_ninja_value(&ShellText::new(response_file_path.to_owned()))?,
                    content,
                }),
                clears_response_file: false,
            })
        }
    }
}

/// Derive the literal response-file path for one opted-in edge.
fn response_file_path(hidden_output: &Utf8Path, action_id: &str) -> String {
    format!("{hidden_output}.{RESPONSE_FILE_SUFFIX_SCHEMA}{action_id}.ps1")
}
