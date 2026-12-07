//! The typed ledger: one row per corpus manifest, stating what happens and
//! what must.
//!
//! A row records two things and keeps them apart. `observed` is what lowering
//! does today, so that a refactor which changes it is noticed. `intent` says
//! what phases 26 and 27 must do with that observed outcome, and one of three
//! things:
//!
//! - [`Intent::Preserve`] — the observed outcome is the contract.
//! - [`Intent::Replace`] — a named roadmap task must change it to a stated
//!   outcome. These rows are what 26.2.2 retires.
//! - [`Intent::Hold`] — phases 26 and 27 must not change it, it is not
//!   endorsed, and a named issue decides it.
//!
//! The row identifiers and their policies come from
//! [ADR-0089](adrs/adr-0089-select-one-rule-and-reject-delegation-during-lowering.md).

use std::fmt;

/// A `POL-` policy heading of ADR-0089.
///
/// One variant per heading, with no wildcard in the conversion from a
/// heading's identifier, so a policy added to the ADR without a variant fails
/// to compile here.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Policy {
    /// `POL-SELECTION`: an entry selects exactly one rule.
    Selection,
    /// `POL-DELEGATION`: a selected delegating rule is a typed error.
    Delegation,
    /// `POL-UNSELECTED`: an unselected rule is not lowered.
    Unselected,
    /// `POL-RULE-PRECEDENCE`: the last declaration of a name is the rule.
    RulePrecedence,
    /// `POL-OUTPUTS`: an output belongs to one entry.
    Outputs,
    /// `POL-ERROR-ORDER`: lowering reports the first failure in visit order.
    ErrorOrder,
    /// `POL-CYCLES`: a prerequisite cycle is a closed path.
    Cycles,
    /// `POL-NON-RULE-REFERENCES`: an unresolvable dependency is an external
    /// file.
    NonRuleReferences,
    /// `POL-DEPENDENCY-ONLY`: an entry with no recipe aggregates its deps.
    DependencyOnly,
    /// `POL-RECIPE-FORMS`: at most one of `command`, `script`, and `rule`.
    RecipeForms,
}

impl Policy {
    /// Every policy, in ADR heading order.
    ///
    /// A `const` rather than a collect from the ADR, because the contract test
    /// compares the two sets and a derived list could not disagree.
    pub const ALL: [Self; 10] = [
        Self::Selection,
        Self::Delegation,
        Self::Unselected,
        Self::RulePrecedence,
        Self::Outputs,
        Self::ErrorOrder,
        Self::Cycles,
        Self::NonRuleReferences,
        Self::DependencyOnly,
        Self::RecipeForms,
    ];

    /// The stable `POL-` identifier this policy is cited by.
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::Selection => "POL-SELECTION",
            Self::Delegation => "POL-DELEGATION",
            Self::Unselected => "POL-UNSELECTED",
            Self::RulePrecedence => "POL-RULE-PRECEDENCE",
            Self::Outputs => "POL-OUTPUTS",
            Self::ErrorOrder => "POL-ERROR-ORDER",
            Self::Cycles => "POL-CYCLES",
            Self::NonRuleReferences => "POL-NON-RULE-REFERENCES",
            Self::DependencyOnly => "POL-DEPENDENCY-ONLY",
            Self::RecipeForms => "POL-RECIPE-FORMS",
        }
    }

    /// Resolve a `POL-` identifier to its policy, or `None` if unknown.
    ///
    /// The comparison is exact: a heading whose first token differs only in
    /// case or punctuation does not match.
    #[must_use]
    pub fn from_id(identifier: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|policy| policy.id() == identifier)
    }
}

impl fmt::Display for Policy {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.id())
    }
}

/// The corpus family a row belongs to, named by its directory.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Family {
    /// `sel/`: which rule an entry selects.
    Selection,
    /// `miss/`: selectors that name no declared rule.
    Missing,
    /// `del/`: rules whose own recipe delegates.
    Delegation,
    /// `cyc/`: prerequisite cycles.
    Cycle,
    /// `dup/`: duplicate outputs and duplicate rule names.
    Duplicate,
    /// `dep/`: dependency-only entries.
    DependencyOnly,
    /// `var/`: command, script, and selector forms.
    Variant,
}

impl Family {
    /// Every family, in the order the corpus directories sort.
    pub const ALL: [Self; 7] = [
        Self::Selection,
        Self::Missing,
        Self::Delegation,
        Self::Cycle,
        Self::Duplicate,
        Self::DependencyOnly,
        Self::Variant,
    ];

    /// The corpus directory that holds this family's manifests.
    #[must_use]
    pub const fn directory(self) -> &'static str {
        match self {
            Self::Selection => "sel",
            Self::Missing => "miss",
            Self::Delegation => "del",
            Self::Cycle => "cyc",
            Self::Duplicate => "dup",
            Self::DependencyOnly => "dep",
            Self::Variant => "var",
        }
    }
}

impl fmt::Display for Family {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.directory())
    }
}

/// A task identifier and the roadmap file that must contain it, unchecked.
///
/// The contract `open_intents_have_open_owners` reads the roadmap and requires
/// the task to exist and still be unchecked, so a `Replace` or `Hold` row
/// cannot quietly outlive the work that owes it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RoadmapTask {
    /// The task number as it appears in the roadmap, such as `26.2.2`.
    pub id: &'static str,
    /// The roadmap file, relative to the repository root.
    pub roadmap: &'static str,
}

/// The roadmap file that owns the phase 26 tasks a `Replace` row names.
pub const HARDENING_ROADMAP: &str = "docs/roadmap-hexagonal-hardening.md";

