//! Replace a located item's body with a poison the compiler resolves.
//!
//! Each replacement is built from the original file and preserves its length
//! and newline offsets. A body's interior becomes spaces, keeping its newlines,
//! with a call to a name that does not occur anywhere in the file written into
//! one newline-free run. If the item is compiled, name resolution fails at that
//! call; if it is not, the poison is never reached.
//!
//! The poison's name is checked against every identifier in the file, so a
//! local variable, item, or import cannot make it resolve accidentally. The
//! shortest run in a tiny body may leave room only for a bare path rather than
//! a call; even then the name is one the file never mentions.

use std::{collections::BTreeSet, ops::Range, path::Path};

use anyhow::{Context, Result, bail};
use proc_macro2::{TokenStream, TokenTree};

use super::{LocatedScope, Marker, Scope};
use crate::mutation_selection::{files, source};

/// Replace every scope's body in a disposable copy of the tree.
///
/// # Errors
///
/// Returns an error when a file cannot be read or written, when no newline-free
/// run in a body is large enough for a poison name, or when an edit would move
/// a source coordinate.
pub fn poison(root: &Path, located: &[LocatedScope]) -> Result<Vec<Marker>> {
    let mut files_seen: Vec<&str> = Vec::new();
    for item in located {
        if !files_seen.contains(&item.scope.file.as_str()) {
            files_seen.push(&item.scope.file);
        }
    }
    let mut markers = Vec::new();
    for file in files_seen {
        let scopes: Vec<&LocatedScope> = located
            .iter()
            .filter(|item| item.scope.file == file)
            .collect();
        let source_text = files::read(root, file)?;
        let mentioned = identifiers(&source_text)?;
        let mut replacements = Vec::with_capacity(scopes.len());
        for (index, item) in scopes.iter().enumerate() {
            let replacement = poisoned_body(&source_text, &item.scope, &mentioned, index)?;
            markers.push(Marker {
                file: file.to_owned(),
                body_start_line: item.scope.body_start_line,
                body_end_line: item.scope.body_end_line,
            });
            replacements.push((item.scope.body.clone(), replacement));
        }
        replacements.sort_by_key(|(range, _)| range.start);
        let edited = apply(&source_text, &replacements)?;
        source::ensure_coordinates_preserved(&source_text, &edited)?;
        files::write(root, file, &edited)?;
    }
    Ok(markers)
}

/// Build one body replacement.
fn poisoned_body(
    source_text: &str,
    scope: &Scope,
    identifiers: &BTreeSet<String>,
    index: usize,
) -> Result<Vec<u8>> {
    let interior = source_text
        .get(scope.body.clone())
        .context("a scope body does not lie on the source")?;
    let mut bytes = interior.as_bytes().to_vec();
    let mut names = Vec::new();
    for suffix in [
        format!("zzq_scope_{index}"),
        "zzq".to_owned(),
        "zq".to_owned(),
        "q".to_owned(),
    ] {
        if !identifiers.contains(&suffix) {
            names.push(suffix);
        }
    }
    let mut chosen = None;
    for name in &names {
        if let Some((run, with_call)) = find_run(&bytes, name.len()) {
            chosen = Some((name.clone(), run, with_call));
            break;
        }
    }
    let Some((name, run, with_call)) = chosen else {
        bail!(
            "{}: the body of `{}` has no newline-free run large enough for a \
             poison name, so its exclusion cannot be classified",
            scope.file,
            scope.label
        );
    };
    let mut text = name;
    if with_call {
        text.push_str("()");
    }
    for byte in &mut bytes {
        if *byte != b'\n' && *byte != b'\r' {
            *byte = b' ';
        }
    }
    let written = text.as_bytes();
    let target = bytes
        .get_mut(run)
        .context("the poison run does not lie in the body")?;
    target
        .get_mut(..written.len())
        .context("the poison text does not fit its run")?
        .copy_from_slice(written);
    Ok(bytes)
}

/// Find a run of non-newline bytes at least `width` long.
///
/// Returns the run and whether two extra bytes remain for a call's parentheses.
/// The first run with room for `()` is preferred, so the poison is an
/// unresolved function call rather than a path that might name a value.
pub(super) fn find_run(bytes: &[u8], width: usize) -> Option<(Range<usize>, bool)> {
    let mut fallback = None;
    let mut start = 0_usize;
    for (index, byte) in bytes.iter().enumerate() {
        if *byte != b'\n' && *byte != b'\r' {
            continue;
        }
        let length = index.saturating_sub(start);
        if length >= width.saturating_add(2) {
            return Some((start..index, true));
        }
        if length >= width && fallback.is_none() {
            fallback = Some((start..index, false));
        }
        start = index.saturating_add(1);
    }
    let length = bytes.len().saturating_sub(start);
    if length >= width.saturating_add(2) {
        return Some((start..bytes.len(), true));
    }
    if length >= width && fallback.is_none() {
        fallback = Some((start..bytes.len(), false));
    }
    fallback
}

/// Replace `replacements` in `source_text`.
fn apply(source_text: &str, replacements: &[(Range<usize>, Vec<u8>)]) -> Result<String> {
    let mut output = Vec::with_capacity(source_text.len());
    let mut cursor = 0_usize;
    for (range, replacement) in replacements {
        let unchanged = source_text
            .get(cursor..range.start)
            .context("a poison range is out of order")?;
        output.extend_from_slice(unchanged.as_bytes());
        output.extend_from_slice(replacement);
        cursor = range.end;
    }
    let tail = source_text
        .get(cursor..)
        .context("a poison range runs past the source")?;
    output.extend_from_slice(tail.as_bytes());
    String::from_utf8(output).context("a poisoned source is not valid UTF-8")
}

/// Every identifier mentioned in `source_text`, used to avoid a resolving poison.
///
/// # Errors
///
/// Returns an error when the source does not tokenize.
pub(super) fn identifiers(source_text: &str) -> Result<BTreeSet<String>> {
    let stream: TokenStream = source_text.parse().map_err(|error| {
        anyhow::anyhow!("tokenize a source file to choose a poison name: {error}")
    })?;
    let mut found = BTreeSet::new();
    collect_identifiers(&stream, &mut found);
    Ok(found)
}

/// Recursively collect identifiers from a token tree.
fn collect_identifiers(stream: &TokenStream, found: &mut BTreeSet<String>) {
    for token in stream.clone() {
        match token {
            TokenTree::Ident(identifier) => {
                found.insert(identifier.to_string());
            }
            TokenTree::Group(group) => collect_identifiers(&group.stream(), found),
            TokenTree::Punct(_) | TokenTree::Literal(_) => {}
        }
    }
}
