//! Prove the localized conversion for every failure class and catalogue.
//!
//! This module owns the case table: each diagnostic is built through its
//! production conversion and paired with the identifiers its rendered text
//! must retain. The sibling modules pin the English snapshot, sweep every
//! translated catalogue, and bound the rendered output so a hostile operator
//! value cannot flood the terminal.

mod bounds;
mod localized;
mod table;

use super::ShellDiagnostic;
use crate::cli_localization::build_localizer;
use crate::localization::{keys, set_localizer_for_tests};
use crate::shell_selection::{HostFamily, ShellName};
use crate::trusted_shell::error::{MisconfiguredShell, ShellResolutionError};
use crate::trusted_shell::registry::ShellFault;
use crate::trusted_shell::search_path::{EntryIndex, SkipReason};
use std::fmt::Write as _;
use std::sync::Arc;

/// One converted diagnostic and the identifiers its text must retain.
pub(super) struct Case {
    /// The converted diagnostic under test.
    diagnostic: ShellDiagnostic,
    /// Message key the conversion must resolve.
    key: &'static str,
    /// Help key the conversion must resolve.
    help_key: &'static str,
    /// Fragments the rendered message must keep as identifiers.
    fragments: Vec<String>,
    /// Whether the diagnostic must retain an inspection failure as its source.
    retains_source: bool,
}

impl Case {
    /// Render the localized help text of this case.
    fn help_text(&self) -> String {
        let help = match &self.diagnostic {
            ShellDiagnostic::Unknown { help, .. }
            | ShellDiagnostic::Unsupported { help, .. }
            | ShellDiagnostic::Unavailable { help, .. }
            | ShellDiagnostic::Misconfigured { help, .. }
            | ShellDiagnostic::EnvironmentEntry { help, .. }
            | ShellDiagnostic::EnvironmentValue { help, .. } => help,
        };
        help.to_string()
    }
}

/// Parse one fixture shell name.
pub(super) fn name(text: &str) -> ShellName {
    ShellName::parse(text).expect("the fixture shell name must be valid")
}

/// Number one fixture `PATH` component.
pub(super) fn index(position: usize) -> EntryIndex {
    EntryIndex::new(position)
}

/// Build the skipped-component pairs from their plain positions.
pub(super) fn skipped(entries: &[(usize, SkipReason)]) -> Vec<(EntryIndex, SkipReason)> {
    entries
        .iter()
        .map(|(position, reason)| (index(*position), *reason))
        .collect()
}

/// Convert one resolution failure with its retained identifiers.
pub(super) fn resolution_case(
    error: ShellResolutionError,
    key: &'static str,
    help_key: &'static str,
    fragments: &[&str],
) -> Case {
    Case {
        diagnostic: ShellDiagnostic::from_resolution(error, HostFamily::UnixLike),
        key,
        help_key,
        fragments: fragments
            .iter()
            .map(|fragment| (*fragment).to_owned())
            .collect(),
        retains_source: false,
    }
}

/// Convert one configuration failure with its retained identifiers.
fn misconfigured_case(position: usize, shell: &str, fault: ShellFault, fragments: &[&str]) -> Case {
    Case {
        diagnostic: ShellDiagnostic::from_configuration(
            &MisconfiguredShell {
                index: position,
                name: name(shell),
                fault,
            },
            HostFamily::UnixLike,
        ),
        key: keys::SHELL_SELECTION_MISCONFIGURED,
        help_key: keys::SHELL_SELECTION_HELP_REGISTRY,
        fragments: fragments
            .iter()
            .map(|fragment| (*fragment).to_owned())
            .collect(),
        retains_source: false,
    }
}

/// Assert the localized and retained contracts for one case.
fn assert_case(case: &Case, locale: &str) {
    let rendered = case.diagnostic.to_string();
    let help = case.help_text();
    assert!(
        !rendered.is_empty() && rendered != case.key,
        "{locale} must supply {} rather than fall back to the key: {rendered}",
        case.key
    );
    assert!(
        !help.is_empty() && help != case.help_key,
        "{locale} must supply {} rather than fall back to the key: {help}",
        case.help_key
    );
    for fragment in &case.fragments {
        assert!(
            rendered.contains(fragment.as_str()),
            "{locale} must retain {fragment:?} in {}: {rendered}",
            case.key
        );
    }
    let source = (&case.diagnostic as &dyn std::error::Error).source();
    assert_eq!(
        source.is_some(),
        case.retains_source,
        "{locale} must retain the expected inspection source for {}",
        case.key
    );
    if let Some(retained) = source {
        let text = retained.to_string();
        assert!(
            !rendered.contains(&text),
            "{locale} must keep the source out of the message text: {rendered}"
        );
    }
}

/// Pin the English rendering of every case as one reviewable table.
#[test]
fn the_english_diagnostics_render_as_one_table() {
    let _lock =
        test_support::localizer_test_lock().expect("the localizer test lock must be available");
    let _guard = set_localizer_for_tests(Arc::from(build_localizer(Some("en-US"))));
    let mut rendered = String::new();
    for case in table::cases() {
        assert_case(&case, "en-US");
        writeln!(rendered, "{}", case.diagnostic).expect("writing to a String cannot fail");
        writeln!(rendered, "  help: {}", case.help_text())
            .expect("writing to a String cannot fail");
    }
    let settings = crate::snapshot_test_support::snapshot_settings("trusted_shell");
    settings.bind(|| insta::assert_snapshot!("english_shell_diagnostics", rendered));
}
