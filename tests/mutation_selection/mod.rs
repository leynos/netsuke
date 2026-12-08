//! Support for the mutation-selection contract.
//!
//! The contract asks one question of the ordinary mutation lane: does it
//! exclude the two designated proof-only implementations while keeping the
//! production counterpart and the shared graph logic? `cargo-mutants` answers
//! it; this module reads the answer and attributes it to the implementations.
//!
//! Split by concern:
//!
//! - [`subject`] locates the fourteen designated implementations in a copy of
//!   the source. It is the only place that reads Rust syntax, and it decides
//!   nothing about selection.
//! - [`inventory`] runs `cargo-mutants --list --json` and attributes each
//!   reported mutation by line containment.
//! - [`lane`] reads the lane's own selection inputs from the caller workflow.
//! - [`scratch`] provides disposable copies for counterfactual observations.
//! - [`checks`] holds the relations of the narrow contract, as a violation
//!   list.
//! - [`catalogue`] reads the whole-package inventory without attributing it to
//!   designated subjects.
//! - [`exclusions`] neutralizes item-level skip attributes with same-width
//!   edits, so the wider counterfactual keeps every source coordinate.
//! - [`scope`] locates the item containing a suppressed mutation and poisons
//!   its body, leaving compilation to decide whether it is in the ordinary
//!   build.
//! - [`compiler`] runs the ordinary compiler over the poisoned tree and
//!   separates its findings from observation failures.
//! - [`wider`] composes those pieces into the wider exclusion guarantee and
//!   its seeded negative control.
//! - [`source`] converts byte offsets into the positions the tool and the
//!   compiler report.

pub mod catalogue;
pub mod checks;
pub mod compiler;
pub mod exclusions;
pub mod files;
pub mod inventory;
pub mod lane;
pub mod scope;
pub mod scratch;
pub mod source;
pub mod subject;
pub mod wider;

/// The mixed production/Kani module the contract is about.
pub const GRAPH_MODULE: &str = "src/ir/graph/mod.rs";
