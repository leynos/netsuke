//! Conservative source scanning for reserved and self-recursive names.
//!
//! `MiniJinja` does not expose the names a macro encloses, so the installer
//! cannot ask the engine which free names a stand-in captured. Instead it scans
//! the stand-in's own signature and body for bare identifier tokens. The scan
//! is deliberately conservative: it skips strings and `{# #}` comments, and a
//! false rejection is preferred to a stand-in that silently recurses through
//! the public global or captures a generated name.

use super::{DOUBLE_PREFIX, MacroDoubleError, OBSERVER_GLOBAL, ReservedNameKind};
use crate::manifest::jinja_macros::parse_macro_name;

/// Reject a stand-in that mentions a generated name or its own public name.
///
/// A stand-in named like the public name keeps its self-reference in-state, so
/// that one case is allowed.
///
/// # Errors
///
/// Returns [`MacroDoubleError::ReservedName`] when the stand-in names a
/// generated name, and [`MacroDoubleError::StandInRecurses`] when it calls the
/// public name from a differently named macro.
pub(crate) fn check_stand_in_source(
    public_name: &str,
    signature: &str,
    body: &str,
) -> Result<(), MacroDoubleError> {
    for name in identifiers(signature).into_iter().chain(identifiers(body)) {
        if name.starts_with(DOUBLE_PREFIX) || name == OBSERVER_GLOBAL {
            return Err(MacroDoubleError::ReservedName {
                name,
                kind: ReservedNameKind::Generated,
            });
        }
    }
    let stand_in_name = parse_macro_name(signature).ok();
    if stand_in_name.as_deref() != Some(public_name)
        && identifiers(body).iter().any(|name| name == public_name)
    {
        return Err(MacroDoubleError::StandInRecurses {
            name: public_name.to_owned(),
        });
    }
    Ok(())
}

/// Return the bare identifier tokens in `source`, skipping strings and
/// comments.
fn identifiers(source: &str) -> Vec<String> {
    let characters: Vec<char> = source.chars().collect();
    let mut tokens = Vec::new();
    let mut index = 0;
    while let Some(character) = characters.get(index).copied() {
        index = match character {
            '\'' | '"' => skip_quoted(&characters, index),
            '{' if characters.get(index + 1) == Some(&'#') => skip_comment(&characters, index),
            _ if is_identifier_start(character) => {
                let (token, next) = take_identifier(&characters, index);
                tokens.push(token);
                next
            }
            _ => index + 1,
        };
    }
    tokens
}

/// Skip a quoted string starting at `open`, honouring backslash escapes.
fn skip_quoted(characters: &[char], open: usize) -> usize {
    let quote = characters.get(open).copied().unwrap_or('\'');
    let mut index = open + 1;
    while let Some(character) = characters.get(index).copied() {
        if character == '\\' {
            index += 2;
        } else if character == quote {
            return index + 1;
        } else {
            index += 1;
        }
    }
    index
}

/// Skip a `{# ... #}` comment starting at `open`.
fn skip_comment(characters: &[char], open: usize) -> usize {
    let mut index = open + 2;
    while let Some(character) = characters.get(index).copied() {
        if character == '#' && characters.get(index + 1) == Some(&'}') {
            return index + 2;
        }
        index += 1;
    }
    index
}

/// Return whether `character` can start a Jinja identifier.
const fn is_identifier_start(character: char) -> bool {
    character.is_ascii_alphabetic() || character == '_'
}

/// Return whether `character` can continue a Jinja identifier.
const fn is_identifier_continue(character: char) -> bool {
    character.is_ascii_alphanumeric() || character == '_'
}

/// Take one identifier starting at `start`, returning it and the next index.
fn take_identifier(characters: &[char], start: usize) -> (String, usize) {
    let mut end = start;
    while let Some(character) = characters.get(end).copied() {
        if !is_identifier_continue(character) {
            break;
        }
        end += 1;
    }
    let slice = characters.get(start..end).unwrap_or(&[]);
    (slice.iter().collect(), end)
}
