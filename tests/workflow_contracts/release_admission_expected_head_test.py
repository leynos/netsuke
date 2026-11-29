"""Pin where the admission step's pull request head expression may appear.

The expected-run-head exception reads the pull request's own head commit, and
that expression is safe only where GitHub interpolates data: the admission
step's environment. A ``run`` block would execute it as shell source, a guard
would authorize on it, and an action input would hand it to code outside the
gate. These cases hold the committed workflow to the one permitted placement
and show each refusal firing on a mutant rather than trusting the reader.

Run via ``make test-workflow-contracts``.
"""

import copy

from release_admission_gate_contract import check_expected_head_placement
from release_write_authority_contract import (
    REQUIRED_GUARD_CLAUSES,
    check_write_guard,
)
from workflow_loading import RELEASE_WORKFLOW_PATH, load_workflow, require_mapping

HEAD_EXPRESSION = "${{ github.event.pull_request.head.sha }}"
ADMISSION_STEP = "Require release-admission evidence"


def test_the_pull_request_head_is_admission_step_environment_data_only() -> None:
    """Require the expression in exactly one step environment and nowhere else.

    Notes
    -----
    The admission step's environment is pinned as an exact mapping by
    ``release_admission_metrics_test``, so this case need only prove that no
    other field can carry the expression: a second environment key, a guard, a
    ``run`` block, or an action input is reported.
    """
    violations: list[str] = []

    check_expected_head_placement(load_workflow(RELEASE_WORKFLOW_PATH), violations)

    assert not violations, f"the head expression has an unsafe placement: {violations}"


def test_a_run_block_carrying_the_head_expression_is_reported() -> None:
    """Refuse a version that interpolates the head into shell source."""
    workflow = copy.deepcopy(load_workflow(RELEASE_WORKFLOW_PATH))
    step = _admission_step(workflow)
    step["run"] = f"echo '{HEAD_EXPRESSION}'"
    violations: list[str] = []

    check_expected_head_placement(workflow, violations)

    assert any("run" in violation for violation in violations), (
        f"a run block carrying the head expression must be reported: {violations}"
    )


def test_a_second_environment_carrying_the_head_expression_is_reported() -> None:
    """Refuse a second environment that would be a second authority."""
    workflow = copy.deepcopy(load_workflow(RELEASE_WORKFLOW_PATH))
    job = require_mapping(
        require_mapping(workflow.get("jobs"), "release.jobs").get("metadata"),
        "release job metadata",
    )
    environment = job.setdefault("env", {})
    assert isinstance(environment, dict), "the metadata job must hold an env mapping"
    environment["UNEXPECTED_HEAD"] = HEAD_EXPRESSION
    violations: list[str] = []

    check_expected_head_placement(workflow, violations)

    assert any("UNEXPECTED_HEAD" in violation for violation in violations), (
        f"a second environment carrying the head must be reported: {violations}"
    )


def test_a_write_guard_reading_the_head_expression_is_reported() -> None:
    """Refuse a write guard authorized by the pull request's own commit.

    Notes
    -----
    Every required clause is present, so the finding can only be the added
    reference: a guard that reads the pull request's head would start a write
    job on a commit the gate never admitted as the candidate.
    """
    guard = " && ".join(REQUIRED_GUARD_CLAUSES) + (
        " && github.event.pull_request.head.sha == github.sha"
    )
    violations: list[str] = []

    check_write_guard("publish-packages", {"if": guard}, violations)

    assert any("pull_request.head.sha" in violation for violation in violations), (
        f"a write guard reading the pull request head must be reported: {violations}"
    )


def _admission_step(workflow: dict[str, object]) -> dict[str, object]:
    """Return the admission job's gate step from *workflow*.

    Returns
    -------
    dict[str, object]
        The mutable step mapping the mutant rewrites.
    """
    jobs = require_mapping(workflow.get("jobs"), "release.jobs")
    job = require_mapping(
        jobs.get("release-admission-canaries"), "release-admission-canaries"
    )
    steps = job.get("steps")
    assert isinstance(steps, list), "the admission job must declare steps"
    return next(
        step
        for step in (require_mapping(item, "admission step") for item in steps)
        if step.get("name") == ADMISSION_STEP
    )
