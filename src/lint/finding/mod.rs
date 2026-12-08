//! Lint findings and their neutral presentation data.
//!
//! A finding is the linter's own record: rule, severity, message, and where it
//! applies. Runner adapters project findings onto their chosen output format,
//! keeping the lint domain independent from diagnostic frameworks.

use std::cmp::Ordering;

use super::document::Span;
use super::rule::RuleMeta;
use super::severity::Severity;

/// Where a finding applies within the manifest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Location {
    /// A byte range in the manifest source.
    Span(Span),
    /// A manifest-wide notice anchored at a byte range.
    ///
    /// The span is a reporting and ordering anchor, not a declaration: a
    /// node-scoped suppression must not silence the finding.
    Global(Span),
    /// A manifest identifier, used when no span could be resolved.
    Symbol(String),
}

/// One reported problem.
#[derive(Debug, Clone)]
pub struct Finding {
    /// The rule that reported it.
    pub meta: &'static RuleMeta,
    /// The severity policy resolved for that rule.
    pub severity: Severity,
    /// What is wrong, phrased for the manifest author.
    pub message: String,
    /// Where it applies.
    pub location: Location,
}

impl Finding {
    /// Build a finding at an already-resolved location.
    ///
    /// The public constructors differ only in how they describe where the
    /// finding applies, so they share the field initialization and each is
    /// left saying only which [`Location`] it builds.
    fn new(
        meta: &'static RuleMeta,
        severity: Severity,
        message: impl Into<String>,
        location: Location,
    ) -> Self {
        Self {
            meta,
            severity,
            message: message.into(),
            location,
        }
    }

    /// Build a finding anchored at a source span.
    #[must_use]
    pub fn spanned(
        meta: &'static RuleMeta,
        severity: Severity,
        message: impl Into<String>,
        span: Span,
    ) -> Self {
        Self::new(meta, severity, message, Location::Span(span))
    }

    /// Build a finding that names an identifier instead of a span.
    #[must_use]
    pub fn detached(
        meta: &'static RuleMeta,
        severity: Severity,
        message: impl Into<String>,
        symbol: impl Into<String>,
    ) -> Self {
        Self::new(meta, severity, message, Location::Symbol(symbol.into()))
    }

    /// Build a manifest-wide finding anchored at `span`.
    ///
    /// A node-scoped suppression directive does not reach a global finding;
    /// only the file-scoped `netsuke-lint-file` directive can silence it.
    #[must_use]
    pub fn global(
        meta: &'static RuleMeta,
        severity: Severity,
        message: impl Into<String>,
        span: Span,
    ) -> Self {
        Self::new(meta, severity, message, Location::Global(span))
    }

    /// Report whether this finding applies to the whole manifest.
    #[must_use]
    pub const fn is_global(&self) -> bool {
        matches!(&self.location, Location::Global(_))
    }

    /// Report the span this finding is anchored at, when it has one.
    #[must_use]
    pub const fn span(&self) -> Option<Span> {
        match &self.location {
            Location::Span(span) | Location::Global(span) => Some(*span),
            Location::Symbol(_) => None,
        }
    }

    /// Order findings deterministically for output.
    ///
    /// A global finding comes first so a manifest-wide notice survives a
    /// bounded report even when another finding shares its anchor. Spanned
    /// findings then sort by position so a reader walks the manifest top to
    /// bottom, and detached findings follow, ordered by the identifier they
    /// name. Rule name and message break remaining ties, so two runs over the
    /// same manifest emit findings in the same order regardless of the hash
    /// iteration order inside the build graph.
    #[must_use]
    pub const fn sort_key(&self) -> (usize, usize, &str, &str, &str) {
        let (rank, offset, symbol) = match &self.location {
            Location::Global(span) => (0, span.start, ""),
            Location::Span(span) => (1, span.start, ""),
            Location::Symbol(symbol) => (2, 0, symbol.as_str()),
        };
        (rank, offset, symbol, self.meta.name, self.message.as_str())
    }

    /// Compare two findings by their output order.
    #[must_use]
    pub fn compare(&self, other: &Self) -> Ordering {
        self.sort_key().cmp(&other.sort_key())
    }

    /// Render the message a reader sees, naming the identifier when the
    /// finding has no span to point at.
    #[must_use]
    pub fn display_message(&self) -> String {
        match &self.location {
            Location::Span(_) | Location::Global(_) => self.message.clone(),
            Location::Symbol(symbol) => format!("{symbol}: {}", self.message),
        }
    }
}

#[cfg(test)]
mod tests;
