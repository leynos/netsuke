r"""Prove a pull-request rehearsal reaches manifest verification.

GitHub starts a ``pull_request`` workflow on a synthetic merge commit, so the
run's ``GITHUB_SHA`` is ``refs/pull/N/merge`` while the run's own ``head_sha``
is the pull request's head commit. The gate compares the run's reported head
with ``GITHUB_SHA``, so before this exception every rehearsal failed with
``candidate_mismatch`` before it read a manifest, and no pull request ever
exercised evidence verification.

What the exception must not become is a weaker publication check. The expected
run head changes for exactly one shape of run -- event ``pull_request`` with
enforcement exactly ``false`` -- and the candidate identity, the fetch, the
evidence comparison, and the published ``candidate-commit`` stay bound to
``GITHUB_SHA`` on every run. Two enforcing cases pin that: a publishing run
supplied with a pull request head still compares ``GITHUB_SHA``, so a head that
merely happens to equal the run's own would not admit anything a tag push would
not.

Example (run from the repository root)::

    PYTHONPATH=scripts uv run --no-project --python 3.14 \
        --with pytest==9.0.2 --with hypothesis==6.151.9 \
        --with 'cmd-mox==0.2.0' --with 'cuprum==0.1.0' --with 'cyclopts==4.25.3' \
        python -m pytest \
        scripts/tests/test_release_admission_pull_request_head.py \
        -c /dev/null --rootdir=. -p no:cacheprovider
"""

import typing as typ

from release_admission_test_scenarios import MISMATCHED_REVISION, answer_run_head
from release_admission_test_support import (
    ATTRIBUTED,
    EVIDENCE_DIGEST_VARIABLE,
    FETCH_ARGUMENTS,
    METRICS_VALIDATOR,
    REHEARSAL_COMMIT_QUERY,
    RELEASE_TAG,
    REVISION,
    RUN_QUERY,
    Boundaries,
    install_boundaries,
    run_gate,
)

if typ.TYPE_CHECKING:
    import pathlib

    from cmd_mox import CmdMox

pytest_plugins = ("cmd_mox.pytest_plugin",)

EVENT_NAME_VARIABLE = "GITHUB_EVENT_NAME"
PULL_REQUEST_HEAD_VARIABLE = "NETSUKE_RELEASE_ADMISSION_PULL_REQUEST_HEAD"
ENFORCE_VARIABLE = "NETSUKE_RELEASE_ADMISSION_ENFORCE"
TAG_VARIABLE = "NETSUKE_RELEASE_ADMISSION_TAG"

#: The pull request's head commit, which no run's ``GITHUB_SHA`` reports: on a
#: pull request that is the synthetic merge commit ``REVISION`` stands for.
PULL_REQUEST_HEAD = "c" * 40


def _pull_request_environment(
    *, enforce: bool = False, head: str = PULL_REQUEST_HEAD
) -> dict[str, str]:
    """Return the environment one pull-request run is started with.

    Returns
    -------
    dict[str, str]
        The event, the head the workflow step supplies, and — for an enforcing
        run — the tag and producer attribution publication requires.
    """
    environment = {
        EVENT_NAME_VARIABLE: "pull_request",
        PULL_REQUEST_HEAD_VARIABLE: head,
        ENFORCE_VARIABLE: "true" if enforce else "false",
    }
    if enforce:
        # The workflow's interim producer block is exercised elsewhere; here an
        # enforcing run receives the digest the producer job would publish, so
        # the case tests the expected run head rather than attribution.
        environment[TAG_VARIABLE] = RELEASE_TAG
        environment[EVIDENCE_DIGEST_VARIABLE] = ATTRIBUTED
    return environment


def _assert_candidate_identity_is_unchanged(
    boundaries: Boundaries, outputs: dict[str, str]
) -> None:
    """Assert every candidate-bound boundary still names ``GITHUB_SHA``.

    The expected run head is one comparison. The commit query, the bounded
    fetch, and the published candidate must all stay the revision the run is
    releasing, because the publication jobs compare that output with
    ``github.sha`` and a rehearsal's own commit is not what a release admits.
    """
    assert boundaries.git.calls == [list(FETCH_ARGUMENTS)], (
        "the fetch must still name GITHUB_SHA, not the pull request's head"
    )
    assert outputs["candidate-commit"] == REVISION, (
        "the published candidate must still be GITHUB_SHA"
    )


