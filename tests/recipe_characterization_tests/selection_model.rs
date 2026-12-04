//! An independent model of what lowering does to a manifest value.
//!
//! This model is written from the `ExecPlan`'s abstract specification, not from
//! `netsuke::ir`. It shares no import with the code it models: it finds the
//! winning rule by reverse linear search where production uses a map, reports
//! duplicates by pairwise comparison where production uses an index, and
//! detects cycles by repeatedly removing entries without unresolved
//! prerequisites where production uses a depth-first search. That independence
//! is the point: a model built from the implementation would agree with it by
//! construction.
//!
//! [`observed`] is what today's lowering does; [`intended`] is what
//! `POL-DELEGATION` requires. They differ exactly when a selected delegating
//! entry precedes the first failure, which is the gap roadmap task 26.2.2
//! closes.

use crate::ledger::LowerRejection;

#[path = "selection_model/cycles.rs"]
mod cycles;
#[path = "selection_model/from_ast.rs"]
mod from_ast;

/// A rule body, reduced to what selection depends on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Body {
    /// A command or script recipe. The identifier keeps distinct bodies
    /// distinct without reading the recipe itself.
    Exec(String),
    /// A recipe that delegates to one or more named rules.
    Deleg(Vec<String>),
}

/// One manifest rule, in declaration order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelRule {
    /// The rule's declared name.
    pub name: String,
    /// The rule's body.
    pub body: Body,
    /// The rule's description, which becomes the action's description.
    pub description: Option<String>,
}

/// How an entry chooses what to run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Choice {
    /// No recipe, only `deps`.
    DependencyOnly,
    /// An inline command or script.
    Inline(String),
    /// A selector naming zero or more rules.
    Names(Vec<String>),
}

/// One manifest action or target, in visit order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelEntry {
    /// The entry's outputs, in declaration order.
    pub outputs: Vec<String>,
    /// How the entry chooses what to run.
    pub choice: Choice,
    /// Every prerequisite: `sources`, `deps`, and `order_only_deps` together.
    pub prereqs: Vec<String>,
}

/// A manifest reduced to what selection depends on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelManifest {
    /// The declared rules, in declaration order.
    pub rules: Vec<ModelRule>,
    /// The actions, in declaration order.
    pub actions: Vec<ModelEntry>,
    /// The targets, in declaration order.
    pub targets: Vec<ModelEntry>,
}

/// The outcome of selecting a rule for one entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Selection {
    /// The selector named no rule.
    EmptyRule,
    /// The selector named two or more rules, sorted with duplicates retained.
    MultipleRules(Vec<String>),
    /// The selector named a rule no declaration provides.
    RuleNotFound(String),
    /// The selector named a declared rule.
    Selected {
        /// The name the selector supplied.
        name: String,
        /// The winning declaration's body.
        body: Body,
    },
}

/// The first failure lowering would report, or `None` if every entry succeeds.
///
/// The model only describes manifests that load, so a load rejection is not a
/// [`ModelError`]; it belongs to the corpus row, which records it separately.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ModelError {
    /// An output is produced twice.
    DuplicateOutput(Vec<String>),
    /// A selector names no rule, several rules, or a missing rule.
    Selection(SelectionFailure),
    /// A prerequisite cycle, as a closed path starting at its smallest member.
    Cycle(Vec<String>),
}

/// One entry's selection failure, carrying the entry's first output.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SelectionFailure {
    /// The entry's first output, or the empty string if it has none.
    pub target: String,
    /// What went wrong.
    pub selection: Selection,
}

impl SelectionFailure {
    /// Reduce the failure to the ledger's typed lowering error.
    #[must_use]
    pub fn to_lower_rejection(&self) -> LowerRejection {
        let target = self.target.clone();
        match &self.selection {
            Selection::MultipleRules(rules) => LowerRejection::MultipleRules {
                target,
                rules: rules.clone(),
            },
            Selection::RuleNotFound(name) => LowerRejection::RuleNotFound {
                target,
                rule: name.clone(),
            },
            // Unreachable: this conversion is called only on a failure, so the
            // selected case reports the empty-selector error rather than
            // inventing an outcome.
            Selection::Selected { .. } | Selection::EmptyRule => {
                LowerRejection::EmptyRule { target }
            }
        }
    }
}

