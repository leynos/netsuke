"""Prove a refused release-admission configuration stops before any operation.

Each case supplies an out-of-contract configuration value and asserts on what
the production boundary saw: the gate fails closed, emits only its own failure
metric, publishes the fixed ``unknown`` category, and never reaches the GitHub,
Git, or clock adapters. The runtime and failure-path metrics live in
``test_release_admission_metric_failures``.

Example (run from the repository root)::

    PYTHONPATH=scripts uv run --no-project --python 3.14 \
        --with pytest==9.0.2 --with hypothesis==6.151.9 \
        --with 'cmd-mox==0.2.0' --with 'cuprum==0.1.0' --with 'cyclopts==4.25.3' \
        python -m pytest scripts/tests/test_release_admission_invalid_configuration.py \
        -c /dev/null --rootdir=. -p no:cacheprovider
"""

import typing as typ

import pytest
from release_admission_test_support import (
    CLOCK_ARGUMENTS,
    METRICS_VALIDATOR,
    RELEASE_TAG,
    AdaptedBoundaries,
    install_adapted,
    run_gate,
)

if typ.TYPE_CHECKING:
    import pathlib

    from cmd_mox import CmdMox

pytest_plugins = ("cmd_mox.pytest_plugin",)

#: A refused configuration emits exactly one metric: the gate's own.
INVALID_CONFIGURATION_METRICS = [
    {
        "name": "netsuke_release_admission_gate_total",
        "labels": {"outcome": "failure", "error_category": "unknown"},
        "value": 1,
    }
]
#: Its traces stop after the gate record, because no operation ever ran.
INVALID_CONFIGURATION_TRACE_SIGNATURES = [
    ("gate_complete", "verify_evidence", "failure", "unknown"),
    ("workflow_output_delivery", "verify_evidence", "success", "none"),
    ("trace_delivery", "verify_evidence", "success", "none"),
]

EVENT_NAME_VARIABLE = "GITHUB_EVENT_NAME"
PULL_REQUEST_HEAD_VARIABLE = "NETSUKE_RELEASE_ADMISSION_PULL_REQUEST_HEAD"
PULL_REQUEST_HEAD = "b" * 40

#: Every state of the expected-run-head inputs the gate must refuse. ``None``
#: removes the variable and the empty string exports it empty; the malformed
#: values cover a case variant, the wrong width on either side, padding, and a
#: trailing newline. All but the last are supplied to a non-enforcing pull
#: request, where a missing head is refused as well; the last is supplied to a
#: push, because a nonempty malformed head is refused on every run.
INVALID_RUN_HEAD_STATES = [
    pytest.param("pull_request", None, id="pull-request-head-unset"),
    pytest.param("pull_request", "", id="pull-request-head-empty"),
    pytest.param("pull_request", "B" * 40, id="pull-request-head-uppercase"),
    pytest.param("pull_request", "b" * 39, id="pull-request-head-short"),
    pytest.param("pull_request", "c" * 64, id="pull-request-head-64-characters"),
    pytest.param(
        "pull_request", f" {PULL_REQUEST_HEAD} ", id="pull-request-head-padded"
    ),
    pytest.param(
        "pull_request", f"{PULL_REQUEST_HEAD}\n", id="pull-request-head-newline"
    ),
    pytest.param("push", "not-a-revision", id="push-head-malformed"),
]


def _trace_signature(trace: dict[str, object]) -> tuple[object, ...]:
    """Return the bounded fields that identify one trace record."""
    return tuple(
        trace[field] for field in ("event", "operation", "outcome", "error_category")
    )


