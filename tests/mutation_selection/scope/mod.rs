//! Locate the Rust item a mutation belongs to, and poison that item's body.
//!
//! The wider exclusion guarantee needs one question answered by the ordinary
//! compiler: is the item containing a suppressed mutation part of the ordinary
//! build at all? The tool's own records supply the item's name and span;
//! [`locator`] collects the syntactic items and [`poisoning`] replaces a body
//! with a call to a name that does not exist. The build then fails exactly when
//! the compiler reaches that item.
//!
//! No `cfg` predicate is interpreted here. The `#[cfg(kani)]` item is located
//! like any other; whether it is compiled is the compiler's answer, not this
//! module's. The replacement preserves the file's length and newline offsets,
//! so every other reported coordinate still refers to the same source line.

use std::ops::Range;

use anyhow::{Context, Result, bail, ensure};

use super::catalogue::Mutant;
use super::source;

mod locator;
mod poisoning;

pub use poisoning::poison;

use locator::Candidate;

/// One item that contains a suppressed mutation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Scope {
    /// Repository-relative file.
    pub file: String,
    /// The item's identifier, for diagnostics.
    pub label: String,
    /// Byte range that will be replaced.
    pub body: Range<usize>,
    /// First line of the replaced body.
    pub body_start_line: usize,
    /// Last line of the replaced body.
    pub body_end_line: usize,
}

/// A scope together with the suppressed mutations attributed to it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocatedScope {
    /// The item.
    pub scope: Scope,
    /// The suppressed mutations inside it, in tool order.
    pub records: Vec<Mutant>,
}

/// Where a poisoned body was written, for matching compiler diagnostics.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Marker {
    /// Repository-relative file.
    pub file: String,
    /// First line of the replaced body.
    pub body_start_line: usize,
    /// Last line of the replaced body.
    pub body_end_line: usize,
}

/// Locate every record's scope in `source`.
///
/// # Errors
///
/// Returns an error when the source does not parse, when a record's item cannot
/// be identified, or when the identification is ambiguous. Silence would let
/// the contract pass on an item it never located.
pub fn locate(file: &str, source: &str, records: &[Mutant]) -> Result<Vec<LocatedScope>> {
    let candidates =
        locator::collect(source).with_context(|| format!("locate the items of {file}"))?;

    let mut located: Vec<LocatedScope> = Vec::new();
    for record in records {
        let byte = source::byte_offset(source, record.span.start.line, record.span.start.column)?;
        let candidate = choose(file, record, byte, &candidates)?;
        let scope = Scope {
            file: file.to_owned(),
            label: candidate.label.clone(),
            body_start_line: source::line(source, candidate.body.start)?,
            body_end_line: source::line(source, candidate.body.end.saturating_sub(1))?,
            body: candidate.body.clone(),
        };
        match located
            .iter_mut()
            .find(|existing| existing.scope.body == scope.body)
        {
            Some(existing) => existing.records.push(record.clone()),
            None => located.push(LocatedScope {
                scope,
                records: vec![record.clone()],
            }),
        }
    }
    ensure_no_scope_overlaps(file, &located)?;
    Ok(located)
}

/// Reject suppressed scopes whose poisoned ranges overlap.
///
/// A nested item is the case: poisoning both an outer body and an item inside
/// it would overwrite the inner poison. The outer item's compile status also
/// does not decide a nested item with its own `cfg`, so merging the records
/// would assert a rule this check cannot observe. The configuration is
/// reported as unclassified rather than guessed.
fn ensure_no_scope_overlaps(file: &str, located: &[LocatedScope]) -> Result<()> {
    let mut ranges: Vec<(&str, Range<usize>)> = located
        .iter()
        .map(|item| (item.scope.label.as_str(), item.scope.body.clone()))
        .collect();
    ranges.sort_by_key(|(_, range)| range.start);
    for pair in ranges.windows(2) {
        let [left, right] = pair else {
            continue;
        };
        ensure!(
            left.1.end <= right.1.start,
            "{file}: the suppressed scopes `{}` and `{}` overlap, and the wider \
             exclusion check has no classified meaning for nested poisoned scopes",
            left.0,
            right.0
        );
    }
    Ok(())
}

/// Choose the candidate containing `record` at byte offset `byte`.
fn choose<'a>(
    file: &str,
    record: &Mutant,
    byte: usize,
    candidates: &'a [Candidate],
) -> Result<&'a Candidate> {
    if let Some(function) = &record.function
        && let Some(identifier) = record.function_identifier()
    {
        let start_line = function.span.start.line;
        let exact: Vec<&Candidate> = candidates
            .iter()
            .filter(|candidate| candidate.label == identifier && candidate.item_start == start_line)
            .collect();
        match exact.as_slice() {
            [only] => {
                ensure!(
                    only.item.contains(&byte),
                    "{file}: `{identifier}` starts at line {start_line} but does \
                     not contain the mutation at {}; the tool's function span and \
                     the source disagree",
                    record.coordinate()
                );
                return Ok(*only);
            }
            [] => {}
            _ => bail!(
                "{file}: `{identifier}` at line {start_line} matches more than one \
                 syntactic item, so the mutation's scope is ambiguous"
            ),
        }
        let named: Vec<&Candidate> = candidates
            .iter()
            .filter(|candidate| candidate.label == identifier && candidate.item.contains(&byte))
            .collect();
        match named.as_slice() {
            [only] => return Ok(*only),
            [] => bail!(
                "{file}: the tool attributes {} to `{identifier}` at line \
                 {start_line}, but no such item contains that mutation",
                record.coordinate()
            ),
            _ => bail!(
                "{file}: the tool attributes {} to `{identifier}`, which matches \
                 more than one enclosing item",
                record.coordinate()
            ),
        }
    }
    smallest_containing(file, record, byte, candidates)
}

/// Choose the smallest item whose byte range contains the mutation.
fn smallest_containing<'a>(
    file: &str,
    record: &Mutant,
    byte: usize,
    candidates: &'a [Candidate],
) -> Result<&'a Candidate> {
    candidates
        .iter()
        .filter(|candidate| candidate.item.contains(&byte))
        .min_by_key(|candidate| candidate.item.end.saturating_sub(candidate.item.start))
        .with_context(|| {
            format!(
                "{file}: no function, constant, or static contains the mutation at {}",
                record.coordinate()
            )
        })
}

/// The route from a source tree to the compiler is exercised by the module's
/// tests; keeping them in their own file holds the locator's code in view.
#[cfg(test)]
mod tests;
