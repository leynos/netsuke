//! Property test for the POSIX comment boundary around a marker.
//!
//! `HashBoundary` labels each generated prefix with the rule the shell
//! applies, so this compares both POSIX traversals against POSIX token
//! recognition rather than against the scanner.

use proptest::prelude::*;

use super::super::{
    CommandBindings, INS_TOKEN, IrGenError, RecipeExpansionBudget,
    interpolate_command_with_bindings, interpolate_script_with_bindings,
};
use super::boundary::{HashBoundary, hash_boundary_strategy};
use super::fresh_budget;
use super::support::context_sentinel_bindings;

proptest! {
    /// Keep the shell's comment rule and the following marker context aligned.
    ///
    /// `HashBoundary` labels each generated prefix with the rule the shell
    /// applies, so this compares both POSIX traversals against POSIX token
    /// recognition rather than against the scanner. The template's `"` sits
    /// immediately after `#`: when `#` starts a comment the quote and the
    /// marker are inert, so they must survive byte-for-byte, and when `#` stays
    /// in the word the quote opens a region around the marker, so the marker
    /// must take the double-quoted encoding. A second marker follows `tail`, and
    /// it interpolates as soon as the comment no longer covers it. Every branch
    /// keeps the quote pairs balanced, so the command-syntax guard accepts any
    /// reading.
    #[test]
    fn hash_boundary_follows_the_posix_comment_rule(boundary in hash_boundary_strategy()) {
        let HashBoundary {
            prefix,
            tail,
            starts_comment,
            tail_marker_is_commented,
        } = boundary;
        let template = format!("{prefix}#\"{INS_TOKEN}\"{tail}\"{INS_TOKEN}\"");
        let leading = if starts_comment { INS_TOKEN } else { "DBL" };
        let trailing = if tail_marker_is_commented { INS_TOKEN } else { "DBL" };
        let expected = format!("{prefix}#\"{leading}\"{tail}\"{trailing}\"");
        let bindings = context_sentinel_bindings();

        for interpolate in [
            interpolate_command_with_bindings
                as fn(
                    &str,
                    &CommandBindings,
                    &mut RecipeExpansionBudget,
                ) -> Result<String, IrGenError>,
            interpolate_script_with_bindings,
        ] {
            match interpolate(
                &template,
                &bindings,
                &mut fresh_budget(),
            ) {
                Ok(output) => prop_assert_eq!(
                    output,
                    expected.as_str(),
                    "'#' after {:?} must follow the POSIX comment rule",
                    prefix
                ),
                Err(error) => prop_assert!(
                    false,
                    "'#' after {:?} was rejected: {error:?}",
                    prefix
                ),
            }
        }
    }
}