def _assert_unreachable_boundaries(
    adapted: AdaptedBoundaries, expected_clock_calls: int
) -> None:
    """Assert no admission operation ran, but the clock still reached its double."""
    assert adapted.gh.calls == [], (
        "a refused configuration must not reach the GitHub adapter"
    )
    assert adapted.git.calls == [], (
        "a refused configuration must not reach the Git adapter"
    )
    assert len(adapted.clock.calls) == expected_clock_calls, (
        "a refused configuration must not read the clock for any operation"
    )
    assert {tuple(call) for call in adapted.clock.calls} <= {CLOCK_ARGUMENTS}, (
        "every clock call must carry the Python monotonic program"
    )


@pytest.mark.parametrize(
    ("setting", "value"),
    [
        pytest.param(
            "NETSUKE_RELEASE_ADMISSION_OPERATION_TIMEOUT_SECONDS",
            "0",
            id="timeout-seconds-0",
        ),
        pytest.param(
            "NETSUKE_RELEASE_ADMISSION_OPERATION_TIMEOUT_SECONDS",
            "301",
            id="timeout-seconds-301",
        ),
        pytest.param(
            "NETSUKE_RELEASE_ADMISSION_OPERATION_TIMEOUT_SECONDS",
            "not-a-number",
            id="timeout-seconds-not-a-number",
        ),
        pytest.param("NETSUKE_RELEASE_ADMISSION_ENFORCE", "", id="enforce-empty"),
        pytest.param("NETSUKE_RELEASE_ADMISSION_ENFORCE", "False", id="enforce-False"),
        pytest.param(
            "NETSUKE_RELEASE_ADMISSION_ENFORCE", "observe", id="enforce-observe"
        ),
        pytest.param(
            "NETSUKE_RELEASE_ADMISSION_MAX_EVIDENCE_AGE_SECONDS",
            "0",
            id="max-age-zero",
        ),
        pytest.param(
            "NETSUKE_RELEASE_ADMISSION_MAX_EVIDENCE_AGE_SECONDS",
            "604801",
            id="max-age-past-the-week",
        ),
        pytest.param(
            "NETSUKE_RELEASE_ADMISSION_MAX_EVIDENCE_AGE_SECONDS",
            "0604800",
            id="max-age-leading-zero",
        ),
        pytest.param(
            "NETSUKE_RELEASE_ADMISSION_MAX_EVIDENCE_AGE_SECONDS",
            "1000000",
            id="max-age-too-many-digits",
        ),
        pytest.param(
            "NETSUKE_RELEASE_ADMISSION_MAX_EVIDENCE_AGE_SECONDS",
            "٨٦٤٠٠",
            id="max-age-non-ascii-digits",
        ),
    ],
)
def test_invalid_configuration_fails_before_running_admission_operations(
    cmd_mox: CmdMox,
    tmp_path: pathlib.Path,
    setting: str,
    value: str,
) -> None:
    """Verify invalid configuration fails before any external command runs.

    Parameters
    ----------
    cmd_mox
        Active controller whose shims stand in for every adapter.
    tmp_path
        Isolated output directory for the gate.
    setting
        Closed configuration input that receives an invalid value.
    value
        Out-of-contract configuration value supplied to the gate.

    Notes
    -----
    Early validation must still emit valid gate metrics, traces, and workflow
    outputs while preventing every external admission operation. The clock
    adapter is redirected at a double here, so its absence is observed rather
    than assumed from a name the gate would never resolve anyway.
    """
    adapted = install_adapted(cmd_mox)
    run = run_gate(
        cmd_mox,
        tmp_path,
        evidence_state="fresh",
        extra_environment={**adapted.variables(cmd_mox), setting: value},
    )

    assert run.result.returncode != 0, "invalid configuration must fail closed"
    _assert_unreachable_boundaries(adapted, expected_clock_calls=0)
    METRICS_VALIDATOR.validate_metrics(run.metrics)
    METRICS_VALIDATOR.validate_traces(run.traces)
    assert run.metrics == INVALID_CONFIGURATION_METRICS, (
        "invalid configuration must emit only the fixed failure gate metric"
    )
    assert run.outputs["gate-outcome"] == "failure", (
        "invalid configuration must publish failure"
    )
    assert run.outputs["gate-error-category"] == "unknown", (
        "invalid configuration must publish the fixed unknown category"
    )
    assert [_trace_signature(trace) for trace in run.traces] == (
        INVALID_CONFIGURATION_TRACE_SIGNATURES
    ), "early configuration failure must retain the bounded trace hand-off sequence"


