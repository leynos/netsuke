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
//! - [`checks`] holds the relations, as a violation list.

pub mod checks;
pub mod files;
pub mod inventory;
pub mod lane;
pub mod scratch;
pub mod subject;

/// The mixed production/Kani module the contract is about.
pub const GRAPH_MODULE: &str = "src/ir/graph/mod.rs";
