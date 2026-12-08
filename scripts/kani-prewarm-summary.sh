#!/bin/sh
# Summarise the Kani prewarm's compile-admission evidence.
#
# The first `make test-kani-mutations` invocation runs the ignored prewarm
# under Nextest's 900 s allowance. Nextest kills the test's process group when
# that allowance expires, so the test cannot report anything itself; the
# prewarm observer publishes a versioned record while it runs and this script,
# run by the Make recipe after Nextest returns, prints what that record
# observed.
#
# Usage: kani-prewarm-summary.sh <record-path> <nextest-status>
#
# The script always exits zero. It is reporting, not gating: the Make recipe
# preserves Nextest's own status. It prints only values it has validated
# against the record's allowlisted schema, truncates the build-limits snapshot
# to five lines of at most 200 characters, and never prints child output.
#
# Outcomes:
#   record=available   The record parsed; the observation line classifies it.
#   record=unavailable The record is missing, stale, or malformed. No
#                      classification is invented.
#
# See docs/developers-guide.md and ADR-0073.

set -u

PROGRAM=kani-prewarm
STALE_SECONDS=300

emit() {
    printf '%s: %s\n' "$PROGRAM" "$*"
}

# Print a bounded snapshot of the host's admission state at summary time.
#
# This is labelled with its provenance because it describes the host now, not
# the host during the observed run. It is read-only and bounded by `timeout`;
# when either tool is absent the snapshot is omitted rather than run unbounded.
snapshot() {
    if command -v timeout >/dev/null 2>&1 &&
        command -v build-limits-status >/dev/null 2>&1; then
        timeout 5 build-limits-status 2>&1 |
            awk -v prefix="$PROGRAM" \
                'NR <= 5 { printf "%s: build-limits[summary-time] %s\n", prefix, substr($0, 1, 200) }'
    fi
}

# Report that no trustworthy record was available and stop successfully.
unavailable() {
    emit "record=unavailable reason=$1"
    emit "nextest_status=$status"
    snapshot
    exit 0
}

record=${1:-}
status=${2:-unknown}

# A non-numeric status is not a Nextest exit code; treat it as unknown rather
# than letting it compare equal to zero in a later test.
case "$status" in
    '' | *[!0-9]*) status=unknown ;;
esac

[ -n "$record" ] || unavailable no-record-path
[ -f "$record" ] || unavailable missing

# Parse and validate the flat record. Only two-space-indented "key": value
# lines are read; every required key must be present and every value must
# match its allowlisted shape, or the record is treated as malformed.
parsed=$(
    awk '
        function is_number(value) {
            return value ~ /^[0-9]+$/
        }
        {
            line = $0
            if (line !~ /^  "/) {
                next
            }
            rest = substr(line, 3)
            quote = index(rest, "\"")
            if (quote == 0) {
                next
            }
            # `rest` starts with the opening quote; skip it and read the key
            # up to the closing quote.
            fields = substr(rest, quote + 1)
            end_quote = index(fields, "\"")
            if (end_quote == 0) {
                next
            }
            key = substr(fields, 1, end_quote - 1)
            value = substr(fields, end_quote + 1)
            sub(/^[ \t]*:[ \t]*/, "", value)
            sub(/,$/, "", value)
            if (value ~ /^".*"$/) {
                value = substr(value, 2, length(value) - 2)
            }
            if (key == "schema") schema = value
            else if (key == "phase") phase = value
            else if (key == "outcome") outcome = value
            else if (key == "classification") classification = value
            else if (key == "pid") pid = value
            else if (key == "started_unix_seconds") started = value
            else if (key == "admission_wait_events") admission = value
            else if (key == "peak_queue_depth") peak = value
            else if (key == "package_cache_lock_waits") lock = value
            else if (key == "compiling_lines") compiling = value
            else if (key == "oversized_lines") oversized = value
            else if (key == "artefacts_baseline") baseline = value
            else if (key == "artefacts_observed") observed = value
            else if (key == "artefacts_completed") completed = value
            else if (key == "artefacts_complete") complete = value
            else if (key == "elapsed_seconds") elapsed = value
            else if (key == "exit_status") exit_status = value
            else if (key == "updated_unix_seconds") updated = value
        }
        END {
            if (schema != "netsuke.kani-prewarm/1") exit 1
            if (phase != "running" && phase != "finished") exit 1
            if (outcome != "success" && outcome != "failure" && outcome != "null") exit 1
            if (classification != "already-warm" && classification != "compiling" &&
                classification != "admission-starved" &&
                classification != "no-progress-observed" &&
                classification != "unknown") exit 1
            if (!is_number(pid) || !is_number(started) || !is_number(admission) ||
                !is_number(lock) || !is_number(compiling) ||
                !is_number(oversized) || !is_number(baseline) ||
                !is_number(observed) || !is_number(completed) ||
                !is_number(elapsed) || !is_number(updated)) exit 1
            if (peak != "null" && !is_number(peak)) exit 1
            if (exit_status != "null" && !is_number(exit_status)) exit 1
            if (complete != "true" && complete != "false") exit 1
            printf "%s|%s|%s|%s|%s|%s|%s|%s|%s|%s|%s|%s|%s|%s|%s\n",
                schema, phase, outcome, classification, admission, peak, lock,
                compiling, baseline, observed, completed, complete, elapsed,
                exit_status, updated
        }
    ' "$record"
) || unavailable malformed

