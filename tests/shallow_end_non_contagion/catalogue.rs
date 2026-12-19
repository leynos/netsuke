//! The catalogue of per-node opt-ins, keyed by schema-registry feature.
//!
//! Every schema-registry feature whose status is `admitted` or `released` must
//! have a catalogue case here, or an explicit exemption with a reason. The
//! catalogue is what makes that rule checkable (OBL-9): the registration test
//! parses the registry and requires a case for each admitted feature, so a future
//! feature cannot be added without a non-contagion case, and a catalogue case
//! cannot name a feature the registry does not carry.
//!
//! Scope and reuse policy: local to the non-contagion test crate. It encodes
//! fixture policy — which declarations a case adds and which global effects it
//! declares — because that policy grows with each admitted feature.

use crate::annotate::{NodeKind, OptIn};

/// One catalogue case: a per-node opt-in plus its declared global effects.
#[derive(Debug, Clone)]
pub struct FeatureCase {
    /// The schema-registry feature identifier this case exercises.
    pub feature_id: &'static str,
    /// A stable identifier for the case within its feature.
    pub case_id: &'static str,
    /// The opt-in declaration this case adds to the node.
    pub opt_in: OptIn,
    /// The node kind the opt-in applies to.
    pub applies_to: NodeKind,
    /// The Ninja header lines this opt-in may add globally.
    ///
    /// A case that adds no header declares none. `dependency_order: serial`
    /// adds `ninja_required_version = 1.10`, so its case declares that line;
    /// any other global header delta fails the property.
    pub declared_header_lines: &'static [&'static str],
    /// The generated runtime state paths this opt-in may create.
    ///
    /// `dependency_order: serial` writes ADR-0012 dyndep sidecars under
    /// `.netsuke/dyndep` and `.netsuke/serial`; the others write none.
    pub declared_state_paths: &'static [&'static str],
}

/// The catalogue of cases for the `core` feature's per-node opt-ins.
///
/// The `core` feature is the only one the schema registry marks `released`
/// today; every other row is `reserved`, and a reserved feature cannot be opted
/// into because `deny_unknown_fields` rejects its keys. Each case here adds one
/// opt-in to one node and declares the global effects that opt-in legitimately
/// has, so the property can distinguish a declared effect from contagion.
pub const CORE_CASES: &[FeatureCase] = &[
    FeatureCase {
        feature_id: "core",
        case_id: "console-target",
        opt_in: OptIn::Console,
        applies_to: NodeKind::Target,
        declared_header_lines: &[],
        declared_state_paths: &[],
    },
    FeatureCase {
        feature_id: "core",
        case_id: "always-target",
        opt_in: OptIn::Always,
        applies_to: NodeKind::Target,
        declared_header_lines: &[],
        declared_state_paths: &[],
    },
    FeatureCase {
        feature_id: "core",
        case_id: "always-action",
        opt_in: OptIn::Always,
        applies_to: NodeKind::Action,
        declared_header_lines: &[],
        declared_state_paths: &[],
    },
    FeatureCase {
        feature_id: "core",
        case_id: "order-only-deps-target",
        opt_in: OptIn::OrderOnlyDeps,
        applies_to: NodeKind::Target,
        declared_header_lines: &[],
        declared_state_paths: &[],
    },
    FeatureCase {
        feature_id: "core",
        case_id: "order-only-deps-action",
        opt_in: OptIn::OrderOnlyDeps,
        applies_to: NodeKind::Action,
        declared_header_lines: &[],
        declared_state_paths: &[],
    },
    FeatureCase {
        feature_id: "core",
        case_id: "dependency-order-serial-target",
        opt_in: OptIn::DependencyOrderSerial,
        applies_to: NodeKind::Target,
        declared_header_lines: &["ninja_required_version = 1.10"],
        declared_state_paths: &[".netsuke/dyndep", ".netsuke/serial"],
    },
    FeatureCase {
        feature_id: "core",
        case_id: "dependency-order-serial-action",
        opt_in: OptIn::DependencyOrderSerial,
        applies_to: NodeKind::Action,
        declared_header_lines: &["ninja_required_version = 1.10"],
        declared_state_paths: &[".netsuke/dyndep", ".netsuke/serial"],
    },
    FeatureCase {
        feature_id: "core",
        case_id: "command-isolation-isolated-target",
        opt_in: OptIn::CommandIsolationIsolated,
        applies_to: NodeKind::Target,
        declared_header_lines: &[],
        declared_state_paths: &[],
    },
];

/// A feature the registry admits but the catalogue deliberately exempts.
#[derive(Debug, Clone)]
pub struct Exemption {
    /// The admitted feature identifier this exemption covers.
    pub feature_id: &'static str,
    /// Why no catalogue case is needed, or is not yet possible.
    pub reason: &'static str,
}

/// Exemptions from the registration rule, with their reasons.
///
/// There are none today: `core` is the only released feature and it has cases.
/// A future feature that genuinely cannot be exercised as a per-node opt-in
/// records its reason here rather than being silently skipped.
pub const EXEMPTIONS: &[Exemption] = &[];

/// Return the cases that apply to `kind`.
pub fn cases_for(kind: NodeKind) -> impl Iterator<Item = &'static FeatureCase> {
    CORE_CASES
        .iter()
        .filter(move |case| case.applies_to == kind)
}

/// Return the feature identifiers the catalogue covers, deduplicated and sorted.
#[must_use]
pub fn covered_features() -> Vec<&'static str> {
    let mut features: Vec<&'static str> = CORE_CASES
        .iter()
        .map(|case| case.feature_id)
        .chain(EXEMPTIONS.iter().map(|exemption| exemption.feature_id))
        .collect();
    features.sort_unstable();
    features.dedup();
    features
}