def test_a_pull_request_rehearsal_admits_its_own_run_head(
    cmd_mox: CmdMox,
    tmp_path: pathlib.Path,
) -> None:
    """Verify the rehearsal compares the run with the pull request's head.

    Notes
    -----
    The default GitHub double answers the run lookup with the child's own
    ``GITHUB_SHA``, which is what a pull-request run's API answer is *not*. The
    query is therefore answered with the pull request's head instead, so a gate
    that still compared ``GITHUB_SHA`` would refuse this run and the case would
    fail rather than pass by coincidence.

    Reaching manifest verification is the point: the gate must return success,
    every one of the five operations must run, and the evidence must be the
    thing that decided the outcome.
    """
    boundaries = install_boundaries(cmd_mox)
    boundaries.gh.wraps(answer_run_head(PULL_REQUEST_HEAD))
    run = run_gate(
        cmd_mox,
        tmp_path,
        evidence_state="fresh",
        extra_environment=_pull_request_environment(),
    )

    assert run.result.returncode == 0, run.result.stderr
    METRICS_VALIDATOR.validate_metrics(run.metrics)
    METRICS_VALIDATOR.validate_traces(run.traces)
    assert boundaries.gh.calls == [
        list(REHEARSAL_COMMIT_QUERY),
        list(RUN_QUERY),
    ], "the rehearsal must reach both admission queries"
    _assert_candidate_identity_is_unchanged(boundaries, run.outputs)
    assert run.outputs["gate-outcome"] == "success", (
        "a rehearsal whose run head is its pull request's head must admit"
    )
    assert run.outputs["enforcement"] == "false", (
        "the rehearsal must report the mode it observed in"
    )


def test_a_pull_request_rehearsal_still_reports_missing_evidence(
    cmd_mox: CmdMox,
    tmp_path: pathlib.Path,
) -> None:
    """Verify the exception moves the run past the head check, not past evidence.

    Notes
    -----
    This is the outcome the issue is about: before the exception, a rehearsal
    whose producer had written nothing reported ``candidate_mismatch`` — a
    statement about the event — rather than ``missing_evidence``, which is a
    statement about the evidence. The category is what distinguishes the two,
    so it is asserted rather than the exit status alone.
    """
    boundaries = install_boundaries(cmd_mox)
    boundaries.gh.wraps(answer_run_head(PULL_REQUEST_HEAD))
    run = run_gate(
        cmd_mox,
        tmp_path,
        evidence_state="missing",
        extra_environment=_pull_request_environment(),
    )

    assert run.result.returncode == 0, (
        "an observation must exit successfully even when it refuses"
    )
    METRICS_VALIDATOR.validate_metrics(run.metrics)
    METRICS_VALIDATOR.validate_traces(run.traces)
    assert run.outputs["gate-error-category"] == "missing_evidence", (
        "the rehearsal's outcome must report the evidence it lacks, not the event"
    )
    _assert_candidate_identity_is_unchanged(boundaries, run.outputs)


def test_a_pull_request_rehearsal_refuses_a_run_started_elsewhere(
    cmd_mox: CmdMox,
    tmp_path: pathlib.Path,
) -> None:
    """Verify the rehearsal still refuses a run whose head is neither commit.

    Notes
    -----
    The exception widens which commit is expected; it does not remove the
    comparison. A run started on an unrelated commit must remain a candidate
    mismatch, and the head the case answers with is chosen to differ from both
    ``GITHUB_SHA`` and the pull request's head, so neither comparison would
    accept it.
    """
    boundaries = install_boundaries(cmd_mox)
    boundaries.gh.wraps(answer_run_head(MISMATCHED_REVISION))
    run = run_gate(
        cmd_mox,
        tmp_path,
        evidence_state="fresh",
        extra_environment=_pull_request_environment(),
    )

    assert run.outputs["gate-error-category"] == "candidate_mismatch", (
        "a run whose head is neither GITHUB_SHA nor the pull request's head "
        "must still be refused as another run's evidence"
    )
    _assert_candidate_identity_is_unchanged(boundaries, run.outputs)


