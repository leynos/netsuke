//! Line and column arithmetic over the exact source text.
//!
//! `cargo-mutants` reports one-based lines and columns, and its columns come
//! from `proc-macro2`, which counts UTF-8 characters rather than bytes. The
//! syntax libraries used here expose byte offsets instead. Converting in one
//! place keeps the two coordinate systems from being confused, and makes the
//! same-width edit checks a comparison of byte offsets rather than of guesses.

use anyhow::{Context, Result, bail, ensure};

/// A one-based line and column in a source file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Position {
    /// One-based line number.
    pub line: usize,
    /// One-based column number, counted in characters from the line start.
    pub column: usize,
}

/// Convert `byte` into a one-based position in `source`.
///
/// # Errors
///
/// Returns an error when `byte` is not a character boundary of `source` or
/// when the offset cannot be represented.
pub fn position(source: &str, byte: usize) -> Result<Position> {
    let prefix = source
        .get(..byte)
        .with_context(|| format!("byte offset {byte} is not a source boundary"))?;
    let line = prefix
        .bytes()
        .filter(|value| *value == b'\n')
        .count()
        .checked_add(1)
        .context("the source has more lines than a position can hold")?;
    let line_start = prefix
        .rfind('\n')
        .map_or(0, |index| index.saturating_add(1));
    let column = source
        .get(line_start..byte)
        .context("the position's line start is not a source boundary")?
        .chars()
        .count()
        .checked_add(1)
        .context("the source has more columns than a position can hold")?;
    Ok(Position { line, column })
}

/// The one-based line containing `byte`.
///
/// # Errors
///
/// As [`position`].
pub fn line(source: &str, byte: usize) -> Result<usize> {
    Ok(position(source, byte)?.line)
}

/// Convert a one-based line and character column back into a byte offset.
///
/// # Errors
///
/// Returns an error when the line or column is zero, when the line does not
/// exist, or when the column lies past the end of its line.
pub fn byte_offset(source: &str, line: usize, column: usize) -> Result<usize> {
    ensure!(
        line >= 1 && column >= 1,
        "a position needs a one-based line and column, got {line}:{column}"
    );
    let mut current = 1_usize;
    let mut line_start = 0_usize;
    for (index, value) in source.bytes().enumerate() {
        if current == line {
            break;
        }
        if value == b'\n' {
            current = current
                .checked_add(1)
                .context("the source has more lines than a position can hold")?;
            line_start = index.saturating_add(1);
        }
    }
    ensure!(
        current == line,
        "line {line} does not exist in a source with {current} lines"
    );
    let line_text = source
        .get(line_start..)
        .context("the line start is not a source boundary")?
        .split('\n')
        .next()
        .unwrap_or_default();
    let character = column.saturating_sub(1);
    if character > line_text.chars().count() {
        bail!("column {column} on line {line} lies past the end of the line");
    }
    let byte_in_line = line_text
        .char_indices()
        .nth(character)
        .map_or(line_text.len(), |(offset, _)| offset);
    line_start
        .checked_add(byte_in_line)
        .context("the column overflows a byte offset")
}

/// The byte offsets of every newline in `source`, in order.
#[must_use]
pub fn newlines(source: &str) -> Vec<usize> {
    source
        .bytes()
        .enumerate()
        .filter_map(|(index, value)| (value == b'\n').then_some(index))
        .collect()
}

