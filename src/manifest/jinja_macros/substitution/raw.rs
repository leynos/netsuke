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

/// A character position paired with the source it indexes.
#[derive(Clone, Copy)]
struct At<'a> {
    /// Characters being scanned.
    characters: &'a [char],
    /// Offset of the current character.
    index: usize,
}

/// A tag name the matcher recognises.
#[derive(Clone, Copy)]
struct TagName(&'static str);

/// Whether the grammar accepts a whitespace-control marker after `{%`.
#[derive(Clone, Copy)]
enum LeadingControl {
    /// The opening `raw` tag: no marker after `{%`.
    Refused,
    /// The `endraw` terminator: one marker after `{%` is allowed.
    Allowed,
}

/// Return the index just past a raw block opened at `index`, if there is one.
///
/// `MiniJinja` ignores interior syntax until `{% endraw %}`, and finds the
/// terminator by examining each `{%` independently rather than pairing the
/// opening tag with the next `%}`. The scan therefore advances past every
/// `{%` in raw text until one matches the engine's terminator grammar.
pub(super) fn raw_block_end(characters: &[char], index: usize) -> Option<usize> {
    let open_end = basic_tag_end(
        At { characters, index },
        TagName("raw"),
        LeadingControl::Refused,
    )?;
    let mut search = open_end;
    while let Some(candidate) = next_statement(At {
        characters,
        index: search,
    }) {
        if let Some(end) = basic_tag_end(
            At {
                characters,
                index: candidate,
            },
            TagName("endraw"),
            LeadingControl::Allowed,
        ) {
            return Some(end);
        }
        search = candidate + 2;
    }
    None
}

/// Match `MiniJinja`'s `skip_basic_tag` grammar at `at`.
///
/// The engine strips one optional control marker after `{%` only for the
/// terminator; the opening `raw` tag may not carry one. The name is followed
/// by optional ASCII whitespace, one optional trailing marker, and then `%}`
/// with nothing between.
fn basic_tag_end(at: At<'_>, name: TagName, leading: LeadingControl) -> Option<usize> {
    ensure_block_start(at)?;
    let after_open = At {
        characters: at.characters,
        index: at.index + 2,
    };
    let after_marker = skip_optional_marker(after_open, leading);
    let after_space = skip_ascii_whitespace(after_marker);
    ensure_word(after_space, name)?;
    let close = At {
        characters: at.characters,
        index: after_space.index + name.0.len(),
    };
    block_close_end(skip_optional_trailing_marker(close))
}

/// Return `Some(())` when `at` opens a `{%` block tag.
fn ensure_block_start(at: At<'_>) -> Option<()> {
    (at.characters.get(at.index) == Some(&'{') && at.characters.get(at.index + 1) == Some(&'%'))
        .then_some(())
}

/// Skip one leading control marker when the engine's grammar allows it.
fn skip_optional_marker(at: At<'_>, leading: LeadingControl) -> At<'_> {
    if matches!(leading, LeadingControl::Allowed) {
        marker_after(at)
    } else {
        at
    }
}

/// Skip one whitespace-control marker at `at`, if present.
fn marker_after(at: At<'_>) -> At<'_> {
    if matches!(at.characters.get(at.index), Some('-' | '+')) {
        At {
            characters: at.characters,
            index: at.index + 1,
        }
    } else {
        at
    }
}

/// Return `Some(())` when `name` appears at `at` as a whole word.
fn ensure_word(at: At<'_>, name: TagName) -> Option<()> {
    matches_word(at, name).then_some(())
}

/// Skip whitespace and one trailing marker after the tag name.
fn skip_optional_trailing_marker(at: At<'_>) -> At<'_> {
    marker_after(skip_ascii_whitespace(at))
}

/// Return the index just past `%}` at `at`, if it closes the tag.
fn block_close_end(at: At<'_>) -> Option<usize> {
    (at.characters.get(at.index) == Some(&'%') && at.characters.get(at.index + 1) == Some(&'}'))
        .then_some(at.index + 2)
}

/// Skip ASCII whitespace, as the engine's tag matcher does.
fn skip_ascii_whitespace(mut at: At<'_>) -> At<'_> {
    while at
        .characters
        .get(at.index)
        .copied()
        .is_some_and(|character| character.is_ascii_whitespace())
    {
        at.index += 1;
    }
    at
}

/// Return whether `name` appears at `at` and is not part of a longer name.
fn matches_word(at: At<'_>, name: TagName) -> bool {
    let word = name.0;
    let matches = word
        .chars()
        .enumerate()
        .all(|(offset, character)| at.characters.get(at.index + offset) == Some(&character));
    matches
        && !at
            .characters
            .get(at.index + word.chars().count())
            .is_some_and(|character| is_identifier_continue(*character))
}

/// Return the next `{%` at or after `at`.
fn next_statement(at: At<'_>) -> Option<usize> {
    find_index(at.characters, at.index, |index, character| {
        character == '{' && at.characters.get(index + 1) == Some(&'%')
    })
}