/// The last roadmap task of phase 26, which every `Hold` names as its review.
///
/// Ticking it means the phase is over, and a `Hold` that no issue has resolved
/// by then is a decision the phase forgot, so the contract fails.
pub const HOLD_REVIEW_TASK: RoadmapTask = RoadmapTask {
    id: "26.3.2",
    roadmap: HARDENING_ROADMAP,
};

/// Why a manifest failed to load, before any lowering runs.
///
/// Loading rejects a whole manifest for a small, closed set of causes, so this
/// is a closed set too. The variants name the schema rule that failed, not its
/// rendered text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoadRejection {
    /// A rule has no recipe, or an entry with no recipe has blank `deps`.
    MissingRecipe,
    /// An entry supplies more than one of `command`, `script`, and `rule`.
    MutuallyExclusive,
    /// `command_isolation` was given without a command list, or `isolated` was
    /// given a scalar command.
    IsolationNeedsCommandList,
}

/// Why a manifest failed to lower, after it loaded.
///
/// `RuleDelegationUnsupported` is the variant ADR-0089 specifies and
/// [roadmap task 26.2.2](HARDENING_ROADMAP) implements. It appears here as a
/// test-side model so a `Replace` row can state its replacement outcome before
/// the production variant exists.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LowerRejection {
    /// The selector named a rule no declaration provides.
    RuleNotFound {
        /// The first output of the entry that selected it.
        target: String,
        /// The name that was not declared.
        rule: String,
    },
    /// The selector named no rule at all.
    EmptyRule {
        /// The first output of the entry that selected nothing.
        target: String,
    },
    /// The selector named two or more rules.
    MultipleRules {
        /// The first output of the entry that selected several.
        target: String,
        /// The sorted names the selector supplied.
        rules: Vec<String>,
    },
    /// An output is produced by more than one entry, or twice by one entry.
    DuplicateOutput(Vec<String>),
    /// A closed prerequisite cycle, starting at its smallest member.
    CircularDependency(Vec<String>),
    /// The selected rule's own recipe delegates to another rule.
    RuleDelegationUnsupported {
        /// The first output of the entry that selected the delegating rule.
        target: String,
        /// The selected delegating rule's name.
        rule: String,
    },
}

/// What the graph holds after a successful lowering, as the ledger records it.
///
/// `edges` are in insertion order and `defaults` in declaration order, so the
/// comparison against a graph is exact rather than set-like.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lowered {
    /// One entry per build edge.
    pub edges: Vec<crate::observation::EdgeFact>,
    /// The manifest `defaults`, lowered to output paths.
    pub defaults: Vec<String>,
}

/// What lowering does with one manifest, today.
///
/// The distinction between `BackendRejectsDelegation` and `Emitted` is what
/// `L-NEVER-BUILT` rests on: lowering succeeds for both, but only `Emitted`
/// reaches Ninja text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Observed {
    /// Loading rejected the manifest before lowering ran.
    LoadRejected(LoadRejection),
    /// Lowering rejected the manifest with a typed error.
    LowerRejected(LowerRejection),
    /// Lowering succeeded, and emission rejects the graph because an action
    /// recipe is an unresolved rule reference.
    BackendRejectsDelegation(Lowered),
    /// Lowering and emission both succeeded.
    Emitted(Lowered),
}

impl Observed {
    /// A short label naming the variant, used in test diagnostics.
    #[must_use]
    pub const fn class(&self) -> &'static str {
        match self {
            Self::LoadRejected(_) => "load rejected",
            Self::LowerRejected(_) => "lowering rejected",
            Self::BackendRejectsDelegation(_) => "backend rejects delegation",
            Self::Emitted(_) => "emitted",
        }
    }
}

/// What phases 26 and 27 must do with a row's observed outcome.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Intent {
    /// The observed outcome is the contract; it must not change.
    Preserve(Policy),
    /// Phases 26 and 27 must not change it, it is not endorsed, and a named
    /// issue decides it.
    Hold {
        /// The policy the held outcome sits under.
        policy: Policy,
        /// The GitHub issue that owns the decision.
        issue: u32,
        /// What the issue must decide before the row may change.
        until: &'static str,
        /// The roadmap task whose completion forces the review.
        review: RoadmapTask,
    },
    /// A named roadmap task must change the observed outcome to `by`.
    Replace {
        /// The policy the replacement implements.
        policy: Policy,
        /// The outcome the owning task must produce.
        by: Observed,
        /// The roadmap task that owns the change, unchecked until it lands.
        owner: RoadmapTask,
    },
}

impl Intent {
    /// The policy this row is filed under.
    #[must_use]
    pub const fn policy(&self) -> Policy {
        match self {
            Self::Preserve(policy) | Self::Replace { policy, .. } | Self::Hold { policy, .. } => {
                *policy
            }
        }
    }

    /// A short label naming the variant, used in test diagnostics.
    #[must_use]
    pub const fn class(&self) -> &'static str {
        match self {
            Self::Preserve(_) => "preserve",
            Self::Replace { .. } => "replace",
            Self::Hold { .. } => "hold",
        }
    }
}

/// One corpus manifest, its observed outcome, and its intent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    /// The row identifier, which is the manifest path under the corpus root
    /// without its `.yml` extension, such as `del/one_hop`.
    pub id: &'static str,
    /// The corpus family, which must match the identifier's directory.
    pub family: Family,
    /// What lowering does with the manifest today.
    pub observed: Observed,
    /// What phases 26 and 27 must do with it.
    pub intent: Intent,
}

impl Row {
    /// The corpus path this row's manifest lives at.
    #[must_use]
    pub fn manifest_path(&self) -> String {
        format!("tests/data/recipe_characterization/{}.yml", self.id)
    }
}
