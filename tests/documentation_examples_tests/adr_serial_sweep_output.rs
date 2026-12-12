//! Parsed views and fixture constants for the documented ADR serial sweep.
//!
//! The sweep prints grouped serial rows, collision rows, and a highest-visible
//! row. These small types keep the test's assertions in domain terms rather
//! than re-splitting tab-separated strings at every call site.

use anyhow::{Context, Result, ensure};

/// An ADR file to write into a fixture repository.
#[derive(Clone, Copy)]
pub(super) struct AdrFile<'a> {
    pub(super) filename: &'a str,
    pub(super) title: &'a str,
}

/// A serial and the ADR path that holds it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct SerialPath<'a> {
    pub(super) serial: &'a str,
    pub(super) path: &'a str,
}

/// One grouped sweep row: serial, path, and the refs that hold it.
#[derive(Clone, Copy)]
pub(super) struct GroupedRow<'a> {
    pub(super) serial: &'a str,
    pub(super) path: &'a str,
    refs: &'a str,
}

impl<'a> GroupedRow<'a> {
    /// Parse one tab-separated grouped row.
    ///
    /// # Errors
    ///
    /// Returns an error when the row does not have exactly three fields.
    pub(super) fn parse(line: &'a str) -> Result<Self> {
        let mut fields = line.split('\t');
        let serial = fields.next().context("row should name its serial")?;
        let path = fields.next().context("row should name its path")?;
        let refs = fields.next().context("row should name its holders")?;
        ensure!(
            fields.next().is_none(),
            "grouped row should have three fields: {line}"
        );
        Ok(Self { serial, path, refs })
    }

    /// Return the holder refs as a sorted list.
    pub(super) fn holders(&self) -> Vec<&'a str> {
        let mut holders: Vec<&str> = self.refs.split(' ').collect();
        holders.sort_unstable();
        holders
    }

    /// Return the serial and path this row describes.
    pub(super) const fn pair(&self) -> SerialPath<'a> {
        SerialPath {
            serial: self.serial,
            path: self.path,
        }
    }
}

/// The published sweep's standard output, viewed as structured data.
pub(super) struct SweepOutput<'a> {
    text: &'a str,
}

impl<'a> SweepOutput<'a> {
    /// View raw sweep output as a queryable document.
    pub(super) const fn new(text: &'a str) -> Self {
        Self { text }
    }

    /// Return the grouped rows in the order the sweep printed them.
    ///
    /// # Errors
    ///
    /// Propagates a malformed grouped row.
    pub(super) fn rows(&self) -> Result<Vec<GroupedRow<'a>>> {
        self.text
            .lines()
            .filter(|line| line.chars().next().is_some_and(|ch| ch.is_ascii_digit()))
            .map(GroupedRow::parse)
            .collect()
    }

    /// Return the collision rows in the order the sweep printed them.
    pub(super) fn collisions(&self) -> Vec<&'a str> {
        self.text
            .lines()
            .filter(|line| line.starts_with("collision\t"))
            .collect()
    }

    /// Return the single grouped row for `pair`.
    ///
    /// # Errors
    ///
    /// Returns an error when the row is missing, duplicated, or malformed.
    pub(super) fn row(&self, pair: SerialPath<'_>) -> Result<GroupedRow<'a>> {
        let prefix = format!("{}\t{}\t", pair.serial, pair.path);
        let mut matches = self
            .text
            .lines()
            .filter(|line| line.starts_with(prefix.as_str()));
        let line = matches.next().with_context(|| {
            format!(
                "missing grouped row for {} {} in:\n{}",
                pair.serial, pair.path, self.text
            )
        })?;
        ensure!(
            matches.next().is_none(),
            "expected one grouped row for {} {}, found duplicates",
            pair.serial,
            pair.path
        );
        GroupedRow::parse(line)
    }

    /// Return the raw sweep text.
    pub(super) const fn text(&self) -> &'a str {
        self.text
    }
}

/// The foundation ADR first added on the seed commit.
pub(super) const FOUNDATION_FILE: AdrFile<'static> = AdrFile {
    filename: "adr-0009-foundation.md",
    title: "Foundation",
};
/// The ADR shared by every fixture ref.
pub(super) const SHARED_FILE: AdrFile<'static> = AdrFile {
    filename: "adr-0085-shared.md",
    title: "Shared",
};
/// The first holder of the duplicated serial 0084.
pub(super) const ALPHA_FILE: AdrFile<'static> = AdrFile {
    filename: "adr-0084-alpha.md",
    title: "Alpha",
};
/// The second holder of the duplicated serial 0084.
pub(super) const BETA_FILE: AdrFile<'static> = AdrFile {
    filename: "adr-0084-beta.md",
    title: "Beta",
};
/// The ADR that makes the highest visible serial 0100.
pub(super) const LATER_FILE: AdrFile<'static> = AdrFile {
    filename: "adr-0100-later.md",
    title: "Later",
};
/// The first unique ADR in the no-collision fixture.
pub(super) const ONE_FILE: AdrFile<'static> = AdrFile {
    filename: "adr-0042-one.md",
    title: "One",
};
/// The second unique ADR in the no-collision fixture.
pub(super) const TWO_FILE: AdrFile<'static> = AdrFile {
    filename: "adr-0043-two.md",
    title: "Two",
};

/// The grouped row expected for the foundation ADR.
pub(super) const FOUNDATION: SerialPath<'static> = SerialPath {
    serial: "0009",
    path: "docs/adrs/adr-0009-foundation.md",
};
/// The grouped row expected for the shared ADR.
pub(super) const SHARED: SerialPath<'static> = SerialPath {
    serial: "0085",
    path: "docs/adrs/adr-0085-shared.md",
};
/// The first grouped row expected for serial 0084.
pub(super) const ALPHA: SerialPath<'static> = SerialPath {
    serial: "0084",
    path: "docs/adrs/adr-0084-alpha.md",
};
/// The second grouped row expected for serial 0084.
pub(super) const BETA: SerialPath<'static> = SerialPath {
    serial: "0084",
    path: "docs/adrs/adr-0084-beta.md",
};
/// The grouped row expected for the highest serial.
pub(super) const LATER: SerialPath<'static> = SerialPath {
    serial: "0100",
    path: "docs/adrs/adr-0100-later.md",
};
