//! Export an executable `phony` edge's hidden output into its own recipe.
//!
//! An executable `phony` edge runs its recipe against a hidden output beneath
//! `.netsuke/phony`, and no recipe can spell that path: `{{ outs }}` is lowered
//! from the declared names, and a recipe dollar stays a literal shell dollar.
//! The generator therefore prefixes the recipe with a prelude that assigns the
//! path to the reserved [`HIDDEN_OUTPUT_VARIABLE`] and exports it, so the
//! recipe reads an ordinary shell variable.
//!
//! The prelude is shell text, never Ninja text. [`with_hidden_output_prelude`]
//! decorates the completed [`ShellText`] before the transport encodes it, so
//! the `printf %b` layers, the Windows Bash `-e -c` quoting, and PowerShell's
//! UTF-16LE/Base64 encoding all protect it exactly as they protect the recipe.

use super::super::HIDDEN_OUTPUT_VARIABLE;
use crate::recipe_shell::RecipeShell;
use crate::shell_word::{ShellDialect, quote_word};

use super::super::escape::ShellText;

/// Return `script` preceded by the prelude that exports `hidden_output`.
///
/// POSIX and Bash receive one single-quoted assignment and an `export`, joined
/// to the recipe by the `;` that already separates a command chain. PowerShell
/// receives one `$env:` assignment on its own line, which every child process
/// inherits. Both forms are fixed shapes, so the generated text depends only on
/// the shell selection and the path.
pub(in crate::ninja_gen) fn with_hidden_output_prelude(
    shell: RecipeShell,
    hidden_output: &str,
    script: &ShellText,
) -> ShellText {
    let (prelude, separator) = match shell {
        RecipeShell::Posix | RecipeShell::Bash => (
            format!(
                "{HIDDEN_OUTPUT_VARIABLE}={}; export {HIDDEN_OUTPUT_VARIABLE}",
                posix_single_quote(hidden_output)
            ),
            // A Ninja command binding must stay on one line, and a recipe
            // dollar is literal, so the prelude joins an existing chain.
            "; ",
        ),
        RecipeShell::PowerShell => (
            format!(
                "$env:{HIDDEN_OUTPUT_VARIABLE} = {}",
                quote_word(ShellDialect::PowerShell, hidden_output)
            ),
            // The whole script is encoded before Ninja sees it, so a leading
            // statement is safer than joining an arbitrary recipe expression.
            "\n",
        ),
    };
    ShellText::new(format!("{prelude}{separator}{}", script.as_str()))
}

/// Encode `value` as one POSIX single-quoted word.
///
/// Assignment positions need their own encoding rule. A bare word after `=` is
/// still subject to tilde expansion, and the shared [`quote_word`] encoder
/// deliberately leaves a safe word bare because it targets command positions.
/// Quoting unconditionally also keeps the emitted text a shape the users' guide
/// can state exactly.
fn posix_single_quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', r"'\''"))
}

#[cfg(test)]
mod tests {
    //! Pins the prelude shape for each transport.

    use super::{posix_single_quote, with_hidden_output_prelude};
    use crate::ninja_gen::escape::ShellText;
    use crate::recipe_shell::RecipeShell;

    /// POSIX and Bash export the path as a single-quoted literal.
    #[test]
    fn posix_prelude_exports_a_single_quoted_literal() {
        let decorated = with_hidden_output_prelude(
            RecipeShell::Posix,
            ".netsuke/phony/edge-abc",
            &ShellText::new("cc -c src.c".to_owned()),
        );
        assert_eq!(
            decorated.as_str(),
            "NETSUKE_PHONY_OUT='.netsuke/phony/edge-abc'; export NETSUKE_PHONY_OUT; cc -c src.c",
            "the POSIX prelude must assign, export, and continue the chain",
        );
    }

    /// Windows Bash uses the same POSIX assignment, because it runs `bash -c`.
    #[test]
    fn bash_prelude_matches_the_posix_form() {
        let decorated = with_hidden_output_prelude(
            RecipeShell::Bash,
            ".netsuke/phony/edge-abc",
            &ShellText::new("cc -c src.c".to_owned()),
        );
        assert!(
            decorated
                .as_str()
                .starts_with("NETSUKE_PHONY_OUT='.netsuke/phony/edge-abc'; export "),
            "Windows Bash must receive the POSIX assignment: {}",
            decorated.as_str(),
        );
    }

    /// PowerShell assigns the environment provider variable on its own line.
    #[test]
    fn power_shell_prelude_assigns_the_environment_variable() {
        let decorated = with_hidden_output_prelude(
            RecipeShell::PowerShell,
            ".netsuke/phony/edge-abc",
            &ShellText::new("Write-Output done".to_owned()),
        );
        assert_eq!(
            decorated.as_str(),
            "$env:NETSUKE_PHONY_OUT = '.netsuke/phony/edge-abc'\nWrite-Output done",
            "the PowerShell prelude must set the environment variable first",
        );
    }

    /// An apostrophe in the path survives both encoders.
    #[test]
    fn apostrophes_are_escaped_for_each_dialect() {
        assert_eq!(posix_single_quote("a'b"), r"'a'\''b'");
        let decorated = with_hidden_output_prelude(
            RecipeShell::PowerShell,
            "a'b",
            &ShellText::new("x".to_owned()),
        );
        assert!(
            decorated
                .as_str()
                .starts_with("$env:NETSUKE_PHONY_OUT = 'a''b'"),
            "a PowerShell literal doubles its delimiter: {}",
            decorated.as_str(),
        );
    }
}
