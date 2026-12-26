//! The base manifests the non-contagion enumeration ranges over.
//!
//! Two bases are needed. `three-command` is the corpus manifest, so the property
//! is checked against the fixture the acceptance suite runs for real. `shared-rule`
//! is an in-process base in which two targets reference one named rule and two
//! others carry identical inline recipes, so the targets share a lowered action
//! by hash. Without that base, a defect that renamed or rewrote a *shared* action
//! would slip past, because no two nodes would share one.
//!
//! Scope and reuse policy: local to the non-contagion test crate.

use crate::annotate::NodeKind;

/// One base manifest and the nodes the enumeration ranges over.
#[derive(Debug, Clone)]
pub struct Base {
    /// A stable identifier for the base, used in failure messages and case names.
    pub id: &'static str,
    /// The manifest text.
    pub yaml: &'static str,
    /// The target names the enumeration annotates, in catalogue order.
    pub targets: &'static [&'static str],
    /// The action names the enumeration annotates, in catalogue order.
    pub actions: &'static [&'static str],
}

impl Base {
    /// Return every `(kind, node)` pair the enumeration ranges over.
    #[must_use]
    pub fn nodes(&self) -> Vec<(NodeKind, &'static str)> {
        let targets = self.targets.iter().map(|name| (NodeKind::Target, *name));
        let actions = self.actions.iter().map(|name| (NodeKind::Action, *name));
        targets.chain(actions).collect()
    }
}

/// The `three-command` corpus manifest, as committed under `tests/data`.
pub const THREE_COMMAND: Base = Base {
    id: "three-command",
    yaml: include_str!("../data/shallow_end/three-command/Netsukefile"),
    targets: &["greeting.txt", "shout.txt", "report.txt"],
    actions: &["all"],
};

/// The shared-rule base: every target's action is shared with another node.
///
/// Two nodes share a lowered action only when their fully-interpolated recipes
/// are byte-identical, because actions are deduplicated by the SHA-256 hash of
/// their canonical JSON. A recipe that names its own output would differ per
/// node; these recipes deliberately do not, so:
///
/// - `alpha.txt` and `beta.txt` reference one named rule whose command does not
///   interpolate `{{ outs }}`, so both expand to the same recipe and share an
///   action;
/// - `gamma.txt` and `delta.txt` carry identical inline recipes, so they share
///   an action by the same hash.
///
/// Annotating any one of them must leave the other's projection unchanged, which
/// is the case a base without shared actions could not check.
pub const SHARED_RULE: Base = Base {
    id: "shared-rule",
    yaml: concat!(
        "netsuke_version: \"1.0.0\"\n",
        "rules:\n",
        "  - name: write_shared\n",
        "    command: \"echo shared\"\n",
        "targets:\n",
        "  - name: alpha.txt\n",
        "    rule: write_shared\n",
        "  - name: beta.txt\n",
        "    rule: write_shared\n",
        "  - name: gamma.txt\n",
        "    command: \"echo identical\"\n",
        "  - name: delta.txt\n",
        "    command: \"echo identical\"\n",
        "actions:\n",
        "  - name: all\n",
        "    deps:\n",
        "      - alpha.txt\n",
        "      - beta.txt\n",
        "      - gamma.txt\n",
        "      - delta.txt\n",
        "    command: \"echo 'all built'\"\n",
        "defaults:\n",
        "  - all\n",
    ),
    targets: &["alpha.txt", "beta.txt", "gamma.txt", "delta.txt"],
    actions: &["all"],
};

/// Return every base the enumeration ranges over.
#[must_use]
pub const fn all() -> [&'static Base; 2] {
    [&THREE_COMMAND, &SHARED_RULE]
}