impl ModelError {
    /// Reduce the error to the ledger's typed lowering error.
    ///
    /// This is exact for the model's whole error set: duplicate outputs, cycles,
    /// and each selection failure compare field for field.
    #[must_use]
    pub fn to_lower_rejection(&self) -> LowerRejection {
        match self {
            Self::DuplicateOutput(outputs) => LowerRejection::DuplicateOutput(outputs.clone()),
            Self::Cycle(path) => LowerRejection::CircularDependency(path.clone()),
            Self::Selection(failure) => failure.to_lower_rejection(),
        }
    }
}

impl ModelManifest {
    /// Every entry, actions before targets.
    pub(crate) fn entries(&self) -> impl Iterator<Item = &ModelEntry> {
        self.actions.iter().chain(&self.targets)
    }

    /// The winning declaration of `name`: the last one declared.
    ///
    /// Reverse linear search rather than a map, so the model reaches the answer
    /// by a different route from production.
    #[must_use]
    pub fn winner(&self, name: &str) -> Option<&Body> {
        self.rules
            .iter()
            .rev()
            .find(|rule| rule.name == name)
            .map(|rule| &rule.body)
    }

    /// Select a rule for a choice.
    #[must_use]
    pub fn select(&self, choice: &Choice) -> Option<Selection> {
        let Choice::Names(names) = choice else {
            return None;
        };
        match names.as_slice() {
            [] => Some(Selection::EmptyRule),
            [name] => Some(self.winner(name).map_or_else(
                || Selection::RuleNotFound(name.clone()),
                |body| Selection::Selected {
                    name: name.clone(),
                    body: body.clone(),
                },
            )),
            _ => {
                let mut sorted = names.clone();
                sorted.sort();
                // The diagnostic carries a bounded sample, not the whole
                // selector: `IrGenError::MultipleRules` retains at most
                // `MAX_REPORTED_SELECTOR_NAMES` sorted names, duplicates
                // included, and states the omitted count in its message.
                sorted.truncate(MAX_REPORTED_SELECTOR_NAMES);
                Some(Selection::MultipleRules(sorted))
            }
        }
    }

    /// The first error lowering reports, in visit order.
    ///
    /// Duplicate outputs are checked before selection within one entry, and the
    /// cycle is checked only once every entry has lowered.
    #[must_use]
    pub fn first_error(&self) -> Option<ModelError> {
        let mut seen: Vec<&str> = Vec::new();
        for entry in self.entries() {
            if let Some(duplicates) = duplicate_outputs(entry, &seen) {
                return Some(ModelError::DuplicateOutput(duplicates));
            }
            if let Some(failure) = self.selection_failure(entry) {
                return Some(ModelError::Selection(failure));
            }
            seen.extend(entry.outputs.iter().map(String::as_str));
        }
        cycles::cycle(self).map(ModelError::Cycle)
    }

    /// The selection failure for one entry, if its selector fails.
    #[must_use]
    pub fn selection_failure(&self, entry: &ModelEntry) -> Option<SelectionFailure> {
        let selection = self.select(&entry.choice)?;
        match selection {
            Selection::Selected { .. } => None,
            other => Some(SelectionFailure {
                target: entry.outputs.first().cloned().unwrap_or_default(),
                selection: other,
            }),
        }
    }
}

/// The components two output paths are compared by.
///
/// This mirrors `AXIOM-PATH-EQ`, which the corpus exercises rather than this
/// model proving: `camino` path equality drops interior `.` components and
/// repeated or trailing separators, but keeps a *leading* `.` and any `..`.
/// So `x/./out`, `x//out`, and `x/out/` all equal `x/out`, while `./out` and
/// `x/z/../out` do not.
fn path_components(path: &str) -> Vec<&str> {
    let parts: Vec<&str> = path.split('/').filter(|part| !part.is_empty()).collect();
    // A leading `.` is significant; every later one is not.
    let keep = usize::from(parts.first() == Some(&"."));
    let mut cleaned = Vec::with_capacity(parts.len());
    for (index, part) in parts.into_iter().enumerate() {
        if index < keep || part != "." {
            cleaned.push(part);
        }
    }
    cleaned
}

/// Whether two output paths name the same output.
pub(super) fn same_output(left: &str, right: &str) -> bool {
    path_components(left) == path_components(right)
}

/// The outputs of one entry that collide with `seen` or with each other.
fn duplicate_outputs(entry: &ModelEntry, seen: &[&str]) -> Option<Vec<String>> {
    let mut duplicates: Vec<String> = Vec::new();
    for (index, output) in entry.outputs.iter().enumerate() {
        let earlier_sibling = entry
            .outputs
            .iter()
            .take(index)
            .any(|other| same_output(other, output));
        if earlier_sibling || seen.iter().any(|other| same_output(other, output)) {
            duplicates.push(output.clone());
        }
    }
    if duplicates.is_empty() {
        None
    } else {
        // Duplicates are retained: an output listed twice by one entry is
        // reported twice, matching how production names every colliding
        // occurrence.
        duplicates.sort();
        Some(duplicates)
    }
}