@pytest.mark.parametrize(("event_name", "head"), INVALID_RUN_HEAD_STATES)
def test_an_unusable_run_head_is_refused_before_any_operation(
    cmd_mox: CmdMox,
    tmp_path: pathlib.Path,
    event_name: str,
    head: str | None,
) -> None:
    """Verify a rehearsal with no usable head fails closed before every effect.

    Parameters
    ----------
    cmd_mox
        Active controller whose shims stand in for every adapter.
    tmp_path
        Isolated output directory for the gate.
    event_name
        The event the run is supplied with.
    head
        The pull request head value, or ``None`` to remove the variable.

    Notes
    -----
    This is the one refusal that has no fallback: substituting ``GITHUB_SHA``
    for a missing head would make a permitted rehearsal report
    ``candidate_mismatch``, which reads as an evidence problem and never reaches
    the manifest. A malformed head is refused on every run because it cannot
    have come from ``github.event.pull_request.head.sha``, so ignoring it would
    hide a broken workflow expression.

    The gate classifies the refusal as ``failure``/``unknown`` and raises it
    before any admission operation, so no adapter is reached, exactly one gate
    metric is written, and the bounded trace hand-off is unchanged.
    """
    adapted = install_adapted(cmd_mox)
    run = run_gate(
        cmd_mox,
        tmp_path,
        evidence_state="fresh",
        extra_environment={
            **adapted.variables(cmd_mox),
            EVENT_NAME_VARIABLE: ENFORCING_HEAD_EVENT,
            PULL_REQUEST_HEAD_VARIABLE: head,
        },
    )

    assert run.result.returncode == 1, (
        "an unusable expected run head must fail the configuration check"
    )
    _assert_unreachable_boundaries(adapted, expected_clock_calls=0)
    METRICS_VALIDATOR.validate_metrics(run.metrics)
    METRICS_VALIDATOR.validate_traces(run.traces)
    assert run.metrics == INVALID_CONFIGURATION_METRICS, (
        "an unusable expected run head must emit only the fixed failure metric"
    )
    assert run.outputs["gate-outcome"] == "failure", (
        "an unusable expected run head must publish failure"
    )
    assert run.outputs["gate-error-category"] == "unknown", (
        "an unusable expected run head must publish the fixed unknown category"
    )
    assert [_trace_signature(trace) for trace in run.traces] == (
        INVALID_CONFIGURATION_TRACE_SIGNATURES
    ), "the refusal must retain the bounded trace hand-off sequence"


