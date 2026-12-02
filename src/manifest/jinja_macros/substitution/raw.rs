//! Raw-block handling for the stand-in source scanner.
//!
//! `MiniJinja` ignores interior syntax until `{% endraw %}`, and finds the
//! terminator by examining each `{%` independently rather than pairing the
//! opening tag with the next `%}`. These helpers locate that terminator so the
//! scanner can skip the whole block. They are pure functions over characters
//! and hold no engine state.
//!
//! Tag recognition mirrors the engine's own `skip_basic_tag` grammar: one
//! optional whitespace-control marker may follow `{%` on the terminator only,
//! and a trailing marker must abut `%}` with no intervening space. Accepting a
//! marker separated from `%}` would end a raw block early, leaving the
//! scanner's view of what is code different from the engine's.

use super::scan::{find_index, is_identifier_continue};

/// Return the index just past a raw block opened at `index`, if there is one.
///
/// `MiniJinja` ignores interior syntax until `{% endraw %}`, and finds the
/// terminator by examining each `{%` independently rather than pairing the
/// opening tag with the next `%}`. The scan therefore advances past every
/// `{%` in raw text until one matches the engine's terminator grammar.
pub(super) fn raw_block_end(characters: &[char], index: usize) -> Option<usize> {
    let open_end = basic_tag_end(characters, index, "raw", false)?;
    let mut search = open_end;
    while let Some(candidate) = next_statement(characters, search) {
        if let Some(end) = basic_tag_end(characters, candidate, "endraw", true) {
            return Some(end);
        }
        search = candidate + 2;
    }
    None
}

/// Match `MiniJinja`'s `skip_basic_tag` grammar at `index`.
///
/// The engine strips one optional control marker after `{%` only when
/// `allow_leading_control` is set: `endraw` accepts it, but the opening `raw`
/// tag does not. The name is followed by optional ASCII whitespace, one
/// optional trailing marker, and then `%}` with nothing between.
fn basic_tag_end(
    characters: &[char],
    index: usize,
    name: &str,
    allow_leading_control: bool,
) -> Option<usize> {
    if characters.get(index) != Some(&'{') || characters.get(index + 1) != Some(&'%') {
        return None;
    }
    let mut cursor = index + 2;
    if allow_leading_control && matches!(characters.get(cursor), Some('-' | '+')) {
        cursor += 1;
    }
    cursor = skip_ascii_whitespace(characters, cursor);
    if !matches_word(characters, cursor, name) {
        return None;
    }
    cursor = skip_ascii_whitespace(characters, cursor + name.len());
    if matches!(characters.get(cursor), Some('-' | '+')) {
        cursor += 1;
    }
    if characters.get(cursor) == Some(&'%') && characters.get(cursor + 1) == Some(&'}') {
        Some(cursor + 2)
    } else {
        None
    }
}

/// Skip ASCII whitespace, as the engine's tag matcher does.
fn skip_ascii_whitespace(characters: &[char], mut index: usize) -> usize {
    while characters
        .get(index)
        .copied()
        .is_some_and(|character| character.is_ascii_whitespace())
    {
        index += 1;
    }
    index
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

/// Return the next `{%` at or after `from`.
fn next_statement(characters: &[char], from: usize) -> Option<usize> {
    find_index(characters, from, |index, character| {
        character == '{' && characters.get(index + 1) == Some(&'%')
    })
}