/// True when `edited` has the same length and newline positions as `original`.
///
/// A same-width token edit must not move any later coordinate. Comparing the
/// newline offsets is stronger than comparing the line count: it also catches
/// a newline that moved within the file.
///
/// # Errors
///
/// Returns an error when the two differ in length or newline position.
pub fn ensure_coordinates_preserved(original: &str, edited: &str) -> Result<()> {
    ensure!(
        original.len() == edited.len(),
        "the edit changed the file length from {} to {} bytes, which moves every \
         later coordinate",
        original.len(),
        edited.len()
    );
    ensure!(
        newlines(original) == newlines(edited),
        "the edit moved a newline, so at least one later line or column changed"
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    //! Positions are one-based, and a same-width edit preserves them.

    use super::{Position, byte_offset, ensure_coordinates_preserved, line, newlines, position};

    #[test]
    fn positions_are_one_based_and_start_at_each_line() {
        let source = "ab\ncd\n";
        assert_eq!(
            position(source, 0).expect("the first byte is a position"),
            Position { line: 1, column: 1 },
            "the first byte is line 1, column 1"
        );
        assert_eq!(
            position(source, 3).expect("the start of line 2 is a position"),
            Position { line: 2, column: 1 },
            "the byte after a newline starts the next line"
        );
        assert_eq!(
            line(source, 5).expect("line 2 has a second byte"),
            2,
            "the offset must map to its own line"
        );
    }

    #[test]
    fn positions_count_multibyte_characters_as_one_column() {
        let source = "éx\n";
        assert_eq!(
            position(source, 2).expect("the x is a source boundary"),
            Position { line: 1, column: 2 },
            "the two-byte character takes one column"
        );
        assert_eq!(
            position(source, 4).expect("the byte after the newline is a boundary"),
            Position { line: 2, column: 1 },
            "the next line starts at column one"
        );
    }

    #[test]
    fn byte_offsets_round_trip_a_position() {
        let source = "ab\ncd\n";
        assert_eq!(
            byte_offset(source, 1, 1).expect("the first position exists"),
            0,
            "the first position is the first byte"
        );
        assert_eq!(
            byte_offset(source, 2, 2).expect("the second line has a second column"),
            4,
            "the second column of the second line is byte four"
        );
    }

    #[test]
    fn byte_offsets_count_multibyte_characters_by_character_column() {
        let source = "éx";
        assert_eq!(
            byte_offset(source, 1, 2).expect("the x is the second character"),
            2,
            "the two-byte character occupies the first two bytes"
        );
        assert_eq!(
            byte_offset("é\nx", 2, 1).expect("the second line exists"),
            3,
            "the second line starts after the two-byte character and newline"
        );
    }

    #[test]
    fn byte_offsets_round_trip_a_multibyte_position() {
        let source = "éx\n";
        let byte = byte_offset(source, 1, 2).expect("the x is a position");
        assert_eq!(
            position(source, byte).expect("the byte offset is a position"),
            Position { line: 1, column: 2 },
            "the two conversions must agree"
        );
    }

    #[test]
    fn byte_offsets_reject_positions_past_the_source() {
        let source = "ab\n";
        assert!(
            byte_offset(source, 3, 1).is_err(),
            "a missing line must be rejected"
        );
        assert!(
            byte_offset(source, 1, 4).is_err(),
            "a column past the line must be rejected"
        );
    }

    #[test]
    fn newlines_are_reported_in_order() {
        assert_eq!(newlines("a\nb\n"), vec![1, 3], "each newline is reported");
        assert!(
            newlines("abc").is_empty(),
            "a single-line file has no newline"
        );
    }

    #[test]
    fn a_same_width_edit_preserves_coordinates() {
        ensure_coordinates_preserved("skip\nfn x() {}\n", "skix\nfn x() {}\n")
            .expect("a four-byte replacement must preserve coordinates");
    }

    #[test]
    fn a_length_change_is_rejected() {
        let error = ensure_coordinates_preserved("skip\n", "ski\n")
            .expect_err("a shorter edit must be rejected");
        assert!(
            error.to_string().contains("length"),
            "the failure must name the length change: {error}"
        );
    }

    #[test]
    fn a_moved_newline_is_rejected() {
        let error = ensure_coordinates_preserved("a\nbc", "ab\nc")
            .expect_err("a moved newline must be rejected");
        assert!(
            error.to_string().contains("newline"),
            "the failure must name the moved newline: {error}"
        );
    }
}
