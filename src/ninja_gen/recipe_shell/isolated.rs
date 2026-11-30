//! Render an isolated PowerShell command list as one parent and one child each.
//!
//! An isolated list gives every entry a fresh process, so the parent cannot
//! share state between entries and must re-check each child's command line
//! against Windows' limit at run time: `$PSHOME` is unknown until PowerShell
//! evaluates it. The parent script, its length guards, and the child wrappers
//! live here so the renderer stays readable.

use super::MAX_POWER_SHELL_COMMAND_LINE;
use super::NinjaGenError;
use super::RecipeShell;
use super::transport::encode_power_shell_script;

/// Executable expression for one fresh PowerShell process used by an isolated entry.
pub(super) const ISOLATED_POWER_SHELL_CHILD_EXECUTABLE: &str = "\"$PSHOME\\powershell.exe\"";

/// Arguments shared by every encoded Windows PowerShell child entry.
pub(super) const ISOLATED_POWER_SHELL_CHILD_ARGUMENT_PREFIX: &str = concat!(
    "-NoLogo -NoProfile -NonInteractive ",
    "-ExecutionPolicy Bypass -EncodedCommand "
);

impl RecipeShell {
    /// Build a PowerShell parent script that gives each entry a fresh process.
    pub(crate) fn isolated_command_list_script(
        self,
        entries: &[String],
    ) -> Result<Option<String>, NinjaGenError> {
        if self != Self::PowerShell {
            return Ok(None);
        }
        let mut script = String::new();
        for (entry_index, entry) in entries.iter().enumerate() {
            let child_script = Self::power_shell_script_for_entry(entry);
            if child_script.contains('\0') {
                return Err(NinjaGenError::UnsafeNinjaValue);
            }
            let payload = encode_power_shell_script(&child_script);
            let argument_characters = Self::isolated_child_argument_characters(&payload);
            Self::validate_isolated_child_command_line(entry_index + 1, argument_characters)?;
            Self::push_isolated_child_runtime_length_guard(
                &mut script,
                entry_index + 1,
                argument_characters,
            );
            script.push_str("$LASTEXITCODE = 0\n& $netsukeChildExecutable ");
            script.push_str(ISOLATED_POWER_SHELL_CHILD_ARGUMENT_PREFIX);
            script.push_str(&payload);
            script.push_str("\nif ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }\n");
        }
        Ok(Some(script))
    }

    /// Measure the fixed arguments passed to one isolated PowerShell child.
    fn isolated_child_argument_characters(payload: &str) -> usize {
        ISOLATED_POWER_SHELL_CHILD_ARGUMENT_PREFIX
            .encode_utf16()
            .count()
            .saturating_add(payload.encode_utf16().count())
    }

    /// Reject an isolated child command that exceeds Windows' command-line limit.
    fn validate_isolated_child_command_line(
        entry_index: usize,
        argument_characters: usize,
    ) -> Result<(), NinjaGenError> {
        let actual_characters = ISOLATED_POWER_SHELL_CHILD_EXECUTABLE
            .encode_utf16()
            .count()
            .saturating_add(1)
            .saturating_add(argument_characters);
        if actual_characters > MAX_POWER_SHELL_COMMAND_LINE {
            return Err(NinjaGenError::PowerShellCommandLineTooLong {
                entry_index,
                actual_characters,
                maximum_characters: MAX_POWER_SHELL_COMMAND_LINE,
            });
        }
        Ok(())
    }

    /// Append a runtime guard for the expanded PowerShell executable path.
    ///
    /// The generated parent cannot know `$PSHOME` until PowerShell evaluates it.
    fn push_isolated_child_runtime_length_guard(
        script: &mut String,
        entry_index: usize,
        argument_characters: usize,
    ) {
        script.push_str("$netsukeChildExecutable = \"$PSHOME\\powershell.exe\"\n");
        script
            .push_str("$netsukeChildCommandLineLength = 2 + $netsukeChildExecutable.Length + 1 + ");
        script.push_str(&argument_characters.to_string());
        script.push('\n');
        script.push_str("if ($netsukeChildCommandLineLength -gt ");
        script.push_str(&MAX_POWER_SHELL_COMMAND_LINE.to_string());
        script.push_str(
            ") {\n    [Console]::Error.WriteLine('Netsuke: isolated PowerShell command-list entry ",
        );
        script.push_str(&entry_index.to_string());
        script.push_str(" exceeds the ");
        script.push_str(&MAX_POWER_SHELL_COMMAND_LINE.to_string());
        script.push_str(
            "-character child command-line limit (' + $netsukeChildCommandLineLength + ' characters).')\n    exit 1\n}\n",
        );
    }

    /// Keep native stderr informational and cmdlet errors fail-fast for one entry.
    pub(super) fn power_shell_script_for_entry(entry: &str) -> String {
        format!(
            "$ErrorActionPreference = 'Continue'\n$PSDefaultParameterValues['*:ErrorAction'] = 'Stop'\n$LASTEXITCODE = 0\n{entry}\nif ($LASTEXITCODE -ne 0) {{ exit $LASTEXITCODE }}"
        )
    }
}
