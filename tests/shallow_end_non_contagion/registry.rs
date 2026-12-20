//! Parse the schema registry's admission status for the registration contract.
//!
//! The schema registry in `docs/netsuke-design.md` is the source of truth for
//! which features are admitted. Parsing it here — rather than hard-coding the
//! list — is what makes the registration rule live: adding an `admitted` row
//! without a catalogue case fails the contract, and the parse must therefore see
//! the real table, not a copy.
//!
//! Scope and reuse policy: local to the non-contagion test crate. It reads the
//! registry between its markers and reports each row's identifier and status; it
//! never edits the registry.

use anyhow::{Context, Result, ensure};
use std::collections::BTreeMap;

/// The marker that opens the schema registry table.
const START_MARKER: &str = "<!-- schema-registry:start -->";

/// The marker that closes the schema registry table.
const END_MARKER: &str = "<!-- schema-registry:end -->";

/// One registry row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegistryRow {
    /// The feature identifier in the row's first column, with backticks removed.
    pub feature_id: String,
    /// The status cell, lower-cased, such as `released` or `reserved`.
    pub status: String,
}

/// Parse the registry table out of `design_document`, keyed by feature id.
///
/// # Errors
///
/// Returns an error when the markers are absent or out of order, the header or a
/// row is malformed, or a duplicate identifier appears. Those are structural
/// failures of the source of truth, not skipping conditions.
pub fn parse_registry(design_document: &str) -> Result<BTreeMap<String, RegistryRow>> {
    let start = design_document
        .find(START_MARKER)
        .context("the design document should carry the schema-registry start marker")?;
    let end = design_document
        .find(END_MARKER)
        .context("the design document should carry the schema-registry end marker")?;
    ensure!(
        start < end,
        "the schema-registry start marker should precede its end marker"
    );
    let table = design_document
        .get(start + START_MARKER.len()..end)
        .context("the registry markers should delimit a table slice")?;
    let columns = ColumnLayout::parse(table)?;
    let mut rows = BTreeMap::new();
    for line in table.lines() {
        let Some(row) = columns.parse_row(line)? else {
            continue;
        };
        ensure!(
            rows.insert(row.feature_id.clone(), row.clone()).is_none(),
            "the schema registry should not repeat the feature {}",
            row.feature_id
        );
    }
    ensure!(
        !rows.is_empty(),
        "the schema registry should hold at least one row"
    );
    Ok(rows)
}

/// The column indices the registry table's header declares.
///
/// Reading the status by its header name, rather than by a fixed position from
/// the end, is what keeps the parse correct if a column is inserted: the header
/// is the source of truth for which cell means what.
struct ColumnLayout {
    /// Index of the `Feature identifier` column.
    feature: usize,
    /// Index of the `Status` column.
    status: usize,
}

impl ColumnLayout {
    /// Read the layout from the table's header row.
    fn parse(table: &str) -> Result<Self> {
        let header = table
            .lines()
            .map(str::trim)
            .find(|line| line.starts_with('|') && line.contains("Feature identifier"))
            .context("the schema registry should have a header row")?;
        let cells = cells_of(header);
        let feature = header_index(&cells, "Feature identifier")?;
        let status = header_index(&cells, "Status")?;
        Ok(Self { feature, status })
    }

    /// Parse one table row, returning `None` for the header and separator rows.
    fn parse_row(&self, line: &str) -> Result<Option<RegistryRow>> {
        let trimmed = line.trim();
        if !trimmed.starts_with('|') {
            return Ok(None);
        }
        let cells = cells_of(trimmed);
        if cells.iter().all(is_separator) || cells.contains(&"Feature identifier") {
            return Ok(None);
        }
        let feature_id = cells
            .get(self.feature)
            .map(|cell| cell.trim_matches('`').to_owned())
            .filter(|cell| !cell.is_empty())
            .with_context(|| format!("a registry row should name a feature, got {line:?}"))?;
        let status = cells
            .get(self.status)
            .map(|cell| cell.to_lowercase())
            .filter(|status| !status.is_empty())
            .with_context(|| format!("a registry row should carry a status, got {line:?}"))?;
        Ok(Some(RegistryRow { feature_id, status }))
    }
}

/// Split one markdown table line into its trimmed cells.
fn cells_of(line: &str) -> Vec<&str> {
    line.trim()
        .trim_matches('|')
        .split('|')
        .map(str::trim)
        .collect()
}

/// Return the index of the column whose header cell is `name`.
fn header_index(cells: &[&str], name: &str) -> Result<usize> {
    cells
        .iter()
        .position(|cell| *cell == name)
        .with_context(|| format!("the schema registry header should declare a {name} column"))
}

/// Report whether a cell is a markdown table separator segment.
fn is_separator(cell: &&str) -> bool {
    !cell.is_empty() && cell.chars().all(|c| c == '-' || c == ':')
}

/// Return the features the registry marks `admitted` or `released`.
///
/// # Errors
///
/// Propagates the structural failures [`parse_registry`] reports.
pub fn admitted_features(design_document: &str) -> Result<Vec<String>> {
    let rows = parse_registry(design_document)?;
    Ok(rows
        .into_values()
        .filter(|row| matches!(row.status.as_str(), "admitted" | "released"))
        .map(|row| row.feature_id)
        .collect())
}