def test_an_enforcing_pull_request_run_still_compares_github_sha(
    cmd_mox: CmdMox,
    tmp_path: pathlib.Path,
) -> None:
    """Verify the exception never widens an enforcing run's comparison.

    Notes
    -----
    The case configures an enforcing pull-request run whose API answer is the
    pull request's head. If enforcement selected that head, the run would
    succeed; a publishing run must not, because its write jobs compare the
    published candidate with ``github.sha``. The refusal is therefore the
    assertion, and it is what keeps the rehearsal path from becoming a
    publication path.
    """
    boundaries = install_boundaries(cmd_mox)
    boundaries.gh.wraps(answer_run_head(PULL_REQUEST_HEAD))
    run = run_gate(
        cmd_mox,
        tmp_path,
        evidence_state="fresh",
        extra_environment=_pull_request_environment(enforce=True),
    )

    assert run.result.returncode == 1, "an enforcing refusal must fail the step"
    METRICS_VALIDATOR.validate_metrics(run.metrics)
    METRICS_VALIDATOR.validate_traces(run.traces)
    assert run.outputs["gate-error-category"] == "candidate_mismatch", (
        "an enforcing run must compare the run head with GITHUB_SHA"
    )
    assert run.outputs["enforcement"] == "true", (
        "the refusal must report the mode the run actually enforced in"
    )
    _assert_candidate_identity_is_unchanged(boundaries, run.outputs)


def test_a_non_pull_request_run_ignores_a_supplied_pull_request_head(
    cmd_mox: CmdMox,
    tmp_path: pathlib.Path,
) -> None:
    """Verify a tag push compares ``GITHUB_SHA`` even when a head is present.

    Notes
    -----
    The head is supplied as an existing value rather than omitted, so a gate
    that selected it for any run carrying one would refuse this push. The
    control is the same run without the head: both must admit the candidate, so
    the head is shown to be inert rather than merely harmless when absent.
    """
    boundaries = install_boundaries(cmd_mox)
    run = run_gate(
        cmd_mox,
        tmp_path,
        evidence_state="fresh",
        extra_environment={
            EVENT_NAME_VARIABLE: "push",
            PULL_REQUEST_HEAD_VARIABLE: PULL_REQUEST_HEAD,
        },
    )

    assert run.result.returncode == 0, run.result.stderr
    METRICS_VALIDATOR.validate_metrics(run.metrics)
    METRICS_VALIDATOR.validate_traces(run.traces)
    assert run.outputs["gate-outcome"] == "success", (
        "a push must compare the run head with GITHUB_SHA whatever else it carries"
    )
    _assert_candidate_identity_is_unchanged(boundaries, run.outputs)


def test_a_non_pull_request_run_refuses_a_run_started_on_the_head(
    cmd_mox: CmdMox,
    tmp_path: pathlib.Path,
) -> None:
    """Verify a push compares ``GITHUB_SHA``, not the head it carries.

    Notes
    -----
    The API answer here is the pull request's head rather than the revision,
    so a gate that selected a supplied head for any run would admit this push.
    The refusal is what proves the head is inert: the success control above
    would pass whether or not the head were consulted.
    """
    boundaries = install_boundaries(cmd_mox)
    boundaries.gh.wraps(answer_run_head(PULL_REQUEST_HEAD))
    run = run_gate(
        cmd_mox,
        tmp_path,
        evidence_state="fresh",
        extra_environment={
            EVENT_NAME_VARIABLE: "push",
            PULL_REQUEST_HEAD_VARIABLE: PULL_REQUEST_HEAD,
        },
    )

    assert run.outputs["gate-error-category"] == "candidate_mismatch", (
        "a push whose run head is the pull request's head must be refused"
    )
    _assert_candidate_identity_is_unchanged(boundaries, run.outputs)
