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
# Structure, with one boundary per function so each has one reason to change:
#   parse_record       parse and schema/type-validate the flat record
#   resolve_now        supply the staleness clock, or reject it
#   classify_summary   apply the effective-classification policy
#   render_summary     print the allowlisted summary line
#   render_observation print the observation detail for the effective class
#   print_notes        print the bounded notes for an unfinished/disagreeing run
#   snapshot           print the bounded summary-time host snapshot
#   unavailable        report an unusable record and exit zero
#
# Set KANI_PREWARM_NOW to a Unix second to override the clock. The Make harness
# and the direct script tests do this so the 300 s staleness boundary is
# deterministic; production leaves it unset and uses `date`.
#
# Set KANI_PREWARM_STATUS_CMD to override the summary-time host command. The
# direct script tests use it so the snapshot boundary has an injected command;
# production leaves it unset and probes `build-limits-status`.
#
# Outcomes:
#   record=available   The record parsed; the observation line classifies it.
#   record=unavailable The record is missing, stale, clock-less, or malformed.
#                      No classification is invented.
#
# A failed final publication needs no separate persisted state: the last
# running record stays in place, so its age makes it stale, or its running
# phase shows the run never finished. That is why the stale and missing
# reasons above are sufficient, and why the observer warns on stderr about the
# publication failure rather than encoding a new record field.
#
# See docs/developers-guide.md and ADR-0073.

set -u

PROGRAM=kani-prewarm
STALE_SECONDS=300

script_dir=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
. "$script_dir/kani-prewarm-record.sh"

emit() {
    printf '%s: %s\n' "$PROGRAM" "$*"
}

# Print a bounded snapshot of the host's admission state at summary time.
#
# This is the script's only process execution. It runs after the record path has
# been resolved, on both available and unavailable outcomes, so a missing,
# stale, or malformed record still carries the host's current admission state.
# The parse and classify helpers themselves stay free of process execution. The
# command is injectable for tests; the production default probes
# `build-limits-status`.
#
# The snapshot is labelled with its provenance because it describes the host
# now, not the host during the observed run. It is read-only and bounded by
# `timeout`; when either tool is absent the snapshot is omitted rather than run
# unbounded. A command that fails or times out is reported as
# `status unavailable (exit N)` instead of disappearing.
snapshot() {
    status_cmd=${KANI_PREWARM_STATUS_CMD:-build-limits-status}
    if command -v timeout >/dev/null 2>&1 &&
        command -v "$status_cmd" >/dev/null 2>&1; then
        {
            timeout 5 "$status_cmd" 2>&1
            printf '\n__kani_status__%s\n' "$?"
        } | awk -v prefix="$PROGRAM" '
            /^__kani_status__/ {
                status = substr($0, 16)
                next
            }
            /^$/ {
                next
            }
            members < 5 {
                members++
                lines[members] = substr($0, 1, 200)
            }
            END {
                for (i = 1; i <= members; i++) {
                    printf "%s: build-limits[summary-time] %s\n", prefix, lines[i]
                }
                if (status != "0") {
                    printf "%s: build-limits[summary-time] status unavailable (exit %s)\n", prefix, status
                }
            }'
    fi
}

# Report that no trustworthy record was available and stop successfully.
unavailable() {
    emit "record=unavailable reason=$1"
    emit "nextest_status=$status"
    snapshot
    exit 0
}


# Supply the current Unix second, or fail when neither source is usable.
#
# KANI_PREWARM_NOW is the test seam; production leaves it unset and reads the
# system clock. A failed clock read is reported rather than silently skipping
# the staleness check, because a skipped check could read an abandoned record
# as current evidence.
resolve_now() {
    if [ "${KANI_PREWARM_NOW+set}" = set ]; then
        valid_seconds "$KANI_PREWARM_NOW" || return 1
        printf '%s\n' "$KANI_PREWARM_NOW"
        return 0
    fi
    now=$(date +%s 2>/dev/null) || return 1
    valid_seconds "$now" || return 1
    printf '%s\n' "$now"
}

# Whether a value is a safe decimal Unix second for shell arithmetic.
valid_seconds() {
    case "$1" in
        '' | *[!0-9]*) return 1 ;;
    esac
    case "$1" in
        0 | [1-9] | [1-9][0-9]*) ;;
        *) return 1 ;;
    esac
    [ "${#1}" -le 18 ]
}

# Apply the effective-classification policy to the parsed record.
#
# A running record is only evidence when Nextest failed: success would mean
# the observer died before it could publish the finished record. A finished
# record whose outcome disagrees with Nextest's status is also unknown; the
# recorded value is preserved separately by the caller.
classify_summary() {
    EFFECTIVE=$classification
    INCONSISTENT=false
    if [ "$phase" = running ]; then
        case "$status" in
            0 | unknown) EFFECTIVE=unknown ;;
        esac
        return
    fi
    if [ "$outcome" = success ] && [ "$status" != 0 ] && [ "$status" != unknown ]; then
        INCONSISTENT=true
    elif [ "$outcome" = failure ] && [ "$status" = 0 ]; then
        INCONSISTENT=true
    fi
    if [ "$INCONSISTENT" = true ]; then
        EFFECTIVE=unknown
    fi
}

# Print the allowlisted summary line.
render_summary() {
    emit "record=available schema=$schema phase=$phase outcome=$outcome classification=$EFFECTIVE recorded_classification=$classification admission_waits=$admission admission_waits_without_depth=$without_depth peak_queue_depth=$peak lock_waits=$lock compiling_lines=$compiling artefacts_baseline=$baseline artefacts_observed=$observed artefacts_completed=$completed seconds_since_last_artefact=$since_artefact artefacts_complete=$complete elapsed_seconds=$elapsed exit_status=$exit_status nextest_status=$status"
}

# Print the observation detail for the effective classification.
render_observation() {
    case "$EFFECTIVE" in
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
        compiling-under-admission-queue)
            emit "observation=compiling-under-admission-queue detail=a compilation was launched while admission waits were observed; no completed artefact was seen"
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
}

# Print the bounded notes for an unfinished or disagreeing run.
print_notes() {
    if [ "$phase" = running ]; then
        emit "note=record-was-not-finalized"
    fi
    if [ "$INCONSISTENT" = true ]; then
        emit "note=record-and-nextest-status-disagree"
        emit "note=record-covers-the-prewarm-test-only"
    fi
}

record=${1:-}
status=${2:-unknown}

# A non-numeric status is not a Nextest exit code; treat it as unknown rather
# than letting it compare equal to zero in a later test.
case "$status" in
    '' | *[!0-9]*) status=unknown ;;
    *) [ "${#status}" -le 3 ] || status=unknown ;;
esac

[ -n "$record" ] || unavailable no-record-path
[ -f "$record" ] || unavailable missing

parsed=$(parse_record "$record") || unavailable malformed

IFS='|' read -r schema phase outcome classification admission without_depth peak \
    lock compiling baseline observed completed since_artefact complete elapsed \
    exit_status updated <<EOF
$parsed
EOF

# A running record whose last update is old means publication stopped long
# before this summary ran; the counts no longer describe the end of the run.
if [ "$phase" = running ]; then
    if ! now=$(resolve_now); then
        unavailable clock
    fi
    if [ "$now" -lt "$updated" ]; then
        unavailable stale
    fi
    age=$((now - updated))
    if [ "$age" -gt "$STALE_SECONDS" ]; then
        unavailable stale
    fi
fi

classify_summary
render_summary
render_observation
print_notes

snapshot
exit 0