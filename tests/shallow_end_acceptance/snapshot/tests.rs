//! Cases for the snapshot normalizer.
//!
//! The normalizer must replace host paths and Ninja's status line, and leave
//! Netsuke's own lines byte-exact, so a snapshot failure points at a real
//! change rather than at a host path or a Ninja release.

use super::{is_ninja_status, normalize_argument, normalize_line};
use camino::Utf8Path;

/// A staged temporary root used by the normalizer cases.
const ROOT: &str = "/tmp/abc123";

/// The workspace path under the staged root.
const WORKSPACE: &str = "/tmp/abc123/workspace";

#[test]
fn the_workspace_path_is_replaced() {
    let workspace = Utf8Path::new(WORKSPACE);
    let root = Utf8Path::new(ROOT);
    let normalized = normalize_line(
        "Info: Stage 1/6: Reading manifest file /tmp/abc123/workspace/Netsukefile",
        workspace,
        root,
    );
    assert!(
        normalized.contains("[WS]/Netsukefile"),
        "the workspace path should become [WS], got {normalized:?}"
    );
    assert!(
        !normalized.contains("/tmp/abc123"),
        "no host path should survive, got {normalized:?}"
    );
}

#[test]
fn a_ninja_status_line_is_replaced() {
    let workspace = Utf8Path::new("/ws");
    let root = Utf8Path::new("/root");
    assert_eq!(
        normalize_line("[1/1] Building \u{2068}hello.txt\u{2069}", workspace, root),
        "[NINJA STATUS LINE]",
        "Ninja's status line should be replaced by a fixed marker"
    );
}

#[test]
fn a_netsuke_stage_line_is_byte_exact() {
    let workspace = Utf8Path::new("/ws");
    let root = Utf8Path::new("/root");
    let line = "Info: Stage 6/6: Synthesising Ninja build plan and executing Build";
    assert_eq!(
        normalize_line(line, workspace, root),
        line,
        "Netsuke's own stage line should be unchanged"
    );
}

#[test]
fn a_bracketed_line_that_is_not_progress_is_kept() {
    assert!(
        !is_ninja_status("[INFO] something"),
        "a bracketed line without N/M counts is not a Ninja status"
    );
    assert!(
        is_ninja_status("[12/34] Building out"),
        "a bracketed N/M line is a Ninja status"
    );
}

#[test]
fn the_temporary_build_file_is_replaced() {
    let workspace = Utf8Path::new(WORKSPACE);
    let root = Utf8Path::new(ROOT);
    let normalized = normalize_argument("/tmp/abc123/tmp/netsuke.AbCdEf.ninja", workspace, root);
    assert_eq!(
        normalized, "[BUILD_FILE]",
        "a temporary build-file path should become a stable marker"
    );
}

#[test]
fn fluent_isolation_marks_survive_normalization() {
    let workspace = Utf8Path::new("/ws");
    let root = Utf8Path::new("/root");
    let line = "[in progress] Stage 1/6: Reading \u{2068}Netsukefile\u{2069}";
    assert_eq!(
        normalize_line(line, workspace, root),
        line,
        "isolation marks in Netsuke's diagnostics should stay byte-exact"
    );
}