@pytest.mark.parametrize(
    "value",
    [
        pytest.param("0", id="zero"),
        pytest.param("604801", id="past-the-week"),
    ],
)
def test_an_invalid_evidence_age_fails_an_enforcing_run_before_any_operation(
    cmd_mox: CmdMox,
    tmp_path: pathlib.Path,
    value: str,
) -> None:
    """Verify an enforcing run refuses an out-of-contract evidence bound.

    Parameters
    ----------
    cmd_mox
        Active controller whose shims stand in for every adapter.
    tmp_path
        Isolated output directory for the gate.
    value
        Out-of-contract maximum evidence age supplied to the gate.

    Notes
    -----
    The bound is what keeps a stale manifest out of an enforcing run, so a
    value outside the contract must stop the run before any admission
    operation. ``0`` is not a bound at all, and one second past a week is past
    the largest bound the gate accepts; neither may be read as "unbounded".
    Enforcement is set explicitly so the refusal cannot be an observation-mode
    success.
    """
    adapted = install_adapted(cmd_mox)
    run = run_gate(
        cmd_mox,
        tmp_path,
        evidence_state="fresh",
        extra_environment={
            **adapted.variables(cmd_mox),
            "NETSUKE_RELEASE_ADMISSION_ENFORCE": "true",
            # An enforcing run must name the tag it admits, or configuration
            # resolution refuses it before the bound is ever consulted.
            "NETSUKE_RELEASE_ADMISSION_TAG": RELEASE_TAG,
            "NETSUKE_RELEASE_ADMISSION_MAX_EVIDENCE_AGE_SECONDS": value,
        },
    )

    assert run.result.returncode == 1, "an invalid evidence bound must exit 1"
    _assert_unreachable_boundaries(adapted, expected_clock_calls=0)
    METRICS_VALIDATOR.validate_metrics(run.metrics)
    METRICS_VALIDATOR.validate_traces(run.traces)
    assert run.metrics == INVALID_CONFIGURATION_METRICS, (
        "an invalid evidence bound must emit only the fixed failure gate metric"
    )
    assert run.outputs["gate-outcome"] == "failure", (
        "an invalid evidence bound must publish failure"
    )
    assert run.outputs["gate-error-category"] == "unknown", (
        "an invalid evidence bound must publish the fixed unknown category"
    )


#: The malformed heads an enforcing run must refuse. A missing or empty head is
#: permitted on an enforcing run, because that run compares ``GITHUB_SHA``; only
#: a nonempty value that cannot have come from the workflow is refused.
MALFORMED_RUN_HEADS = [
    pytest.param("B" * 40, id="enforcing-head-uppercase"),
    pytest.param("b" * 39, id="enforcing-head-short"),
    pytest.param(f"{PULL_REQUEST_HEAD}\n", id="enforcing-head-newline"),
]

#: Every malformed head is supplied to a pull request, where the value is
#: inert for the comparison and refused only for its shape.
ENFORCING_HEAD_EVENT = "pull_request"


@pytest.mark.parametrize("head", MALFORMED_RUN_HEADS)
def test_an_enforcing_run_refuses_a_malformed_head_before_any_operation(
    cmd_mox: CmdMox,
    tmp_path: pathlib.Path,
    head: str,
) -> None:
    """Verify an enforcing run refuses a malformed head, not just a rehearsal.

    Parameters
    ----------
    cmd_mox
        Active controller whose shims stand in for every adapter.
    tmp_path
        Isolated output directory for the gate.
    head
        The malformed pull request head value.

    Notes
    -----
    An enforcing run compares the run head with ``GITHUB_SHA`` whatever the
    event, so a pull request head is inert there. A *malformed* head is still
    refused, because it cannot have come from the workflow's expression and
    accepting it would hide a broken one. The enforcing prerequisites are
    supplied so the refusal cannot be an unset-tag or unset-evidence failure.
    """
    adapted = install_adapted(cmd_mox)
    run = run_gate(
        cmd_mox,
        tmp_path,
        evidence_state="fresh",
        extra_environment={
            **adapted.variables(cmd_mox),
            "NETSUKE_RELEASE_ADMISSION_ENFORCE": "true",
            "NETSUKE_RELEASE_ADMISSION_TAG": RELEASE_TAG,
            EVENT_NAME_VARIABLE: ENFORCING_HEAD_EVENT,
            PULL_REQUEST_HEAD_VARIABLE: head,
        },
    )

    assert run.result.returncode == 1, (
        "an enforcing run with a malformed head must fail closed"
    )
    _assert_unreachable_boundaries(adapted, expected_clock_calls=0)
    METRICS_VALIDATOR.validate_metrics(run.metrics)
    METRICS_VALIDATOR.validate_traces(run.traces)
    assert run.metrics == INVALID_CONFIGURATION_METRICS, (
        "the refusal must emit only the fixed failure gate metric"
    )
    assert run.outputs["gate-error-category"] == "unknown", (
        "the refusal must publish the fixed unknown category"
    )