IFS='|' read -r schema phase outcome classification admission peak lock compiling \
    baseline observed completed complete elapsed exit_status updated <<EOF
$parsed
EOF

# A running record whose last update is old means publication stopped long
# before this summary ran; the counts no longer describe the end of the run.
if [ "$phase" = running ]; then
    now=$(date +%s 2>/dev/null) || now=
    if [ -n "$now" ]; then
        if [ "$now" -lt "$updated" ]; then
            unavailable stale
        fi
        age=$((now - updated))
        if [ "$age" -gt "$STALE_SECONDS" ]; then
            unavailable stale
        fi
    fi
fi

# A running record is only evidence when Nextest failed: success would mean the
# observer died before it could publish the finished record.
effective=$classification
inconsistent=false
if [ "$phase" = running ]; then
    case "$status" in
        0 | unknown) effective=unknown ;;
    esac
else
    if [ "$outcome" = success ] && [ "$status" != 0 ] && [ "$status" != unknown ]; then
        inconsistent=true
    elif [ "$outcome" = failure ] && [ "$status" = 0 ]; then
        inconsistent=true
    fi
    if [ "$inconsistent" = true ]; then
        effective=unknown
    fi
fi

emit "record=available schema=$schema phase=$phase outcome=$outcome classification=$classification admission_waits=$admission peak_queue_depth=$peak lock_waits=$lock compiling_lines=$compiling artefacts_baseline=$baseline artefacts_observed=$observed artefacts_completed=$completed artefacts_complete=$complete elapsed_seconds=$elapsed exit_status=$exit_status nextest_status=$status"

case "$effective" in
    already-warm)
        emit "observation=already-warm detail=no new artefact and no compilation was observed"
        ;;
    compiling)
        if [ "$status" = 0 ]; then
            emit "observation=compiling detail=compilation completed"
        else
            emit "observation=compiling detail=compilation was observed before the run ended"
        fi
        ;;
    admission-starved)
        emit "observation=admission-starved detail=no compilation completed while admission waits were observed; the run produced no compile verdict"
        ;;
    no-progress-observed)
        emit "observation=no-progress-observed detail=no compilation and no admission wait was observed; the result is inconclusive"
        ;;
    *)
        emit "observation=unknown detail=the evidence is incomplete or ambiguous; the result is inconclusive"
        ;;
esac

if [ "$phase" = running ]; then
    emit "note=record-was-not-finalized"
fi
if [ "$inconsistent" = true ]; then
    emit "note=record-and-nextest-status-disagree"
    emit "note=record-covers-the-prewarm-test-only"
fi

snapshot
exit 0