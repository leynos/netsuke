//! First-declaration rule index shared by one check's delegation walks.
//!
//! Lowering resolves one hop of rule delegation, so the lint rule still meets
//! `rule: <name>` references and must resolve them itself. Scanning the
//! manifest's rule list per visit would make a deep or heavily shared
//! delegation chain quadratic, so the walk resolves names through this index
//! instead. A duplicated name keeps its first declaration, matching the linear
//! `find` the index replaced; `POL-RULE-PRECEDENCE` records that disagreement
//! with lowering and defers its removal.

use std::collections::HashMap;

use crate::ast::{NetsukeManifest, Rule};

/// Rule definitions indexed by name for constant-time delegation lookups.
pub(super) struct RuleIndex<'graph> {
    /// The first declaration of each rule name.
    rules: HashMap<&'graph str, &'graph Rule>,
}

impl<'graph> RuleIndex<'graph> {
    /// Index `manifest`'s rules, keeping the first declaration of each name.
    #[must_use]
    pub(super) fn new(manifest: &'graph NetsukeManifest) -> Self {
        let mut rules = HashMap::with_capacity(manifest.rules.len());
        for rule in &manifest.rules {
            rules.entry(rule.name.as_str()).or_insert(rule);
        }
        Self { rules }
    }

    /// Borrow the rule `name` declares, if the manifest declares it.
    #[must_use]
    pub(super) fn lookup(&self, name: &str) -> Option<&'graph Rule> {
        self.rules.get(name).copied()
    }
}
