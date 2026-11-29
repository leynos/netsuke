"""Decide which commit a workflow run must report before admission proceeds.

The gate asks the GitHub API which commit the run named by ``GITHUB_RUN_ID``
started on, and evidence produced by one run cannot admit another. On a
publishing run, a tag push, or any other trigger, the answer must be
``GITHUB_SHA``: that is the candidate under release, and the write guards
compare the published candidate with ``github.sha``.

A ``pull_request`` run is the one exception, and it is an exception about
*identity* rather than about permission. GitHub starts a pull-request workflow
on a synthetic merge commit, so ``GITHUB_SHA`` identifies the merge commit that
``refs/pull/N/merge`` names while the run's own ``head_sha`` is the pull
request's head commit. Comparing the two would fail every rehearsal with
``candidate_mismatch`` before the gate read a manifest, so the rehearsal would
never exercise evidence verification at all.

:func:`expected_run_head` therefore selects the pull request's head for exactly
one shape of run -- event ``pull_request`` with enforcement exactly ``false`` --
and returns the candidate revision for every other run, including every
enforcing one. The answer is total but may refuse: an unusable head returns
``None`` rather than falling back to ``GITHUB_SHA``, because a silent fallback
would turn a wiring fault into a ``candidate_mismatch`` that reads as an
evidence failure. :class:`~.gate.Gate` turns that ``None`` into the gate's
ordinary ``failure``/``unknown`` configuration refusal before any operation
runs.

Nothing here decides candidate identity, publication authority, or producer
trust. ``GITHUB_SHA`` remains the candidate for the commit query, the fetch,
the evidence comparison, and the published ``candidate-commit``; the pull
request's head is used for one equality comparison with the run's ``head_sha``
and reaches no output, record, or trace.
"""

import re

from . import policy

#: The one event whose run reports something other than ``GITHUB_SHA``.
PULL_REQUEST_EVENT = "pull_request"

#: The full object ID a pull request's head must be: lowercase hexadecimal at
#: the SHA-1 width GitHub reports for ``github.event.pull_request.head.sha``.
#: The value is an expected identity rather than a published one, so it is
#: narrower than :func:`~.policy.publishable_revision` on purpose: a value of
#: another width, a case variant, padding, or a trailing newline is a wiring
#: fault, not a revision to compare.
_PULL_REQUEST_HEAD = re.compile(r"[0-9a-f]{40}")


def is_pull_request_head(value: str) -> bool:
    r"""Return whether *value* is the full object ID a pull request's head is.

    An empty string is what the workflow expression renders when the run carries
    no pull-request payload, so it is *not* a head: a permitted rehearsal that
    reaches the comparison without one is refused rather than compared with
    ``GITHUB_SHA``.

    Returns
    -------
    bool
        Whether the value is exactly 40 lowercase hexadecimal characters.

    Examples
    --------
    >>> is_pull_request_head("0" * 40)
    True
    >>> is_pull_request_head("0" * 40 + "\n"), is_pull_request_head("A" * 40)
    (False, False)
    """
    return _PULL_REQUEST_HEAD.fullmatch(value) is not None


def is_observation_rehearsal(event_name: str, enforcement: str) -> bool:
    """Return whether the run is a non-enforcing pull-request rehearsal.

    Both spellings must be exact. ``pull_request_target`` and a differently
    cased event are other events with other payloads and other risks, and an
    enforcement mode of ``TRUE``, `` true ``, or the empty string is not the
    observation mode the gate accepts; the gate's own mode check refuses those
    values separately. Reading them as a rehearsal here would select a head for
    a run the gate had already refused.

    Returns
    -------
    bool
        Whether both values name the one permitted rehearsal shape.

    Examples
    --------
    >>> is_observation_rehearsal("pull_request", "false")
    True
    >>> is_observation_rehearsal("push", "false")
    False
    """
    return (
        event_name == PULL_REQUEST_EVENT
        and enforcement == policy.ADMISSION_OBSERVATION_MODE
    )


def expected_run_head(
    *,
    event_name: str,
    enforcement: str,
    revision: str,
    pull_request_head: str,
) -> str | None:
    """Return the commit the workflow run must report, or ``None`` to refuse.

    A nonempty head that is not a full object ID is refused whatever the run is:
    it cannot have come from ``github.event.pull_request.head.sha``, so accepting
    or ignoring it would hide a broken workflow expression. An empty head is
    accepted for every run except a non-enforcing pull-request rehearsal, where
    it would leave the comparison with no expected value at all; that run is
    refused rather than silently compared against ``GITHUB_SHA``.

    ``revision`` is always ``GITHUB_SHA``. It is returned unchanged for every
    enforcing run and every non-pull-request run, which is what keeps the
    publication check exactly as strong as it was: only the non-enforcing
    rehearsal compares a different commit, and a rehearsal cannot publish.

    Returns
    -------
    str | None
        The expected run head, or ``None`` when the supplied context is refused.

    Examples
    --------
    >>> expected_run_head(
    ...     event_name="pull_request",
    ...     enforcement="false",
    ...     revision="a" * 40,
    ...     pull_request_head="b" * 40,
    ... ) == "b" * 40
    True
    >>> expected_run_head(
    ...     event_name="pull_request",
    ...     enforcement="true",
    ...     revision="a" * 40,
    ...     pull_request_head="b" * 40,
    ... ) == "a" * 40
    True
    >>> expected_run_head(
    ...     event_name="pull_request",
    ...     enforcement="false",
    ...     revision="a" * 40,
    ...     pull_request_head="",
    ... ) is None
    True
    """
    if pull_request_head and not is_pull_request_head(pull_request_head):
        return None
    if is_observation_rehearsal(event_name, enforcement):
        return pull_request_head or None
    return revision


def classify_run_head(
    head_revision: str, expected_revision: str
) -> policy.Classification:
    """Classify the commit a workflow-run lookup reported against the expected one.

    The gate asks the API for the run named by ``GITHUB_RUN_ID`` and requires
    that run's head to *be* the commit this run must report. Evidence produced
    by one run cannot admit another, so a difference here is a candidate
    mismatch rather than an API fault: the lookup succeeded and answered a
    different question.

    ``expected_revision`` is ``GITHUB_SHA`` for every enforcing run and every
    non-pull-request run. Only a non-enforcing ``pull_request`` rehearsal
    expects the pull request's own head, because on that run ``GITHUB_SHA`` is
    the synthetic merge commit the run never started on. The publication guards
    still compare the published candidate with ``github.sha``, so the
    rehearsal's exception cannot admit anything.

    Returns
    -------
    policy.Classification
        Success when the run's head is the expected commit, otherwise a
        candidate mismatch.

    Examples
    --------
    >>> classify_run_head("abc", "abc").outcome
    <Outcome.SUCCESS: 'success'>
    >>> classify_run_head("def", "abc").error_category
    <ErrorCategory.CANDIDATE_MISMATCH: 'candidate_mismatch'>
    """
    if head_revision == expected_revision:
        return policy.Classification(policy.Outcome.SUCCESS, policy.ErrorCategory.NONE)
    return policy.Classification(
        policy.Outcome.FAILURE, policy.ErrorCategory.CANDIDATE_MISMATCH
    )
