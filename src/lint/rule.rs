//! The typed lint rule interface.
//!
//! A rule declares immutable metadata and binds to exactly one compiler stage.
//! It states what it found and where; the engine decides how loudly to say it,
//! so a rule can never contradict the policy a project configured.

use super::document::{Document, Span};
use super::finding::Finding;
use super::severity::{DefaultSeverity, Severity};
use super::suppress::Directive;
use crate::ast::NetsukeManifest;
use crate::ir::BuildGraph;

/// Declare [`Category`], its [`Category::ALL`] list, and its selector
/// spellings from one list.
///
/// Each variant, its position in `ALL`, and its spelling come from the same
/// entry, so the three cannot drift apart when a category is added.
macro_rules! define_categories {
    ($($(#[doc = $doc:literal])+ $variant:ident => $spelling:literal,)+) => {
        /// The concern a rule addresses.
        ///
        /// Category is metadata rather than part of a rule's identifier, so that
        /// recategorizing a rule cannot invalidate a configuration file or a
        /// suppression comment that named it.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub enum Category {
            $($(#[doc = $doc])+ $variant,)+
        }

        impl Category {
            /// Every category, in declaration order, which is the order the rule
            /// reference lists them.
            pub const ALL: [Self; [$(stringify!($variant)),+].len()] = [$(Self::$variant),+];

            /// Name this category using its selector spelling.
            #[must_use]
            pub const fn as_str(self) -> &'static str {
                match self {
                    $(Self::$variant => $spelling,)+
                }
            }
            /// Resolve a category from its selector spelling.
            #[must_use]
            pub fn parse(text: &str) -> Option<Self> {
                Self::ALL.into_iter().find(|entry| entry.as_str() == text)
            }
        }
    };
}

define_categories! {
    /// The manifest is likely to behave differently from what it says.
    Correctness => "correctness",
    /// The declaration defeats change detection or forces needless rebuilds.
    Caching => "caching",
    /// The construct depends on a shell or platform Netsuke does not promise.
    Portability => "portability",
    /// The recipe's result depends on something other than its declared inputs.
    Determinism => "determinism",
    /// The declaration is unnecessary, inert, or duplicated.
    Redundancy => "redundancy",
    /// The declaration is never used.
    Hygiene => "hygiene",
    /// A canonical alternative reads better or is easier to discover.
    Clarity => "clarity",
    /// A workaround for behaviour that a released version has since changed.
    Migration => "migration",
    /// The lint directives themselves are wrong or stale.
    Suppression => "suppression",
}

/// The compiler artefact a rule inspects.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Stage {
    /// The authored source, before expansion and rendering.
    Document,
    /// The expanded and rendered manifest.
    Manifest,
    /// The lowered build graph.
    Graph,
    /// The lint directives themselves, after every other stage has reported.
    Directive,
}

impl Stage {
    /// Name this stage for `--explain` output and the rule reference.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Document => "document",
            Self::Manifest => "manifest",
            Self::Graph => "graph",
            Self::Directive => "directive",
        }
    }
}

/// Immutable description of one lint rule.
///
/// The summary, rationale, and remediation live here for the prototype period
/// so that the emitted diagnostic, the `--explain` output, and the rule
/// reference document cannot drift apart while the rule set is still settling.
/// Roadmap task 31.2.1 moves that prose into the localization catalogues, keyed
/// by [`RuleMeta::name`], and keeps this text as the source-locale fallback. The
/// identifiers never move: a name, a category, a severity, and a code are
/// values a user types and a machine matches. See
/// `docs/adrs/adr-0056-manifest-linting-under-netsuke-check.md`.
#[derive(Debug, Clone, Copy)]
pub struct RuleMeta {
    /// Stable kebab-case identifier, unique across every stage.
    pub name: &'static str,
    /// The concern the rule addresses.
    pub category: Category,
    /// The compiler artefact the rule inspects.
    pub stage: Stage,
    /// The severity the rule reports at unless policy overrides it.
    pub default_severity: DefaultSeverity,
    /// One-line description of what the rule detects.
    pub summary: &'static str,
    /// Why the detected construct is a problem.
    pub rationale: &'static str,
    /// The canonical alternative, stated as an instruction.
    pub remediation: &'static str,
}

impl RuleMeta {
    /// Build the stable diagnostic code for this rule.
    #[must_use]
    pub fn code(&self) -> String {
        format!("netsuke::lint::{}", self.name.replace('-', "_"))
    }
}

