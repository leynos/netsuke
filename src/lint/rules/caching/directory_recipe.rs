//! Recognize manifest recipes whose commands create a directory.
//!
//! Netsuke has no directory target type, so the linter reads the recipe's
//! leading commands: every shell segment must invoke `mkdir`. A recipe that
//! creates a directory and then writes a real output is not a directory recipe.
//!
//! A delegating recipe is not terminal here; the classifier resolves it
//! through the manifest's named-rule graph.

use crate::ast::{Recipe, StringOrList};
use crate::lint::rules::shellscan;

/// Report whether a command or script recipe creates a directory.
///
/// A [`Recipe::Rule`] is a delegation rather than a terminal command, so it is
/// reported as false; the classifier decides delegated rules separately.
pub(super) fn recipe_creates_directory(recipe: &Recipe) -> bool {
    match recipe {
        Recipe::Command { command, .. } => command_creates_directory(command),
        Recipe::Script { script } => !script.trim().is_empty() && is_mkdir(script),
        Recipe::Rule { .. } => false,
    }
}

/// Report whether every command in the list invokes `mkdir`.
fn command_creates_directory(command: &StringOrList) -> bool {
    match command {
        StringOrList::Empty => false,
        StringOrList::String(text) => is_mkdir(text),
        StringOrList::List(texts) => !texts.is_empty() && texts.iter().all(|text| is_mkdir(text)),
    }
}

/// Report whether every segment of `text` invokes `mkdir`.
fn is_mkdir(text: &str) -> bool {
    let segments = shellscan::segments(text);
    let mut words = segments
        .iter()
        .filter_map(|(_, segment)| shellscan::leading_word(segment))
        .map(|(_, word)| word.rsplit('/').next().unwrap_or(word))
        .peekable();
    words.peek().is_some() && words.all(|word| word == "mkdir")
}
