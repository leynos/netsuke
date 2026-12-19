//! Admit bounded counter series by their registered name.
//!
//! Each arm pins one series to its registered label vocabulary, so a counter
//! carrying an unbounded name or label value is refused before it reaches the
//! snapshot. The linter's scan-budget series lives in `lint.rs`, behind the
//! `lint` feature.

use super::{
    BASH_PREFLIGHT_OUTCOMES, BASH_PREFLIGHT_PROBE_OUTCOMES, BASH_PREFLIGHT_TOTAL,
    CONFIG_LOAD_COUNTER, DISCOVERY_OUTCOME_VALUES, DISCOVERY_TOTAL, ENV_LOOKUP_OUTCOME_VALUES,
    ENV_LOOKUP_TOTAL, FILE_READ_TOTAL, FILTERED_ACTIONS_TOTAL, FILTERED_TARGETS_TOTAL,
    FORWARD_FAILURE_LABELS, FORWARD_FAILURES_TOTAL, LEGACY_RECIPE_EXECUTIONS_TOTAL,
    LEGACY_RECIPE_FAILURE_CATEGORIES, LEGACY_RECIPE_OPERATION_OUTCOMES,
    LEGACY_RECIPE_OPERATION_VALUES, MANIFEST_STRUCTURES_TOTAL, NINJA_STATUS_OVERSIZED_LINES_TOTAL,
    OMITTED_FILTERED_ENTRIES_TOTAL, OUTCOME_LABEL, OUTCOME_VALUES, PATH_VALIDATION_REASON_VALUES,
    PATH_VALIDATION_SOURCE_VALUES, PATH_VALIDATION_TOTAL, PHASE_LABEL, PHASE_VALUES,
    RECIPE_SHELL_RESOLUTION_ERROR_CATEGORIES, RECIPE_SHELL_RESOLUTION_OUTCOMES,
    RECIPE_SHELL_RESOLUTIONS_TOTAL, RECIPE_SHELL_VALUES, SCHEMA_ADMISSION_OUTCOME_VALUES,
    SCHEMA_ADMISSION_TOTAL, SHELL_QUOTE_DIALECT_TOTAL, STARTUP_CONFIG_LOAD_COUNTER,
    TIMING_SUMMARY_SINK_WRITE_OUTCOMES, TIMING_SUMMARY_SINK_WRITES_TOTAL, WHICH_CACHE_TOTAL,
    WHICH_RESOLUTION_TOTAL, accepts_stdlib_counter_registration, console, exact_labels, lint,
};
#[cfg(feature = "lint")]
use super::{CHECK_OUTCOMES, CHECK_TOTAL};
use metrics::Key;
use metrics_util::MetricKind;

impl super::ConfigMetricsRecorder {
    /// Admit exact bounded counter series by their registered name.
    pub(super) fn accepts_counter_registration(key: &Key) -> bool {
        match key.name() {
            CONFIG_LOAD_COUNTER => exact_labels(
                key,
                &[
                    (PHASE_LABEL, &PHASE_VALUES),
                    (OUTCOME_LABEL, &OUTCOME_VALUES),
                ],
            ),
            STARTUP_CONFIG_LOAD_COUNTER => exact_labels(key, &[(OUTCOME_LABEL, &OUTCOME_VALUES)]),
            DISCOVERY_TOTAL => exact_labels(key, &[(OUTCOME_LABEL, &DISCOVERY_OUTCOME_VALUES)]),
            PATH_VALIDATION_TOTAL => exact_labels(
                key,
                &[
                    ("source", &PATH_VALIDATION_SOURCE_VALUES),
                    ("reason", &PATH_VALIDATION_REASON_VALUES),
                ],
            ),
            TIMING_SUMMARY_SINK_WRITES_TOTAL => {
                exact_labels(key, &[(OUTCOME_LABEL, &TIMING_SUMMARY_SINK_WRITE_OUTCOMES)])
            }
            RECIPE_SHELL_RESOLUTIONS_TOTAL => exact_labels(
                key,
                &[
                    ("recipe_shell", &RECIPE_SHELL_VALUES),
                    (OUTCOME_LABEL, &RECIPE_SHELL_RESOLUTION_OUTCOMES),
                    ("error_category", &RECIPE_SHELL_RESOLUTION_ERROR_CATEGORIES),
                ],
            ),
            BASH_PREFLIGHT_TOTAL => exact_labels(
                key,
                &[
                    ("recipe_shell", &["bash"]),
                    (OUTCOME_LABEL, &BASH_PREFLIGHT_OUTCOMES),
                    ("probe_outcome", &BASH_PREFLIGHT_PROBE_OUTCOMES),
                ],
            ),
            LEGACY_RECIPE_EXECUTIONS_TOTAL => exact_labels(
                key,
                &[
                    ("operation", &LEGACY_RECIPE_OPERATION_VALUES),
                    ("recipe_shell", &RECIPE_SHELL_VALUES),
                    (OUTCOME_LABEL, &LEGACY_RECIPE_OPERATION_OUTCOMES),
                    ("failure_category", &LEGACY_RECIPE_FAILURE_CATEGORIES),
                ],
            ),
            FORWARD_FAILURES_TOTAL => exact_labels(key, &FORWARD_FAILURE_LABELS),
            FILTERED_TARGETS_TOTAL
            | FILTERED_ACTIONS_TOTAL
            | OMITTED_FILTERED_ENTRIES_TOTAL
            | MANIFEST_STRUCTURES_TOTAL
            | NINJA_STATUS_OVERSIZED_LINES_TOTAL => exact_labels(key, &[]),
            ENV_LOOKUP_TOTAL => exact_labels(key, &[(OUTCOME_LABEL, &ENV_LOOKUP_OUTCOME_VALUES)]),
            SCHEMA_ADMISSION_TOTAL => {
                exact_labels(key, &[(OUTCOME_LABEL, &SCHEMA_ADMISSION_OUTCOME_VALUES)])
            }
            FILE_READ_TOTAL
            | WHICH_CACHE_TOTAL
            | WHICH_RESOLUTION_TOTAL
            | SHELL_QUOTE_DIALECT_TOTAL => accepts_stdlib_counter_registration(key),
            #[cfg(feature = "lint")]
            CHECK_TOTAL => exact_labels(key, &[(OUTCOME_LABEL, &CHECK_OUTCOMES)]),
            _ => {
                lint::accepts_registration(key)
                    || console::accepts_registration(key, MetricKind::Counter)
                    || super::graph::accepts_registration(key, MetricKind::Counter)
            }
        }
    }
}
