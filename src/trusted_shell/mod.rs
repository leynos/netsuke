//! Probe the trusted-shell module shapes required by roadmap 11.2.3.
//!
//! This module exists only for the `EP-M0` feasibility probes and is removed
//! before `EP-M1`. It reproduces the shapes the plan's decision D3 measured:
//! a value that owns a captured host environment, an admission step that
//! records skipped components, and a strict `PATHEXT` parser. Every item is
//! reachable from a marked entry point, a test, or both, so the same
//! `cfg_attr(not(test), expect(dead_code, ...))` recipe can be assessed against
//! the real lint gates.

mod environment;
mod error;
mod search_path;

#[cfg(test)]
mod tests;
