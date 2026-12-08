//! The tool's whole-package inventory, read without subject attribution.
//!
//! The fourteen-subject contract in [`super::inventory`] keeps only mutations
//! that fall inside designated implementations. The wider exclusion check has
//! the opposite need: it must see every record the tool reports, including
//! ones in files and items nobody designated, so it can compare two complete
//! inventories by source coordinates.
//!
//! Nothing here decides what should be selected. A record is either in the
//! tool's output or it is not; this module only parses it and gives the
//! reported span a stable key.

use std::{path::Path, process::Command, time::Duration};

use anyhow::{Context, Result, ensure};
use camino::Utf8Path;
use serde::Deserialize;

use super::inventory;

/// The most either stream of one probe may produce.
///
/// The full-package inventory is roughly 13 MiB of JSON at the time of
/// writing. A runaway tool that emits more than this is a fault to report, not
/// evidence to parse into memory.
pub const STREAM_LIMIT: usize = 64 * 1024 * 1024;

/// A one-based position in a source file, as the tool reports it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Position {
    /// One-based line number.
    pub line: usize,
    /// One-based column number.
    pub column: usize,
}

/// The span of a mutation site or of the function containing it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Span {
    /// First position of the span.
    pub start: Position,
    /// Last position of the span.
    pub end: Position,
}

/// The function the tool attributed a mutation to.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Function {
    /// The tool's display name, for example `BuildGraph::insert_edge`.
    pub name: String,
    /// The function's own span.
    pub span: Span,
}

/// One mutation the pinned tool enumerated.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mutant {
    /// Repository-relative path, as the tool printed it.
    pub file: String,
    /// The function containing the site, when the tool attributed one.
    ///
    /// Mutations in a constant or static initializer carry no function.
    pub function: Option<Function>,
    /// The mutation site's span.
    pub span: Span,
    /// The replacement the tool would apply, empty for a deletion.
    pub replacement: String,
}

/// The coordinates that identify one mutation between two inventories.
///
/// The replacement distinguishes several mutations at one site. The function
/// is deliberately absent: the same site has the same function in both runs,
/// and a key that also named it would report a rename as two different
/// mutations, which is not a selection change.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Key {
    /// Repository-relative file.
    pub file: String,
    /// Start line of the site.
    pub line: usize,
    /// Start column of the site.
    pub column: usize,
    /// End line of the site.
    pub end_line: usize,
    /// End column of the site.
    pub end_column: usize,
    /// Replacement text; empty for a deletion, such as removing a unary `!`.
    pub replacement: String,
}

impl Mutant {
    /// The key that identifies this mutation across inventories.
    #[must_use]
    pub fn key(&self) -> Key {
        Key {
            file: self.file.clone(),
            line: self.span.start.line,
            column: self.span.start.column,
            end_line: self.span.end.line,
            end_column: self.span.end.column,
            replacement: self.replacement.clone(),
        }
    }

    /// A short file:line:column description for a failure message.
    #[must_use]
    pub fn coordinate(&self) -> String {
        format!(
            "{}:{}:{}",
            self.file, self.span.start.line, self.span.start.column
        )
    }

    /// The last path segment of the containing function's display name.
    ///
    /// The tool writes free functions as `name` and methods as
    /// `<impl Trait for Type>::name`, so the final `::` segment is the item's
    /// identifier in both forms.
    #[must_use]
    pub fn function_identifier(&self) -> Option<&str> {
        self.function
            .as_ref()
            .and_then(|function| function.name.rsplit("::").next())
    }
}

/// Enumerate the whole corpus with `cargo mutants --list --json`.
///
/// # Errors
///
/// Returns an error when the tool cannot be run, exceeds `deadline`, writes
/// more than [`STREAM_LIMIT`] to either stream, exits unsuccessfully, or emits
/// malformed JSON.
pub fn observe(root: &Path, selection_args: &[String], deadline: Duration) -> Result<Vec<Mutant>> {
    let mut command = Command::new("cargo");
    command
        .args(["mutants", "--list", "--json"])
        .args(selection_args)
        .current_dir(root);
    let output = inventory::run_probe(command, root, deadline, STREAM_LIMIT)?;
    parse(&output, root)
}

