//! Bound the diagnostic text a hostile operator value can produce.
//!
//! A configured path is operator policy, not trusted input, and it may be
//! arbitrarily long or carry terminal control sequences. These tests prove the
//! rendered message escapes and truncates it, and that the skipped-component
//! summary stays a bounded digest rather than a transcript.

use super::{ShellDiagnostic, name, skipped};
use crate::cli_localization::build_localizer;
use crate::localization::set_localizer_for_tests;
use crate::shell_selection::HostFamily;
use crate::trusted_shell::error::{ShellResolutionError, UnavailableCause};
use crate::trusted_shell::search_path::SkipReason;
use camino::Utf8PathBuf;
use std::sync::Arc;

/// A hostile executable is escaped, truncated, and never floods the message.
#[test]
fn an_overlong_executable_is_bounded_and_escaped() {
    let _lock =
        test_support::localizer_test_lock().expect("the localizer test lock must be available");
    let _guard = set_localizer_for_tests(Arc::from(build_localizer(Some("en-US"))));
    let hostile = format!("/opt/\n\u{1b}[31m{}TAIL", "x".repeat(200));
    let diagnostic = ShellDiagnostic::from_resolution(
        ShellResolutionError::Unavailable {
            name: name("dash"),
            cause: UnavailableCause::Missing {
                executable: Utf8PathBuf::from(hostile),
            },
        },
        HostFamily::UnixLike,
    );
    let rendered = diagnostic.to_string();
    assert!(
        rendered.contains('…'),
        "the preview must state its truncation: {rendered:?}"
    );
    assert!(
        !rendered.contains('\n'),
        "a newline in the path must be escaped: {rendered:?}"
    );
    assert!(
        !rendered.contains('\u{1b}'),
        "an escape sequence in the path must be escaped: {rendered:?}"
    );
    assert!(
        rendered.contains("\\n") && rendered.contains("\\u{1b}"),
        "the escapes must remain visible as text: {rendered:?}"
    );
    assert!(
        !rendered.contains("TAIL"),
        "text beyond the bound must be omitted: {rendered:?}"
    );
    assert!(
        rendered.chars().count() < 250,
        "the diagnostic must stay bounded, got {} characters: {rendered:?}",
        rendered.chars().count()
    );
}

/// The skipped summary states the count and shows at most three entries.
#[test]
fn the_skipped_summary_counts_and_bounds_the_entries() {
    let _lock =
        test_support::localizer_test_lock().expect("the localizer test lock must be available");
    let _guard = set_localizer_for_tests(Arc::from(build_localizer(Some("en-US"))));
    let entries: Vec<(usize, SkipReason)> = (0..10)
        .map(|position| (position, SkipReason::Empty))
        .collect();
    let diagnostic = ShellDiagnostic::from_resolution(
        ShellResolutionError::Unavailable {
            name: name("dash"),
            cause: UnavailableCause::NoAdmissibleDirectory {
                skipped: skipped(&entries),
            },
        },
        HostFamily::UnixLike,
    );
    let rendered = diagnostic.to_string();
    assert!(
        rendered.contains("10 ("),
        "the summary must count every skipped entry: {rendered}"
    );
    for shown in ["0: empty", "1: empty", "2: empty"] {
        assert!(
            rendered.contains(shown),
            "the summary must show {shown:?}: {rendered}"
        );
    }
    for omitted in ["3: empty", "9: empty"] {
        assert!(
            !rendered.contains(omitted),
            "the summary must omit {omitted:?}: {rendered}"
        );
    }
}
