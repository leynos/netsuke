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

import pytest
from release_admission_head_placement import check_expected_head_placement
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


@pytest.mark.parametrize(
    "expression",
    [
        pytest.param(HEAD_EXPRESSION, id="dotted"),
        pytest.param("${{ github.event['pull_request'].head.sha }}", id="indexed"),
        pytest.param("${{ github.event.PULL_REQUEST.head.sha }}", id="uppercase"),
        pytest.param(
            "${{ github.event[format('{0}', 'pull_request')].head.sha }}",
            id="computed",
        ),
        pytest.param("${{ toJSON(github.event) }}", id="whole-event"),
        pytest.param("${{ github.event.*.head.sha }}", id="event-wildcard"),
        pytest.param("${{ github.*.pull_request.head.sha }}", id="context-wildcard"),
    ],
)
def test_a_run_block_carrying_the_head_expression_is_reported(
    expression: str,
) -> None:
    """Refuse a version that interpolates the head into shell source."""
    workflow = copy.deepcopy(load_workflow(RELEASE_WORKFLOW_PATH))
    step = _admission_step(workflow)
    step["run"] = f"echo '{expression}'"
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


def test_a_workflow_environment_carrying_the_head_expression_is_reported() -> None:
    """Refuse a workflow-level environment that reaches every job.

    Notes
    -----
    A value declared at the workflow root arrives in every job without
    appearing in any job or step, so a placement check that began at ``jobs``
    would miss it while the environment was still a second authority.
    """
    workflow = copy.deepcopy(load_workflow(RELEASE_WORKFLOW_PATH))
    workflow["env"] = {"UNEXPECTED_HEAD": "${{ github.event.PULL_REQUEST.head.sha }}"}
    violations: list[str] = []

    check_expected_head_placement(workflow, violations)

    assert any(
        "workflow.env.UNEXPECTED_HEAD" in violation for violation in violations
    ), f"a workflow environment carrying the head must be reported: {violations}"


def test_a_matrix_axis_carrying_the_head_expression_is_reported() -> None:
    """Refuse a payload read hidden in a strategy matrix.

    Notes
    -----
    A matrix axis is expanded into every included job and read through
    ``matrix``, so a value placed there leaves the fields an earlier contract
    enumerated. The recursive walk reports it by its own key path.
    """
    workflow = copy.deepcopy(load_workflow(RELEASE_WORKFLOW_PATH))
    job = require_mapping(
        require_mapping(workflow.get("jobs"), "release.jobs").get("metadata"),
        "release job metadata",
    )
    job["strategy"] = {"matrix": {"unexpected_head": [HEAD_EXPRESSION]}}
    violations: list[str] = []

    check_expected_head_placement(workflow, violations)

    assert any("matrix" in violation for violation in violations), (
        f"a matrix axis carrying the head must be reported: {violations}"
    )


def test_a_concurrency_group_carrying_the_head_expression_is_reported() -> None:
    """Refuse a payload read hidden in a concurrency group."""
    workflow = copy.deepcopy(load_workflow(RELEASE_WORKFLOW_PATH))
    workflow["concurrency"] = {"group": HEAD_EXPRESSION}
    violations: list[str] = []

    check_expected_head_placement(workflow, violations)

    assert any("concurrency" in violation for violation in violations), (
        f"a concurrency group carrying the head must be reported: {violations}"
    )


def test_an_expression_with_a_quoted_closing_delimiter_is_scanned_whole() -> None:
    """Refuse a payload read after a literal that contains the closer.

    Notes
    -----
    GitHub closes an expression at the first ``}}`` outside a single-quoted
    string, so a scanner that stopped inside the literal would see only
    ``${{ '}}`` and miss the read that follows it.
    """
    workflow = copy.deepcopy(load_workflow(RELEASE_WORKFLOW_PATH))
    workflow["env"] = {
        "UNEXPECTED_HEAD": "${{ '}}' && github.event.pull_request.head.sha }}"
    }
    violations: list[str] = []

    check_expected_head_placement(workflow, violations)

    assert any("UNEXPECTED_HEAD" in violation for violation in violations), (
        f"a read after a quoted closer must be reported: {violations}"
    )


def test_a_quoted_head_reference_is_fixed_text_not_a_read() -> None:
    """Accept a literal that merely spells the head path."""
    workflow = copy.deepcopy(load_workflow(RELEASE_WORKFLOW_PATH))
    workflow["env"] = {"UNEXPECTED_HEAD": "${{ 'github.event.pull_request.head.sha' }}"}
    violations: list[str] = []

    check_expected_head_placement(workflow, violations)

    assert not any("UNEXPECTED_HEAD" in violation for violation in violations), (
        f"a quoted head path must not be reported: {violations}"
    )


def test_a_job_output_carrying_the_head_expression_is_reported() -> None:
    """Refuse a job output that publishes the head to every dependent.

    Notes
    -----
    GitHub evaluates a job output expression in the job's own context, so a
    ``github`` reference there is interpolated rather than inert, and the value
    reaches every dependent job through ``needs``.
    """
    workflow = copy.deepcopy(load_workflow(RELEASE_WORKFLOW_PATH))
    job = require_mapping(
        require_mapping(workflow.get("jobs"), "release.jobs").get("metadata"),
        "release job metadata",
    )
    job["outputs"] = {"unexpected_head": HEAD_EXPRESSION}
    violations: list[str] = []

    check_expected_head_placement(workflow, violations)

    assert any(".outputs" in violation for violation in violations), (
        f"a job output carrying the head must be reported: {violations}"
    )


