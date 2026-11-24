//! Standard library registration for `MiniJinja` templates.
//!
//! Wires file tests, path helpers (including the `which` filter/function),
//! collection utilities, time helpers, network helpers, and command wrappers
//! into a single entrypoint so templates behave consistently across projects.
//! Configuration and registration helpers are re-exported to keep integration
//! points discoverable: `StdlibConfig`, `NetworkConfig`, `register`,
//! `register_with_config`, and `value_from_bytes`.

mod canonical_value;
mod collections;
mod command;
mod config;
mod io_helpers;
mod network;
pub(crate) mod path;
mod recipe_text;
mod register;
mod resource_bounds;
mod restricted_helpers;
mod time;
mod which;

pub use canonical_value::{
    CanonicalKey, CanonicalResource, CanonicalValueError, canonical_eq, canonical_key,
    stable_deduplicate,
};
pub use config::{
    DEFAULT_COMMAND_MAX_OUTPUT_BYTES, DEFAULT_COMMAND_MAX_STREAM_BYTES, DEFAULT_COMMAND_TEMP_DIR,
    DEFAULT_FETCH_CACHE_DIR, DEFAULT_FETCH_MAX_RESPONSE_BYTES, DEFAULT_WHICH_CACHE_CAPACITY,
    NetworkConfig, StdlibConfig,
};
pub(crate) use network::reconciliation;
pub use network::{
    DefaultDenyDecision, FetchPolicyReconciliationOutcome, HostPatternError, NetworkPolicy,
    NetworkPolicyConfigError, NetworkPolicyViolation,
};
pub use path::{FILE_READ_FILTER_VALUES, FILE_READ_OUTCOME_VALUES, FILE_READ_TOTAL};
pub use recipe_text::{DIALECT_SOURCE_VALUES, DIALECT_VALUES, SHELL_QUOTE_DIALECT_TOTAL};
pub(crate) use register::{
    register_manifest_query, register_with_collection_allowance,
    register_with_config_and_collection_allowance,
};
pub use register::{register, register_with_config, value_from_bytes};
pub use resource_bounds::{
    AdmittedCount, CardinalityError, CardinalityRequest, DepthExceeded, INPUT_LENGTH_CEILING,
    InputLengthExceeded, MATCH_COUNT_CEILING, NESTING_DEPTH_CEILING, NestingDepth,
    OUTPUT_BYTES_CEILING, OUTPUT_TUPLE_CEILING, PERMUTATION_TUPLE_CEILING, RunningTotal,
    StreamKind, StreamLimitExceeded, admit_input, collect_matches, try_collect_matches,
};
pub use restricted_helpers::TestModeRefusal;
pub(crate) use restricted_helpers::{
    RestrictedSurface, is_manifest_query_disabled_error, register_env_refusal, register_for_test,
    register_glob_refusal,
};
pub use time::{ClockInstant, ClockProvider, fixed_clock, system_clock};
pub use which::{
    RESOLVE_ERROR_CATEGORY_VALUES, WHICH_CACHE_OUTCOME_VALUES, WHICH_CACHE_TOTAL,
    WHICH_CWD_MODE_VALUES, WHICH_RESOLUTION_FAILURE_OUTCOME_VALUES,
    WHICH_RESOLUTION_OUTCOME_VALUES, WHICH_RESOLUTION_SUCCESS_OUTCOME_VALUES,
    WHICH_RESOLUTION_TOTAL,
};

use std::{
    sync::Arc,
    sync::atomic::{AtomicBool, Ordering},
};

/// Captures mutable state shared between stdlib helpers.
#[derive(Clone, Default, Debug)]
pub struct StdlibState {
    /// Shared flag tracking whether any impure helper ran during a render.
    impure: Arc<AtomicBool>,
}

impl StdlibState {
    /// Returns whether any impure helper executed during the last render.
    #[must_use]
    pub fn is_impure(&self) -> bool {
        self.impure.load(Ordering::Relaxed)
    }

    /// Resets the impurity marker so callers can track helper usage per render.
    pub fn reset_impure(&self) {
        self.impure.store(false, Ordering::Relaxed);
    }

    /// Return a handle to the shared impurity flag for helper registration.
    pub(crate) fn impure_flag(&self) -> Arc<AtomicBool> {
        Arc::clone(&self.impure)
    }
}
// weave: run 'weave explain src/stdlib/mod.rs' for per-hunk detail, 'weave check' to verify your resolution
