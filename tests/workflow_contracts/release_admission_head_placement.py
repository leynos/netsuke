"""Require the expected run-head expression to reach the gate as step data.

The admission step's environment carries the pull request's own head commit.
That one value is data for a single comparison; the same expression anywhere
else in the workflow would either execute as shell source, authorize a job on
the pull request's commit, publish the head to every dependent through a job
output, hand it to an action or reusable workflow, or become a second
authority through another environment.

The check walks every string in the parsed workflow rather than a list of
fields, because a value can move to a field a hand-written list would miss.
Only interpolated expressions are inspected: a ``${{ }}`` span, or a whole
``if`` condition. Prose that merely mentions GitHub is inert.

Run via ``make test-workflow-contracts``.
"""

from context_references import expression_carries_payload_read
from release_admission_source_pin import ADMISSION_JOB, ADMISSION_STEP_ID

#: The step environment that carries the pull request's own head commit. It is
#: data for one comparison, never a guard or a candidate.
PULL_REQUEST_HEAD_VARIABLE = "NETSUKE_RELEASE_ADMISSION_PULL_REQUEST_HEAD"
#: The context path no write guard and no enforcement expression may read: a
#: guard that read it would authorize a job on the pull request's commit rather
#: than on the admitted candidate.
PULL_REQUEST_HEAD_REFERENCE = "pull_request.head.sha"


def check_expected_head_placement(
    release: dict[str, object], violations: list[str]
) -> None:
    """Require the head expression to reach the gate as step environment data.

    One expression selects the expected run head, and it is permitted in exactly
    one place: the admission step's ``env`` entry for
    ``NETSUKE_RELEASE_ADMISSION_PULL_REQUEST_HEAD``. Every string in the parsed
    workflow is walked, so a value cannot escape the check by moving to a field
    the contract does not name -- a matrix axis, a concurrency group, a
    container image, an action input, a job output, or another environment. A
    ``run`` block would execute it as shell source; a guard would authorize on
    the pull request's commit; a job output would publish it to every dependent;
    and a second environment would be a second authority.

    Parameters
    ----------
    release
        Parsed release workflow.
    violations
        Collector for every misplaced occurrence.
    """
    _walk_placement(release, ("workflow",), _permitted_head_path(release), violations)


def _permitted_head_path(release: dict[str, object]) -> tuple[str, ...] | None:
    """Return the one key path where the expected run head is allowed.

    Returns
    -------
    tuple[str, ...] | None
        The admission step's environment entry, or ``None`` when the step is
        absent.
    """
    jobs = release.get("jobs")
    if not isinstance(jobs, dict):
        return None
    job = jobs.get(ADMISSION_JOB)
    if not isinstance(job, dict):
        return None
    steps = job.get("steps")
    if not isinstance(steps, list):
        return None
    for index, step in enumerate(steps):
        if isinstance(step, dict) and step.get("id") == ADMISSION_STEP_ID:
            return (
                "workflow",
                "jobs",
                ADMISSION_JOB,
                "steps",
                str(index),
                "env",
                PULL_REQUEST_HEAD_VARIABLE,
            )
    return None


def _reads_payload(text: str, *, is_condition: bool) -> bool:
    """Return whether a workflow string evaluates a payload read.

    A string is interpolated only inside ``${{ }}``, or as a whole job or step
    ``if`` condition. Prose that happens to mention GitHub is therefore inert,
    while an expression embedded in a run block or carried through a matrix
    axis is not.

    Parameters
    ----------
    text
        The workflow string to inspect.
    is_condition
        Whether the string is an ``if`` condition evaluated as one expression.

    Returns
    -------
    bool
        Whether any evaluated expression reads the event payload.
    """
    if is_condition:
        return expression_carries_payload_read(text)
    return any(
        expression_carries_payload_read(expression)
        for expression in _embedded_expressions(text)
    )


def _embedded_expressions(text: str) -> list[str]:
    """Return each ``${{ }}`` expression in *text*, respecting quoted braces.

    GitHub closes an expression at the first ``}}`` outside a single-quoted
    string, so a literal may contain the closing delimiter. A doubled quote
    inside a literal is an escaped quote, not the end of the string.

    Returns
    -------
    list[str]
        The expressions, in order, including their delimiters.
    """
    expressions: list[str] = []
    position = 0
    while (start := text.find("${{", position)) != -1:
        index = start + 3
        while index < len(text):
            if text[index] == "'":
                index = _end_of_literal(text, index)
                continue
            if text.startswith("}}", index):
                expressions.append(text[start : index + 2])
                position = index + 2
                break
            index += 1
        else:
            break
    return expressions


def _end_of_literal(text: str, start: int) -> int:
    """Return the index just past the single-quoted literal at *start*.

    Returns
    -------
    int
        The index after the closing quote, or the text length when the literal
        is unterminated. A doubled quote inside the literal is skipped as the
        escaped quote it is.
    """
    index = start + 1
    while index < len(text):
        if text[index] == "'":
            if index + 1 < len(text) and text[index + 1] == "'":
                index += 2
                continue
            return index + 1
        index += 1
    return len(text)


def _walk_placement(
    value: object,
    path: tuple[str, ...],
    permitted: tuple[str, ...] | None,
    violations: list[str],
) -> None:
    """Walk every workflow string, reporting a payload read outside its home.

    Notes
    -----
    Only string leaves are tested. GitHub does not interpolate map keys, so a
    key that happens to contain the text is inert. Findings are appended to
    *violations*.
    """
    match value:
        case str() as text:
            if _reads_payload(text, is_condition=path[-1:] == ("if",)) and (
                path != permitted
            ):
                violations.append(
                    f"{'.'.join(path)}: must not read the event payload, "
                    f"including {PULL_REQUEST_HEAD_REFERENCE}"
                )
        case dict() as mapping:
            for key, item in mapping.items():
                _walk_placement(item, (*path, str(key)), permitted, violations)
        case list() | tuple() as sequence:
            for index, item in enumerate(sequence):
                _walk_placement(item, (*path, str(index)), permitted, violations)
        case _:
            return
