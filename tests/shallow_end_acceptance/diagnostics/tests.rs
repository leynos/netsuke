//! Cases for the default-diagnostics allowlist.
//!
//! The lines are the shapes a real piped run prints, recovered during the M0
//! spike. The matcher must accept them and reject an extra line, so a capture
//! with one unexpected warning fails — the non-vacuity control from OBL-3.

use super::{first_rejected, reject};
use rstest::rstest;

#[rstest]
#[case("[in progress] Stage 1/6: Reading manifest file")]
#[case("[done] Stage 1/6: Reading manifest file")]
#[case("[done] Stage 6/6: Synthesising Ninja plan and executing Build")]
#[case("Task 1/1: Building hello.txt")]
#[case(r"Task 1/1: Building \u{2068}hello.txt\u{2069}")]
#[case("✔ Success: Build complete.")]
fn permitted_lines_are_accepted(#[case] line: &str) {
    assert_eq!(reject(line), None, "the line {line:?} should be permitted");
}

#[rstest]
#[case("[in progress] Stage 7/6: Reading manifest file", "index out of range")]
#[case("[done] Stage 1/6: An unknown stage", "unknown description")]
#[case("[warning] Stage 1/6: Reading manifest file", "an unknown state")]
#[case("Warning: this manifest uses an untyped input", "a warning")]
#[case("Error: something went wrong", "an error")]
#[case("Info: Timing: Total pipeline time: 1.2s", "a timing line")]
fn unpermitted_lines_are_rejected(#[case] line: &str, #[case] why: &str) {
    assert!(
        reject(line).is_some(),
        "the line {line:?} should be rejected because it is {why}"
    );
}

#[test]
fn the_isolation_marks_are_stripped_before_matching() {
    // The real line carries a U+2068/U+2069 pair around each variable; the
    // matcher must still accept it once the marks are normalized away.
    let line = "[\u{2068}done\u{2069}] \u{2068}Stage \u{2068}1\u{2069}/\u{2068}6\u{2069}: \u{2068}Reading manifest file\u{2069}\u{2069}";
    assert_eq!(
        reject(line),
        None,
        "an isolate-wrapped stage line should be permitted"
    );
}

#[test]
fn one_extra_line_fails_the_capture() {
    let stderr = concat!(
        "[done] Stage 1/6: Reading manifest file\n",
        "✔ Success: Build complete.\n",
        "Warning: an unexpected maturity message\n",
    );

    let rejected = first_rejected(stderr).expect("the capture should be rejected");
    assert!(
        rejected.contains("unexpected maturity message"),
        "the rejection should name the offending line, got {rejected:?}"
    );
}

#[test]
fn a_clean_capture_passes() {
    let stderr = concat!(
        "[done] Stage 1/6: Reading manifest file\n",
        "[done] Stage 6/6: Synthesising Ninja plan and executing Build\n",
        "✔ Success: Build complete.\n",
    );

    assert_eq!(
        first_rejected(stderr),
        None,
        "a clean stage capture should pass the allowlist"
    );
}
