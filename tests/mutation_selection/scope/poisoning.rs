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
    let mut markers = Vec::new();
    for file in files_in_order(located) {
        let scopes: Vec<&LocatedScope> = located
            .iter()
            .filter(|item| item.scope.file == file)
            .collect();
        poison_file(root, file, &scopes, &mut markers)?;
    }
    Ok(markers)
}

/// Each distinct file, in the order its first scope appears.
fn files_in_order(located: &[LocatedScope]) -> Vec<&str> {
    let mut files = Vec::new();
    for item in located {
        if !files.contains(&item.scope.file.as_str()) {
            files.push(item.scope.file.as_str());
        }
    }
    files
}

/// Replace every scope's body in one file and record where each was written.
fn poison_file(
    root: &Path,
    file: &str,
    scopes: &[&LocatedScope],
    markers: &mut Vec<Marker>,
) -> Result<()> {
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
    files::write(root, file, &edited)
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
    let bytes = blank_non_newlines(interior.as_bytes());
    let Some((name, run, with_call)) = choose_poison(&bytes, identifiers, index) else {
        bail!(
            "{}: the body of `{}` has no newline-free run large enough for a \
             poison name, so its exclusion cannot be classified",
            scope.file,
            scope.label
        );
    };
    let text = if with_call { format!("{name}()") } else { name };
    write_poison(bytes, run, &text)
}

/// Replace every byte that is not a newline with a space.
fn blank_non_newlines(source: &[u8]) -> Vec<u8> {
    source
        .iter()
        .map(|byte| match *byte {
            b'\n' | b'\r' => *byte,
            _ => b' ',
        })
        .collect()
}

/// Pick the first poison name that fits a newline-free run.
///
/// Names are tried in order of preference, and each is skipped if the file
/// already mentions it.
fn choose_poison(
    bytes: &[u8],
    identifiers: &BTreeSet<String>,
    index: usize,
) -> Option<(String, Range<usize>, bool)> {
    candidate_names(identifiers, index)
        .into_iter()
        .find_map(|name| find_run(bytes, name.len()).map(|(run, with_call)| (name, run, with_call)))
}

/// The poison names the file does not already mention, most specific first.
fn candidate_names(identifiers: &BTreeSet<String>, index: usize) -> Vec<String> {
    let mut names = vec![format!("zzq_scope_{index}")];
    names.extend(["zzq", "zq", "q"].map(str::to_owned));
    names.retain(|name| !identifiers.contains(name));
    names
}

/// Write `text` into `run`, which must lie in `bytes` and be large enough.
fn write_poison(mut bytes: Vec<u8>, run: Range<usize>, text: &str) -> Result<Vec<u8>> {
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
    for run in newline_free_runs(bytes) {
        let length = run.end.saturating_sub(run.start);
        if length >= width.saturating_add(2) {
            return Some((run, true));
        }
        if length >= width && fallback.is_none() {
            fallback = Some((run, false));
        }
    }
    fallback
}

/// Every run of bytes between newline characters, in order.
fn newline_free_runs(bytes: &[u8]) -> Vec<Range<usize>> {
    let mut runs = Vec::new();
    let mut start = 0_usize;
    for (index, byte) in bytes.iter().enumerate() {
        if *byte == b'\n' || *byte == b'\r' {
            runs.push(start..index);
            start = index.saturating_add(1);
        }
    }
    runs.push(start..bytes.len());
    runs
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
