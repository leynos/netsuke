#!/bin/sh
# Parse and validate one Kani prewarm evidence record.
#
# Sourced by kani-prewarm-summary.sh. The parser requires the producer's exact
# member order and commas, bounds numeric values and member lines, and prints
# the allowlisted fields as a pipe-separated line. Any failure exits non-zero
# so the caller can report the record as malformed.

# Parse and validate the flat record.
#
# The producer renders one member per line in the schema's fixed field order.
# This parser requires that order and the matching commas, so a dropped
# separator, duplicate key, or reordered member is malformed rather than
# silently accepted. Values keep the types the producer emits, numbers are
# bounded to 20 digits, and member lines are length-bounded, so a hostile
# record cannot make the summary render an unbounded value. Unknown keys are
# rejected because the order is the schema. Any failure is reported as
# `malformed`; a record that lost its braces or a separator must not read as
# available.
parse_record() {
    awk '
        BEGIN {
            count = split("schema phase outcome classification pid " \
                "started_unix_seconds updated_unix_seconds elapsed_seconds " \
                "exit_status admission_wait_events " \
                "admission_waits_without_depth peak_queue_depth " \
                "package_cache_lock_waits compiling_lines oversized_lines " \
                "artefacts_baseline artefacts_observed artefacts_completed " \
                "seconds_since_last_artefact artefacts_complete", order, " ")
        }
        function is_number(value) {
            return value ~ /^(0|[1-9][0-9]*)$/ && length(value) <= 18
        }
        function trim(value) {
            gsub(/^[ \t]+/, "", value)
            gsub(/[ \t]+$/, "", value)
            return value
        }
        function wrong_type(key, quoted, raw) {
            if (key == "schema" || key == "phase" || key == "classification") {
                return !quoted
            }
            if (key == "outcome") {
                if (quoted) {
                    return raw != "\"success\"" && raw != "\"failure\""
                }
                return raw != "null"
            }
            if (key == "peak_queue_depth" || key == "exit_status" ||
                key == "seconds_since_last_artefact") {
                return quoted || (raw != "null" && !is_number(raw))
            }
            if (key == "artefacts_complete") {
                return quoted || (raw != "true" && raw != "false")
            }
            # The remaining known keys are numeric.
            return quoted || !is_number(raw)
        }
        {
            line = $0
            trimmed = trim(line)
            if (trimmed == "") next
            if (closed) {
                structure_bad = 1
                next
            }
            if (!document_started) {
                document_started = 1
                if (trimmed != "{") structure_bad = 1
                next
            }
            if (trimmed == "}") {
                if (member_index != count) structure_bad = 1
                closed = 1
                next
            }
            if (length(line) > 300 || line !~ /^  "/) {
                structure_bad = 1
                next
            }
            rest = substr(line, 3)
            fields = substr(rest, 2)
            end_quote = index(fields, "\"")
            if (end_quote == 0) {
                structure_bad = 1
                next
            }
            key = substr(fields, 1, end_quote - 1)
            raw = substr(fields, end_quote + 1)
            if (raw !~ /^[ \t]*:/) {
                structure_bad = 1
                next
            }
            sub(/^[ \t]*:[ \t]*/, "", raw)
            has_comma = (raw ~ /,$/)
            sub(/,$/, "", raw)
            member_index++
            if (key != order[member_index]) structure_bad = 1
            if (member_index < count && !has_comma) structure_bad = 1
            if (member_index >= count && has_comma) structure_bad = 1
            if (length(raw) > 200) structure_bad = 1
            quoted = (raw ~ /^".*"$/)
            if (quoted) {
                value = substr(raw, 2, length(raw) - 2)
            } else {
                value = raw
            }
            if (key == "schema") {
                schema = value
                type_bad = type_bad || wrong_type(key, quoted, raw)
            } else if (key == "phase") {
                phase = value
                type_bad = type_bad || wrong_type(key, quoted, raw)
            } else if (key == "outcome") {
                outcome = value
                type_bad = type_bad || wrong_type(key, quoted, raw)
            } else if (key == "classification") {
                classification = value
                type_bad = type_bad || wrong_type(key, quoted, raw)
            } else if (key == "pid") {
                pid = value
                type_bad = type_bad || wrong_type(key, quoted, raw)
            } else if (key == "started_unix_seconds") {
                started = value
                type_bad = type_bad || wrong_type(key, quoted, raw)
            } else if (key == "admission_wait_events") {
                admission = value
                type_bad = type_bad || wrong_type(key, quoted, raw)
            } else if (key == "admission_waits_without_depth") {
                without_depth = value
                type_bad = type_bad || wrong_type(key, quoted, raw)
            } else if (key == "peak_queue_depth") {
                peak = value
                type_bad = type_bad || wrong_type(key, quoted, raw)
            } else if (key == "package_cache_lock_waits") {
                lock = value
                type_bad = type_bad || wrong_type(key, quoted, raw)
            } else if (key == "compiling_lines") {
                compiling = value
                type_bad = type_bad || wrong_type(key, quoted, raw)
            } else if (key == "oversized_lines") {
                oversized = value
                type_bad = type_bad || wrong_type(key, quoted, raw)
            } else if (key == "artefacts_baseline") {
                baseline = value
                type_bad = type_bad || wrong_type(key, quoted, raw)
            } else if (key == "artefacts_observed") {
                observed = value
                type_bad = type_bad || wrong_type(key, quoted, raw)
            } else if (key == "artefacts_completed") {
                completed = value
                type_bad = type_bad || wrong_type(key, quoted, raw)
            } else if (key == "seconds_since_last_artefact") {
                since_artefact = value
                type_bad = type_bad || wrong_type(key, quoted, raw)
            } else if (key == "artefacts_complete") {
                complete = value
                type_bad = type_bad || wrong_type(key, quoted, raw)
            } else if (key == "elapsed_seconds") {
                elapsed = value
                type_bad = type_bad || wrong_type(key, quoted, raw)
            } else if (key == "exit_status") {
                exit_status = value
                type_bad = type_bad || wrong_type(key, quoted, raw)
            } else if (key == "updated_unix_seconds") {
                updated = value
                type_bad = type_bad || wrong_type(key, quoted, raw)
            }
        }
        END {
            if (!document_started || !closed || structure_bad || type_bad) exit 1
            if (member_index != count) exit 1
            if (schema != "netsuke.kani-prewarm/2") exit 1
            if (phase != "running" && phase != "finished") exit 1
            if (outcome != "success" && outcome != "failure" && outcome != "null") exit 1
            if (classification != "already-warm" && classification != "compiling" &&
                classification != "compiling-under-admission-queue" &&
                classification != "admission-starved" &&
                classification != "no-progress-observed" &&
                classification != "unknown") exit 1
            if (!is_number(pid) || !is_number(started) || !is_number(admission) ||
                !is_number(without_depth) || !is_number(lock) ||
                !is_number(compiling) ||
                !is_number(oversized) || !is_number(baseline) ||
                !is_number(observed) || !is_number(completed) ||
                !is_number(elapsed) || !is_number(updated)) exit 1
            if (peak != "null" && !is_number(peak)) exit 1
            if (exit_status != "null" && !is_number(exit_status)) exit 1
            if (since_artefact != "null" && !is_number(since_artefact)) exit 1
            if (complete != "true" && complete != "false") exit 1
            printf "%s|%s|%s|%s|%s|%s|%s|%s|%s|%s|%s|%s|%s|%s|%s|%s|%s\n",
                schema, phase, outcome, classification, admission, without_depth,
                peak, lock, compiling, baseline, observed, completed,
                since_artefact, complete, elapsed, exit_status, updated
        }
    ' "$1"
}