def test_a_step_output_named_pull_request_is_not_an_event_payload_read() -> None:
    """Accept a step output whose identifier merely contains pull_request.

    Notes
    -----
    Only a pull request property reached from the event payload is forbidden.
    An output owned by a step named ``pull_request`` is ordinary data, and a
    detector that matched any ``.pull_request`` segment would refuse it. The
    field also reads a *different* event property, so the two references must
    not be combined into one payload chain.
    """
    workflow = copy.deepcopy(load_workflow(RELEASE_WORKFLOW_PATH))
    step = _admission_step(workflow)
    step["run"] = (
        "echo '${{ github.event.action }} ${{ steps.pull_request.outputs.ready }}'"
    )
    violations: list[str] = []

    check_expected_head_placement(workflow, violations)

    assert not any("run" in violation for violation in violations), (
        f"separate event and step references must not be reported: {violations}"
    )


def test_a_reusable_workflow_input_carrying_the_head_expression_is_reported() -> None:
    """Refuse a job-level input that hands the head to another workflow.

    Notes
    -----
    A reusable-workflow job evaluates ``github`` expressions in its ``with``
    inputs and need not have steps at all, so the placement check must inspect
    job inputs as well as step inputs. An unrelated input is the control: the
    baseline workflow's other ``with`` values must remain accepted.
    """
    workflow = copy.deepcopy(load_workflow(RELEASE_WORKFLOW_PATH))
    job = require_mapping(
        require_mapping(workflow.get("jobs"), "release.jobs").get("metadata"),
        "release job metadata",
    )
    job["with"] = {
        "unexpected_head": HEAD_EXPRESSION,
        "unrelated": "${{ needs.metadata.outputs.release_tag }}",
    }
    violations: list[str] = []

    check_expected_head_placement(workflow, violations)

    assert any(".with" in violation for violation in violations), (
        f"a reusable-workflow input carrying the head must be reported: {violations}"
    )
    assert not any("unrelated" in violation for violation in violations), (
        f"an unrelated job input must not be reported: {violations}"
    )


def test_an_action_input_carrying_the_head_expression_is_reported() -> None:
    """Refuse an action input that hands the head to code outside the gate.

    Notes
    -----
    A ``with`` mapping is a container: rendering it as one string escapes the
    quotes of a computed key, so the check must traverse the original string
    values rather than search the container's representation.
    """
    workflow = copy.deepcopy(load_workflow(RELEASE_WORKFLOW_PATH))
    step = _admission_step(workflow)
    step["with"] = {
        "script": "echo \"${{ github.event[format('{0}', 'pull_request')].head.sha }}\""
    }
    violations: list[str] = []

    check_expected_head_placement(workflow, violations)

    assert any(".with" in violation for violation in violations), (
        f"an action input carrying the head must be reported: {violations}"
    )


@pytest.mark.parametrize(
    "reference",
    [
        pytest.param("github.event.pull_request.head.sha", id="dotted"),
        pytest.param("github.event['pull_request'].head.sha", id="indexed"),
        pytest.param(
            "github.event['pull_request'] ['head'] ['sha']", id="spaced-indexed"
        ),
        pytest.param("github.event.PULL_REQUEST.head.sha", id="uppercase"),
        pytest.param(
            "github.event.pull_request.head[format('{0}', 'sha')]",
            id="computed-key",
        ),
        pytest.param(
            "github.event[format('{0}_{1}', 'pull', 'request')].head.sha",
            id="computed-segment",
        ),
        pytest.param("github.event.*.head.sha", id="event-wildcard"),
        pytest.param("github.*.pull_request.head.sha", id="context-wildcard"),
    ],
)
def test_a_write_guard_reading_the_head_in_any_spelling_is_reported(
    reference: str,
) -> None:
    """Refuse every spelling of a read into the pull request payload.

    Notes
    -----
    GitHub accepts dotted, indexed, whitespace-separated, case-varied, and
    computed-key access as the same property, and it resolves context keys
    without case sensitivity. A detector that removed every string literal
    would erase an indexed segment; one that matched only
    ``pull_request.head.sha`` would miss a computed key. The prohibition is
    therefore stated over the event payload, which no guard clause needs.
    """
    guard = " && ".join(REQUIRED_GUARD_CLAUSES) + (f" && {reference} == github.sha")
    violations: list[str] = []

    check_write_guard("publish-packages", {"if": guard}, violations)

    assert any("event payload" in violation for violation in violations), (
        f"a write guard reading the event payload must be reported: {violations}"
    )


def test_a_write_guard_transferring_the_whole_github_context_is_reported() -> None:
    """Refuse a guard that serialises the whole github context.

    Notes
    -----
    ``toJSON(github)`` transfers every property, including the event payload
    and the pull request head, even though it names no event property.
    """
    guard = " && ".join(REQUIRED_GUARD_CLAUSES) + (
        " && contains(toJSON(github), 'release')"
    )
    violations: list[str] = []

    check_write_guard("publish-packages", {"if": guard}, violations)

    assert any("event payload" in violation for violation in violations), (
        f"a whole-context transfer must be reported: {violations}"
    )


def test_a_write_guard_may_compare_the_event_name() -> None:
    """Accept an event-name comparison, which reads no event payload.

    Notes
    -----
    ``github.event_name`` is a sibling of the payload, not a property of it.
    A prohibition stated over the payload segment must not swallow the one
    legitimate use of the event context in a guard.
    """
    guard = " && ".join(REQUIRED_GUARD_CLAUSES) + (
        " && github.event_name == 'pull_request'"
    )
    violations: list[str] = []

    check_write_guard("publish-packages", {"if": guard}, violations)

    assert not any("event payload" in violation for violation in violations), (
        f"an event-name comparison must not be reported: {violations}"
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