/// A rule that inspects the authored source.
pub trait DocumentRule: Sync {
    /// Describe the rule.
    fn meta(&self) -> &'static RuleMeta;
    /// Inspect `doc` and report findings.
    fn check(&self, doc: &Document, sink: &mut FindingSink<'_>);
}

/// A rule that inspects the expanded and rendered manifest.
pub trait ManifestRule: Sync {
    /// Describe the rule.
    fn meta(&self) -> &'static RuleMeta;
    /// Inspect `ctx` and report findings.
    fn check(&self, ctx: &ManifestContext<'_>, sink: &mut FindingSink<'_>);

    /// Run the rule and report adapter-facing telemetry, if it has any.
    ///
    /// The engine drives manifest rules through this method for the same
    /// reason it drives graph rules through
    /// [`GraphRule::check_reporting`]: a rule can hand structured facts to the
    /// telemetry boundary without emitting tracing or metrics itself. The
    /// default runs [`check`](Self::check) and reports nothing.
    fn check_reporting(
        &self,
        ctx: &ManifestContext<'_>,
        sink: &mut FindingSink<'_>,
    ) -> Option<RuleReport> {
        self.check(ctx, sink);
        None
    }
}

/// A rule that inspects the lowered build graph.
pub trait GraphRule: Sync {
    /// Describe the rule.
    fn meta(&self) -> &'static RuleMeta;
    /// Inspect `ctx` and report findings.
    fn check(&self, ctx: &GraphContext<'_>, sink: &mut FindingSink<'_>);

    /// Run the rule and report adapter-facing telemetry, if it has any.
    ///
    /// The engine drives rules through this method so a rule can hand
    /// structured facts to the telemetry boundary without emitting tracing or
    /// metrics itself. The default runs [`check`](Self::check) and reports
    /// nothing, which suits every rule without a telemetry adapter.
    fn check_reporting(
        &self,
        ctx: &GraphContext<'_>,
        sink: &mut FindingSink<'_>,
    ) -> Option<RuleReport> {
        self.check(ctx, sink);
        None
    }
}

/// Structured facts a graph rule hands to the telemetry adapter.
///
/// A report is produced by [`GraphRule::check_reporting`] and consumed by the
/// engine's adapter; the rule never interprets it as output.
#[derive(Debug, Clone, Copy)]
pub enum RuleReport {
    /// The rule stopped at its cumulative scan budget.
    ScanIncomplete(ScanOutcome),
    /// A manifest-stage classification stopped at its work budget.
    ClassificationIncomplete(ClassificationOutcome),
}

/// What one directory-rule classification pass did, reported for telemetry.
#[derive(Debug, Clone, Copy)]
pub struct ClassificationOutcome {
    /// The total work the pass was allowed.
    pub budget: usize,
    /// The number of indexed rules.
    pub rules: usize,
    /// The number of rules classified before the pass stopped.
    pub classified: usize,
    /// The stage that stopped the pass: `"scan"` or `"propagate"`.
    pub stage: &'static str,
}

/// What one scan pass did, reported for telemetry.
#[derive(Debug, Clone, Copy)]
pub struct ScanOutcome {
    /// The configured cumulative work limit.
    pub limit: usize,
    /// The work admitted before the refusal.
    pub charged_bytes: usize,
    /// The number of targets the rule visited.
    pub targets_visited: usize,
    /// Whether the budget refused further work.
    pub incomplete: bool,
}

/// What a manifest-stage rule may inspect.
pub struct ManifestContext<'a> {
    /// The expanded and rendered manifest.
    pub manifest: &'a NetsukeManifest,
    /// The authored source, for span resolution.
    pub document: &'a Document,
}

/// A rule that inspects the lint directives themselves.
pub trait DirectiveRule: Sync {
    /// Describe the rule.
    fn meta(&self) -> &'static RuleMeta;

    /// Report whether this rule reads the per-directive usage counts.
    ///
    /// The directive stage runs in two passes so that a rule reading the
    /// counts sees the findings the other directive rules produced. Without
    /// that ordering a directive silencing another directive's finding would
    /// be counted as having silenced nothing.
    fn consumes_usage(&self) -> bool {
        false
    }

    /// Inspect `ctx` and report findings.
    fn check(&self, ctx: &DirectiveContext<'_>, sink: &mut FindingSink<'_>);
}

/// What a graph-stage rule may inspect.
pub struct GraphContext<'a> {
    /// The lowered build graph.
    pub graph: &'a BuildGraph,
    /// The expanded manifest the graph was lowered from.
    pub manifest: &'a NetsukeManifest,
    /// The authored source, for span resolution.
    pub document: &'a Document,
}

/// What a directive-stage rule may inspect.
///
/// The usage counts are taken before suppression is applied, so a directive
/// that silenced a finding counts as used even though that finding never
/// reaches the output.
pub struct DirectiveContext<'a> {
    /// Every directive found in the manifest, in source order.
    pub directives: &'a [Directive],
    /// How many stage findings each directive silenced, by directive index.
    pub usage: &'a [usize],
    /// The authored source, for span context.
    pub document: &'a Document,
}

