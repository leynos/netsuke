//! Observe a real `netsuke` run's processes, files, and network.
//!
//! The shallow end is the minimal manifest a newcomer needs, and the claim is
//! that it needs nothing beyond Netsuke and Ninja and writes nothing beyond its
//! declared outputs. Demonstrating that claim needs more than an exit status and
//! the content of one output, so this module stages an isolated run and records
//! what it actually did: which Ninja invocations happened and with what
//! arguments, which commands Ninja planned, which programs the kernel started,
//! which paths were touched and where they resolved, and whether any request
//! reached a proxy tripwire.
//!
//! Scope and reuse policy: only integration tests that must observe a real run's
//! processes, files, and network use this. An ordinary CLI test keeps using
//! [`crate::netsuke`], which runs the binary without the isolation and tracing
//! machinery. The modules here are adapters: they report observations and never
//! decide what is permitted. The permitted set — declared outputs, allowlisted
//! utilities, declared global effects — lives in the test crates that consume
//! these observations, so policy does not leak into the harness.
//!
//! Submodules:
//!
//! - [`recording_ninja`]: the portable tier's shim, which records Netsuke's
//!   argument vector and the real Ninja's command plan, then delegates.
//! - [`trace_findings`]: the type that holds a trace's findings and the tracer
//!   availability probe, available on every platform.
//! - [`trace_run`]: the Linux tier, which wraps a command in `strace`.
//! - [`tree`]: whole-tree capture and comparison, so "nothing else changed" is
//!   checkable.
//! - [`tripwire`]: a local listener that records any proxy request.
//! - [`run`]: staging an isolated workspace and observing one run across both
//!   tiers.

pub mod recording_ninja;
pub mod run;
pub mod trace_findings;
#[cfg(target_os = "linux")]
pub mod trace_run;
pub mod tree;
pub mod tripwire;

/// The value the harness places in the witness variable for each run.
///
/// It is checked through the child's environment rather than set anywhere else,
/// so a run that drops or rewrites its ambient environment is observable.
pub const WITNESS_VALUE: &str = "shallow-end";

pub use self::recording_ninja::{NinjaInvocation, RecordingNinja};
pub use self::run::{
    ObservedTreeDelta, ShallowEndObservation, ShallowEndWorkspace, ensure_ninja_available,
};
pub use self::trace_findings::{TraceFindings, ensure_tracer_available};
pub use self::tree::{TreeDelta, TreeEntry, TreeSnapshot};
pub use self::tripwire::ProxyTripwire;
