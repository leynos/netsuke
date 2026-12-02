//! Raw-block handling for the stand-in source scanner.
//!
//! `MiniJinja` ignores interior syntax until `{% endraw %}`, and finds the
//! terminator by examining each `{%` independently rather than pairing the
//! opening tag with the next `%}`. These helpers locate that terminator so the
//! scanner can skip the whole block. They are pure functions over characters
//! and hold no engine state.

use super::scan::{find_index, is_identifier_continue};

/// Return the index just past a raw block opened at `index`, if there is one.
///
/// `MiniJinja` ignores interior syntax until `{% endraw %}`, and finds the
/// terminator by examining each `{%` independently rather than pairing the
/// opening tag with the next `%}`. The scan therefore advances past every
/// `{%` in raw text until one names `endraw`.
pub(super) fn raw_block_end(characters: &[char], index: usize) -> Option<usize> {
    if characters.get(index) != Some(&'{') || characters.get(index + 1) != Some(&'%') {
        return None;
    }
    let open_end = statement_end(characters, index)?;
    if tag_content(characters, index, open_end)? != "raw" {
        return None;
    }
    let mut search = open_end;
    while let Some(candidate) = next_statement(characters, search) {
        if let Some(end) = endraw_end(characters, candidate) {
            return Some(end);
        }
        search = candidate + 2;
    }
    None
}

/// Return the index just past `{% endraw %}` at `index`, if it is one.
fn endraw_end(characters: &[char], index: usize) -> Option<usize> {
    if characters.get(index) != Some(&'{') || characters.get(index + 1) != Some(&'%') {
        return None;
    }
    let mut cursor = skip_tag_controls(characters, index + 2);
    if !matches_word(characters, cursor, "endraw") {
        return None;
    }
    cursor = skip_tag_controls(characters, cursor + "endraw".len());
    if characters.get(cursor) == Some(&'%') && characters.get(cursor + 1) == Some(&'}') {
        Some(cursor + 2)
    } else {
        None
    }
}

/// Skip whitespace and whitespace-control markers inside a tag.
fn skip_tag_controls(characters: &[char], mut index: usize) -> usize {
    while characters.get(index).copied().is_some_and(is_tag_control) {
        index += 1;
    }
    index
}

/// Return whether `character` is tag whitespace or a whitespace-control mark.
const fn is_tag_control(character: char) -> bool {
    character.is_whitespace() || character == '-' || character == '+'
}

/// Return whether `word` appears at `index` and is not part of a longer name.
fn matches_word(characters: &[char], index: usize, word: &str) -> bool {
    let matches = word
        .chars()
        .enumerate()
        .all(|(offset, character)| characters.get(index + offset) == Some(&character));
    matches
        && !characters
            .get(index + word.chars().count())
            .is_some_and(|character| is_identifier_continue(*character))
}

/// Return the index just past the `%}` that closes the statement at `open`.
fn statement_end(characters: &[char], open: usize) -> Option<usize> {
    find_index(characters, open + 2, |index, character| {
        character == '%' && characters.get(index + 1) == Some(&'}')
    })
    .map(|index| index + 2)
}

/// Return the next `{%` at or after `from`.
fn next_statement(characters: &[char], from: usize) -> Option<usize> {
    find_index(characters, from, |index, character| {
        character == '{' && characters.get(index + 1) == Some(&'%')
    })
}

/// Return the trimmed tag text between `open` and `end`, without controls.
fn tag_content(characters: &[char], open: usize, end: usize) -> Option<String> {
    let slice = characters.get(open + 2..end.checked_sub(2)?)?;
    Some(
        slice
            .iter()
            .collect::<String>()
            .trim_matches(|character: char| {
                character == '-' || character == '+' || character.is_whitespace()
            })
            .to_owned(),
    )
}