/// Collects findings on behalf of exactly one rule.
///
/// Binding the sink to a rule for the duration of its `check` call is what
/// prevents a rule from attributing a finding to another rule, and is why a
/// rule never names a severity: the engine stamps the resolved policy value.
pub struct FindingSink<'a> {
    /// The rule currently running.
    meta: &'static RuleMeta,
    /// The severity policy resolved for that rule.
    severity: Severity,
    /// Where accepted findings accumulate.
    findings: &'a mut Vec<Finding>,
}

impl<'a> FindingSink<'a> {
    /// Bind a sink to `meta` at the policy-resolved `severity`.
    pub const fn new(
        meta: &'static RuleMeta,
        severity: Severity,
        findings: &'a mut Vec<Finding>,
    ) -> Self {
        Self {
            meta,
            severity,
            findings,
        }
    }

    /// Describe the running rule, for messages that quote their own metadata.
    #[must_use]
    pub const fn meta(&self) -> &'static RuleMeta {
        self.meta
    }

    /// Report a finding anchored at `span`.
    pub fn at(&mut self, span: Span, message: impl Into<String>) {
        self.findings
            .push(Finding::spanned(self.meta, self.severity, message, span));
    }

    /// Report a manifest-wide finding anchored at `span`.
    ///
    /// The anchor orders the finding in the output; a node-scoped suppression
    /// directive does not silence it.
    pub fn at_global(&mut self, span: Span, message: impl Into<String>) {
        self.findings
            .push(Finding::global(self.meta, self.severity, message, span));
    }

    /// Report a finding that could not be resolved to a source span.
    ///
    /// `location` names the target, action, or rule the finding concerns, so
    /// the reader can still find it without a line number.
    pub fn detached(&mut self, location: impl Into<String>, message: impl Into<String>) {
        self.findings.push(Finding::detached(
            self.meta,
            self.severity,
            message,
            location,
        ));
    }

    /// Report a finding at `span` when one is known, and detached otherwise.
    pub fn at_or_detached(
        &mut self,
        span: Option<Span>,
        location: impl Into<String>,
        message: impl Into<String>,
    ) {
        match span {
            Some(found) => self.at(found, message),
            None => self.detached(location, message),
        }
    }
}

#[cfg(test)]
mod tests {
    //! Tests for the rule metadata vocabulary.

    use super::Category;

    /// Every category round-trips through its selector spelling.
    ///
    /// The spelling is what a user writes in `--rule <category>=<severity>`,
    /// so a category that does not parse back is unreachable from the command
    /// line even though it is registered.
    #[test]
    fn categories_round_trip_through_their_selector() {
        for category in Category::ALL {
            assert_eq!(
                Category::parse(category.as_str()),
                Some(category),
                "`{}` does not parse back",
                category.as_str()
            );
        }
    }

    /// No two categories share a selector spelling.
    #[test]
    fn category_selectors_are_distinct() {
        let mut spellings: Vec<&str> = Category::ALL.iter().map(|entry| entry.as_str()).collect();
        let total = spellings.len();
        spellings.sort_unstable();
        spellings.dedup();
        assert_eq!(spellings.len(), total, "two categories share a spelling");
    }

    /// `Category::ALL` must list every variant.
    ///
    /// The match is the witness: adding a variant fails to compile here until
    /// it is also added to `ALL`, which the selector tests iterate.
    #[test]
    fn all_lists_every_variant() {
        for category in Category::ALL {
            // Exhaustive by construction; a new variant breaks this arm list.
            let named = match category {
                Category::Correctness => "correctness",
                Category::Caching => "caching",
                Category::Portability => "portability",
                Category::Determinism => "determinism",
                Category::Redundancy => "redundancy",
                Category::Hygiene => "hygiene",
                Category::Clarity => "clarity",
                Category::Migration => "migration",
                Category::Suppression => "suppression",
            };
            assert_eq!(category.as_str(), named);
        }
        assert_eq!(Category::ALL.len(), 9, "ALL should list every variant");
    }

    /// `Category::ALL` lists the variants in declaration order.
    ///
    /// The derived `Ord` follows declaration order and the registry sorts the
    /// catalogue by it, so `ALL` must agree or the rule reference and
    /// `--explain` would list categories in two different orders.
    #[test]
    fn all_follows_declaration_order() {
        for (ordinal, category) in Category::ALL.into_iter().enumerate() {
            assert_eq!(
                category as usize,
                ordinal,
                "`{}` is out of order",
                category.as_str()
            );
        }
    }
}