/// Enumerate the tool's own source-file corpus with `--list-files`.
///
/// Using the tool's list, rather than a glob over the repository, keeps the
/// counterfactual tree's subject matter defined by the same oracle as the
/// inventory it is compared with.
///
/// # Errors
///
/// As [`observe`], plus an error when the tool reports no files at all, which
/// would make every later assertion vacuous.
pub fn observe_files(
    root: &Path,
    selection_args: &[String],
    deadline: Duration,
) -> Result<Vec<String>> {
    let mut command = Command::new("cargo");
    command
        .args(["mutants", "--list-files"])
        .args(selection_args)
        .current_dir(root);
    let output = inventory::run_probe(command, root, deadline, STREAM_LIMIT)?;
    let text = String::from_utf8(output).context("cargo-mutants emitted non-UTF-8 file paths")?;
    let files: Vec<String> = text
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(str::to_owned)
        .collect();
    ensure!(
        !files.is_empty(),
        "cargo-mutants enumerated no source files in {}, so there is nothing to \
         compare",
        root.display()
    );
    Ok(files)
}

/// Parse the tool's JSON array into records.
///
/// # Errors
///
/// Returns an error when the bytes are not a JSON array of the documented
/// records, or when a record's span is inverted. Malformed output is an
/// observation failure, never evidence about exclusions.
pub fn parse(json: &[u8], root: &Path) -> Result<Vec<Mutant>> {
    let raw: Vec<Raw> = serde_json::from_slice(json).with_context(|| {
        format!(
            "cargo-mutants did not emit a JSON array of mutants in {}",
            root.display()
        )
    })?;
    raw.into_iter()
        .map(Raw::into_mutant)
        .collect::<Result<Vec<_>>>()
}

/// The tool's JSON record, narrowed to the fields the check reads.
#[derive(Debug, Deserialize)]
struct Raw {
    /// Repository-relative file path.
    file: String,
    /// Containing function, absent for a constant initializer.
    function: Option<RawFunction>,
    /// Replacement text; empty for a deletion.
    replacement: String,
    /// Mutation-site span.
    span: RawSpan,
}

/// The tool's function record.
#[derive(Debug, Deserialize)]
struct RawFunction {
    /// Display name.
    function_name: String,
    /// Function span.
    span: RawSpan,
}

/// The tool's span record.
#[derive(Debug, Deserialize)]
struct RawSpan {
    /// First position.
    start: RawPosition,
    /// Last position.
    end: RawPosition,
}

/// The tool's position record.
#[derive(Debug, Deserialize)]
struct RawPosition {
    /// One-based line.
    line: usize,
    /// One-based column.
    column: usize,
}

impl Raw {
    /// Validate one record and convert it to the check's representation.
    fn into_mutant(self) -> Result<Mutant> {
        let file = self.file.replace('\\', "/");
        ensure!(
            !file.is_empty() && Utf8Path::new(&file).extension() == Some("rs"),
            "a mutation record names {:?}, which is not a Rust source file",
            file
        );
        // An empty replacement is not malformed: cargo-mutants emits one for a
        // deletion, such as removing a unary `!`. The key still distinguishes
        // that mutation from any replacement at the same span.
        let span = convert_span(self.span)?;
        let function = self
            .function
            .map(|function| -> Result<Function> {
                Ok(Function {
                    name: function.function_name,
                    span: convert_span(function.span)?,
                })
            })
            .transpose()?;
        Ok(Mutant {
            file,
            function,
            span,
            replacement: self.replacement,
        })
    }
}

/// Convert a raw span, rejecting an inverted one.
fn convert_span(raw: RawSpan) -> Result<Span> {
    let start = Position {
        line: raw.start.line,
        column: raw.start.column,
    };
    let end = Position {
        line: raw.end.line,
        column: raw.end.column,
    };
    ensure!(
        start.line >= 1 && start.column >= 1,
        "a mutation record has a zero position: {start:?}"
    );
    ensure!(
        end >= start,
        "a mutation record has the inverted span {start:?}..{end:?}"
    );
    Ok(Span { start, end })
}

#[cfg(test)]
mod tests;