/// The intended outcome `POL-DELEGATION` requires.
///
/// A single forward pass that stops at the first failure or selected
/// delegation, so it performs no traversal of rule bodies. It differs from
/// [`observed_outcome`] exactly when a selected delegating entry precedes the
/// first failure — this is `L-REFINE`'s statement, and `L-NO-DEREFERENCE` says
/// the delegate list itself is never inspected.
#[must_use]
pub fn intended_outcome(manifest: &ModelManifest) -> IntendedOutcome {
    let mut seen: Vec<&str> = Vec::new();
    for entry in manifest.entries() {
        if let Some(duplicates) = duplicate_outputs(entry, &seen) {
            return IntendedOutcome::Error(ModelError::DuplicateOutput(duplicates));
        }
        match manifest.select(&entry.choice) {
            Some(Selection::Selected { name, body }) => {
                if matches!(body, Body::Deleg(_)) {
                    return IntendedOutcome::DelegationUnsupported {
                        target: entry.outputs.first().cloned().unwrap_or_default(),
                        rule: name,
                    };
                }
            }
            // A failing selector outranks any later delegation, so the first
            // failure reported here is the same failure `observed_outcome`
            // reports; the two differ only when delegation comes first.
            Some(failure) => {
                return IntendedOutcome::Error(ModelError::Selection(SelectionFailure {
                    target: entry.outputs.first().cloned().unwrap_or_default(),
                    selection: failure,
                }));
            }
            None => {}
        }
        seen.extend(entry.outputs.iter().map(String::as_str));
    }
    cycles::cycle(manifest).map_or(IntendedOutcome::Lowered, |path| {
        IntendedOutcome::Error(ModelError::Cycle(path))
    })
}

/// How many rule names `IrGenError::MultipleRules` retains.
///
/// The production constant is crate-private, so this mirrors the published
/// bound rather than importing it; `selector_names_are_bounded` pins that the
/// two still agree for a long selector.
pub const MAX_REPORTED_SELECTOR_NAMES: usize = 8;

/// One outcome class of the model, for the coverage census.
///
/// A class is named for what a reader would call the outcome, so a class that
/// the generator reaches rarely is visible as a gap rather than as a number.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ObservedOutcomeClass {
    /// Lowering succeeds with no delegation involved.
    Lowered,
    /// A selected rule delegates.
    Delegation,
    /// An output is produced twice.
    DuplicateOutput,
    /// A prerequisite cycle.
    Cycle,
    /// A selector named no rule.
    EmptyRule,
    /// A selector named several rules.
    MultipleRules,
    /// A selector named an undeclared rule.
    RuleNotFound,
}

impl ObservedOutcomeClass {
    /// Every class, so the census can require each one.
    pub const ALL: [Self; 7] = [
        Self::Lowered,
        Self::Delegation,
        Self::DuplicateOutput,
        Self::Cycle,
        Self::EmptyRule,
        Self::MultipleRules,
        Self::RuleNotFound,
    ];
}

/// What `POL-DELEGATION` requires for a manifest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IntendedOutcome {
    /// Lowering succeeds.
    Lowered,
    /// A selected rule delegates, which 26.2.2 rejects.
    DelegationUnsupported {
        /// The selecting entry's first output.
        target: String,
        /// The selected rule's name.
        rule: String,
    },
    /// Lowering fails for a reason the model can state.
    Error(ModelError),
}

/// The observed outcome, as lowering reports it today.
///
/// Today's lowering does *not* reject delegation, so a manifest whose first
/// failure is absent but whose entries reach a delegating selection reports the
/// delegation rather than `Lowered`. That is what makes a `Preserve` or `Hold`
/// row reaching one a contradiction, and what makes the difference from
/// [`intended_outcome`] exact.
#[must_use]
pub fn observed_outcome(manifest: &ModelManifest) -> IntendedOutcome {
    if let Some(error) = manifest.first_error() {
        return IntendedOutcome::Error(error);
    }
    for entry in manifest.entries() {
        if let Some(Selection::Selected { name, body }) = manifest.select(&entry.choice)
            && matches!(body, Body::Deleg(_))
        {
            return IntendedOutcome::DelegationUnsupported {
                target: entry.outputs.first().cloned().unwrap_or_default(),
                rule: name,
            };
        }
    }
    IntendedOutcome::Lowered
}
