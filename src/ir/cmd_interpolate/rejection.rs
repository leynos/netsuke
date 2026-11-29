//! Bounded rejection reasons for recipe-command interpolation.
//!
//! Interpolation validates text that may already contain values resolved from
//! the environment, because `env()` runs while the manifest is rendered. A
//! diagnostic therefore names the syntax that failed instead of quoting the
//! command: quoting it would copy a permitted secret into stderr in human and
//! JSON output alike. Static English descriptions remain programmatic
//! identifiers; variable-free Fluent messages provide the displayed reasons
//! using the outer diagnostic's localizer at render time.

use super::IrGenError;
use super::posix_lexical::{DelimiterRejection, HeredocActivationRejection};
use crate::localization::{self, keys};

/// Explain why a recipe command failed interpolation validation.
///
/// Variants are deliberately coarse: each names a class of rejection whose
/// remedy is to move or remove a marker, so the message stays useful without
/// echoing any part of the recipe.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum RejectionReason {
    /// A marker appeared where the shell context forbids substitution.
    MarkerInProtectedRegion,
    /// A marker appeared inside a PowerShell here-string body.
    MarkerInHereString,
    /// A marker appeared in raw native-command arguments.
    MarkerInRawArgument,
    /// An escape sequence would have altered the marker that follows it.
    EscapeBeforeMarker,
    /// The traversal lost the source position it was substituting at.
    UnsupportedMarkerPosition,
    /// The rendered command contains an odd number of backticks.
    UnmatchedBacktick,
    /// The rendered command is not parseable as a shell command.
    UnparseableCommand,
    /// An escape-bearing ANSI-C string the POSIX quote rules misread.
    AmbiguousAnsiCQuote,
}

impl RejectionReason {
    /// Select the variable-free Fluent message for this bounded reason.
    pub(in crate::ir::cmd_interpolate) const fn message_key(self) -> &'static str {
        match self {
            Self::MarkerInProtectedRegion => {
                keys::IR_INVALID_COMMAND_REASON_MARKER_IN_PROTECTED_REGION
            }
            Self::MarkerInHereString => keys::IR_INVALID_COMMAND_REASON_MARKER_IN_HERE_STRING,
            Self::MarkerInRawArgument => keys::IR_INVALID_COMMAND_REASON_MARKER_IN_RAW_ARGUMENT,
            Self::EscapeBeforeMarker => keys::IR_INVALID_COMMAND_REASON_ESCAPE_BEFORE_MARKER,
            Self::UnsupportedMarkerPosition => {
                keys::IR_INVALID_COMMAND_REASON_UNSUPPORTED_MARKER_POSITION
            }
            Self::UnmatchedBacktick => keys::IR_INVALID_COMMAND_REASON_UNMATCHED_BACKTICK,
            Self::UnparseableCommand => keys::IR_INVALID_COMMAND_REASON_UNPARSEABLE_COMMAND,
            Self::AmbiguousAnsiCQuote => keys::IR_INVALID_COMMAND_REASON_AMBIGUOUS_ANSI_C_QUOTE,
        }
    }

    /// Describe the rejection in bounded text that is safe to render.
    const fn description(self) -> &'static str {
        match self {
            Self::MarkerInProtectedRegion => "recipe marker inside a protected shell region",
            Self::MarkerInHereString => "recipe marker inside a PowerShell here-string",
            Self::MarkerInRawArgument => "recipe marker inside raw native command arguments",
            Self::EscapeBeforeMarker => "escape sequence before a recipe marker",
            Self::UnsupportedMarkerPosition => "recipe marker at an unsupported source position",
            Self::UnmatchedBacktick => "unmatched backtick",
            Self::UnparseableCommand => "unparseable shell syntax",
            Self::AmbiguousAnsiCQuote => "escape-bearing ANSI-C quote",
        }
    }
}

/// Build the diagnostic for a command rejected during placeholder expansion.
pub(super) fn invalid_command_error(command: String, reason: RejectionReason) -> IrGenError {
    invalid_command_message(command, reason.description(), reason.message_key())
}

/// Build the diagnostic for a heredoc delimiter the tracker cannot model.
///
/// The failure is discovered while copying a declaration, but the remedy is
/// the same as for any other interpolation rejection, so it travels on the
/// same localized message and names the delimiter syntax that failed.
pub(super) fn invalid_heredoc_delimiter_error(
    command: String,
    reason: DelimiterRejection,
) -> IrGenError {
    invalid_command_message(command, reason.description(), reason.message_key())
}

/// Build the diagnostic for a heredoc body the tracker cannot start safely.
///
/// The body boundary fails closed for the same reason the delimiter parser
/// does, so the rejection joins the same localized message and names the
/// boundary that could not be placed rather than quoting the recipe.
pub(super) fn invalid_heredoc_boundary_error(
    command: String,
    reason: HeredocActivationRejection,
) -> IrGenError {
    invalid_command_message(command, reason.description(), reason.message_key())
}

/// Assemble the shared rejection diagnostic from bounded text alone.
///
/// Keep the static reason as a programmatic identifier while the variable-free
/// nested message supplies its translated display. The command is retained for
/// callers, but never becomes an argument to either message.
fn invalid_command_message(
    command: String,
    reason: &'static str,
    reason_key: &'static str,
) -> IrGenError {
    IrGenError::InvalidCommand {
        command,
        reason,
        message: localization::message(keys::IR_INVALID_COMMAND)
            .with_message("reason", localization::message(reason_key)),
    }
}

#[cfg(test)]
#[path = "rejection_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "rejection_locale_tests.rs"]
mod locale_tests;
