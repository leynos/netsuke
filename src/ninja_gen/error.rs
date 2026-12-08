//! Errors produced while rendering Ninja manifests.

use crate::localization::{self, LocalizedMessage, keys};
use std::fmt;
use thiserror::Error;

/// Errors produced while rendering Ninja manifests.
#[derive(Debug, Error)]
pub enum NinjaGenError {
    /// The build graph referenced an action that was not defined.
    #[error("{message}")]
    MissingAction {
        /// Identifier of the missing action referenced by a build edge.
        id: String,
        /// Localized error message.
        message: LocalizedMessage,
    },
    /// A caller-supplied action identifier is not a usable Ninja rule name.
    #[error("{message}")]
    InvalidActionId {
        /// Identifier that violated Ninja's rule-name grammar or named a
        /// rule Ninja predeclares.
        id: String,
        /// Localized error message quoting the escaped identifier.
        message: LocalizedMessage,
    },
    /// An action names its hidden output on an edge that does not have one.
    #[error(
        "action {action_id} names its hidden phony output, but the edge producing {outputs:?} has no hidden executable output"
    )]
    HiddenOutputUnavailable {
        /// Action that requests the hidden-output reference.
        action_id: String,
        /// Explicit and implicit outputs identifying the ineligible edge.
        outputs: Vec<String>,
    },
    /// A dependency-only edge cannot request Ninja's console pool.
    #[error("{message}")]
    ConsoleDependencyOnly {
        /// First explicit output identifying the offending build edge.
        output: String,
        /// Localized error message.
        message: LocalizedMessage,
    },
    /// A console edge conflicts with the pool selected by its action.
    #[error("{message}")]
    ConsolePoolConflict {
        /// First explicit output identifying the offending build edge.
        output: String,
        /// Action pool that conflicts with console scheduling.
        pool: String,
        /// Localized error message.
        message: LocalizedMessage,
    },
    /// A translated depfile is also declared as an output of its edge.
    #[error("action {action_id} binds a depfile that is also one of its outputs: {depfile}")]
    DepfileDeclaredAsOutput {
        /// Identifier of the action whose depfile translation applies.
        action_id: String,
        /// Depfile path the action binds.
        depfile: String,
    },
    /// An action built outside manifest deserialization has no command entries.
    #[error("command-list action {action_index} has no command entries")]
    EmptyCommandRecipe {
        /// One-based stable position in generated action order.
        action_index: usize,
    },
    /// An isolated mode is attached to a scalar command or dependency marker.
    #[error("command-list action {action_index} uses isolation without a command list")]
    InvalidCommandIsolation {
        /// One-based stable position in generated action order.
        action_index: usize,
    },
    /// A list entry starts multiple background jobs, which cannot be
    /// attributed reliably by a shared POSIX shell.
    #[error(
        "command-list action {action_index}, entry {entry_index} has unsupported background jobs"
    )]
    MultipleBackgroundJobs {
        /// One-based stable position in generated action order.
        action_index: usize,
        /// One-based stable position in the command list.
        entry_index: usize,
    },
    /// A list entry uses `exec` in a shell structure the wrapper cannot
    /// supervise without changing its semantics.
    #[error(
        "command-list action {action_index}, entry {entry_index} has unsupported exec structure"
    )]
    UnsupportedCommandListExec {
        /// One-based stable position in generated action order.
        action_index: usize,
        /// One-based stable position in the command list.
        entry_index: usize,
    },
    /// A list entry contains a dynamic `eval` payload whose background jobs
    /// cannot be attributed reliably.
    #[error(
        "command-list action {action_index}, entry {entry_index} has an unanalyzable eval payload"
    )]
    UnanalyzableCommandListEval {
        /// One-based stable position in generated action order.
        action_index: usize,
        /// One-based stable position in the command list.
        entry_index: usize,
    },
    /// A list entry contains a control character that cannot be serialized in
    /// one Ninja command binding.
    #[error(
        "command-list action {action_index}, entry {entry_index} contains an unsafe Ninja control character"
    )]
    NinjaControlCharacter {
        /// One-based stable position in generated action order.
        action_index: usize,
        /// One-based stable position in the command list.
        entry_index: usize,
    },
    /// Completed recipe text cannot be represented safely in one Ninja binding.
    #[error("recipe text contains an unsafe Ninja control character")]
    UnsafeNinjaValue,
    /// A PowerShell recipe exceeds the bounded in-memory encoding limit.
    #[error(
        "PowerShell recipe is {actual_bytes} bytes, exceeding the {maximum_bytes}-byte encoding limit"
    )]
    PowerShellRecipeTooLarge {
        /// UTF-8 byte length of the complete wrapped parent script.
        actual_bytes: usize,
        /// Largest completed recipe Netsuke encodes in memory.
        maximum_bytes: usize,
    },
    /// A legacy recipe needs an interpreter execution binding that was not resolved.
    #[error(
        "the {shell:?} legacy recipe interpreter is not bound to an executable; supply a trusted absolute path through generate_with_interpreter or generate_bundle_with_interpreter"
    )]
    InterpreterBindingRequired {
        /// Interpreter whose command could not be rendered.
        shell: crate::recipe_shell::RecipeShell,
    },
    /// The trusted Windows PowerShell interpreter could not be resolved.
    #[error("cannot bind the Windows PowerShell interpreter: {source}")]
    InterpreterResolutionFailed {
        /// Locator failure explaining why no trusted executable was available.
        #[source]
        source: Box<dyn std::error::Error + Send + Sync>,
    },
    /// A PowerShell parent command exceeds Windows' command-line limit.
    #[error(
        "PowerShell parent command needs {actual_characters} command-line characters, exceeding the {maximum_characters}-character limit"
    )]
    PowerShellParentCommandLineTooLong {
        /// UTF-16 code-unit length of the parent command line.
        actual_characters: usize,
        /// Largest command line accepted before Windows' terminating NUL.
        maximum_characters: usize,
    },
    /// An isolated PowerShell entry exceeds Windows' child command-line limit.
    #[error(
        "PowerShell command-list entry {entry_index} needs {actual_characters} command-line characters, exceeding the {maximum_characters}-character limit"
    )]
    PowerShellCommandLineTooLong {
        /// One-based position in the command list.
        entry_index: usize,
        /// UTF-16 code-unit length of the generated child command line.
        actual_characters: usize,
        /// Largest command line accepted before Windows' terminating NUL.
        maximum_characters: usize,
    },
    /// A graph with serial dependencies cannot be represented by a single
    /// build-file string; callers must use [`crate::ninja_gen::generate_bundle`].
    #[error("{message}")]
    DyndepFilesRequired {
        /// Localized error message.
        message: LocalizedMessage,
    },
    /// A user graph path collides with Netsuke's reserved state namespace.
    #[error("{message}")]
    ReservedOutputPath {
        /// Colliding path.
        path: camino::Utf8PathBuf,
        /// Localized error message.
        message: LocalizedMessage,
    },
    /// A path contains a character unsupported by Ninja path syntax.
    #[error("{message}")]
    UnsupportedPathCharacter {
        /// Path containing the unsupported character.
        path: camino::Utf8PathBuf,
        /// Unsupported character.
        character: char,
        /// Localized error message.
        message: LocalizedMessage,
    },
    /// A path cannot be represented consistently in a Ninja build edge.
    #[error("Ninja path contains an unsafe character: {path}")]
    UnsafeNinjaPath {
        /// Path rejected before its build edge reaches the generated file.
        path: String,
    },
    /// Formatting the Ninja output failed.
    #[error("{message}")]
    Format {
        /// Underlying formatting error.
        #[source]
        source: fmt::Error,
        /// Localized error message.
        message: LocalizedMessage,
    },
}

impl From<fmt::Error> for NinjaGenError {
    fn from(source: fmt::Error) -> Self {
        Self::Format {
            message: localization::message(keys::NINJA_GEN_FORMAT),
            source,
        }
    }
}
