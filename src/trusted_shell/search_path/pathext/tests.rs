//! Pin the strict `PATHEXT` grammar, normalization, and defaults.

use super::{DEFAULT_PATHEXT, parse_pathext};
use crate::trusted_shell::error::PathExtFault;
use crate::trusted_shell::search_path::EntryIndex;
use rstest::rstest;
use std::ffi::OsStr;

/// Build a `PathExtFault` for one entry position.
fn entry_blank(index: usize) -> PathExtFault {
    PathExtFault::EntryBlank {
        index: EntryIndex::new(index),
    }
}

/// Build a malformed-entry fault for one position.
fn entry_malformed(index: usize) -> PathExtFault {
    PathExtFault::EntryMalformed {
        index: EntryIndex::new(index),
    }
}

/// Parse a present value.
fn parse(value: &str) -> Result<Vec<String>, PathExtFault> {
    parse_pathext(Some(OsStr::new(value)))
}

/// The fixed ADR-019 extension sequence, lower-cased and dot-prefixed.
#[test]
fn the_unset_default_is_the_adr_019_sequence() {
    assert_eq!(
        parse_pathext(None),
        Ok(DEFAULT_PATHEXT
            .into_iter()
            .map(str::to_owned)
            .collect::<Vec<_>>()),
        "an unset PATHEXT uses the fixed default"
    );
    assert_eq!(
        DEFAULT_PATHEXT,
        [
            ".com", ".exe", ".bat", ".cmd", ".vbs", ".vbe", ".js", ".jse", ".wsf", ".wsh", ".msc",
        ],
        "the default must match the ADR-019 list exactly"
    );
}

/// Accept well-formed entries in first-seen order, normalized.
#[rstest]
#[case::already_normalized(".exe", &[".exe"])]
#[case::dot_optional("EXE", &[".exe"])]
#[case::case_folded(".ExE", &[".exe"])]
#[case::trim_space(" .exe ", &[".exe"])]
#[case::trim_tab("\t.exe\t", &[".exe"])]
#[case::two_entries(".com;.exe", &[".com", ".exe"])]
#[case::digits(".a1;.b2", &[".a1", ".b2"])]
#[case::mixed("COM;.exe;.BAT", &[".com", ".exe", ".bat"])]
fn accepted_entries_are_normalized_in_order(#[case] value: &str, #[case] expected: &[&str]) {
    let wanted: Vec<String> = expected.iter().map(|entry| (*entry).to_owned()).collect();
    assert_eq!(parse(value), Ok(wanted), "{value:?} should be accepted");
}

/// Deduplicate normalized entries while retaining first-occurrence order.
#[rstest]
#[case::case_variants(".exe;.EXE;.Exe", &[".exe"])]
#[case::dotted_and_bare("exe;.exe", &[".exe"])]
#[case::order_kept(".exe;.com;.exe", &[".exe", ".com"])]
#[case::interleaved(".com;.exe;.com;.bat;.exe", &[".com", ".exe", ".bat"])]
fn duplicates_keep_first_occurrence_order(#[case] value: &str, #[case] expected: &[&str]) {
    let wanted: Vec<String> = expected.iter().map(|entry| (*entry).to_owned()).collect();
    assert_eq!(
        parse(value),
        Ok(wanted),
        "{value:?} should deduplicate in first order"
    );
}

/// Reject a whole-value fault before any entry is examined.
#[rstest]
#[case::empty("", PathExtFault::ValueEmpty)]
#[case::nul(".exe\0.bat", PathExtFault::ValueNul)]
fn whole_value_faults_are_rejected(#[case] value: &str, #[case] fault: PathExtFault) {
    assert_eq!(
        parse(value),
        Err(fault),
        "{value:?} should be rejected as a whole value"
    );
}

/// Reject a non-Unicode value.
#[test]
fn a_non_unicode_value_is_rejected() {
    let raw = non_unicode_value();
    assert_eq!(
        parse_pathext(Some(&raw)),
        Err(PathExtFault::ValueNotUnicode),
        "a value that is not Unicode must be rejected"
    );
}

/// Build `.exe;<invalid>` in the build host's own encoding.
#[cfg(unix)]
fn non_unicode_value() -> std::ffi::OsString {
    use std::os::unix::ffi::OsStringExt;
    std::ffi::OsString::from_vec(b".exe;\xff".to_vec())
}

/// Build `.exe;<lone surrogate>` in the build host's own encoding.
#[cfg(windows)]
fn non_unicode_value() -> std::ffi::OsString {
    use std::os::windows::ffi::OsStringExt;
    std::ffi::OsString::from_wide(&[
        u16::from(b'.'),
        u16::from(b'e'),
        u16::from(b'x'),
        u16::from(b'e'),
        u16::from(b';'),
        0xD800,
    ])
}

/// Reject blank entries at their exact position.
#[rstest]
#[case::leading(";.exe", 0)]
#[case::trailing(".exe;", 1)]
#[case::doubled(".exe;;.com", 1)]
#[case::only(";", 0)]
#[case::whitespace("   ", 0)]
#[case::tab_only("\t\t", 0)]
#[case::later(".com;.exe;   ;.bat", 2)]
fn blank_entries_are_rejected(#[case] value: &str, #[case] index: usize) {
    assert_eq!(
        parse(value),
        Err(entry_blank(index)),
        "{value:?} should report a blank entry at {index}"
    );
}

/// Reject entries that violate the raw extension grammar.
#[rstest]
#[case::dot_only(".", 0)]
#[case::two_dots("..exe", 0)]
#[case::trailing_dot(".exe.", 0)]
#[case::interior_space(".e xe", 0)]
#[case::interior_dot(".e.xe", 0)]
#[case::symbol(".e$e", 0)]
#[case::non_ascii_letter(".é", 0)]
#[case::arabic_digit(".\u{0661}", 0)]
#[case::nbsp("\u{00A0}.exe", 0)]
#[case::second_entry(".exe;.c$m", 1)]
fn malformed_entries_are_rejected(#[case] value: &str, #[case] index: usize) {
    assert_eq!(
        parse(value),
        Err(entry_malformed(index)),
        "{value:?} should report a malformed entry at {index}"
    );
}
