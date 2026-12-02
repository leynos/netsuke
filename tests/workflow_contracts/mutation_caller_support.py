"""Accessors for the mutation-testing caller's ``with:`` block.

``mutation_testing_test`` pins the caller configuration. It needs the block
parsed and needs values narrowed to ``str`` with a diagnostic that explains
why the type matters. Those operations live here rather than in the test
module so that module stays within the repository's 400-line limit and the
type rationale is stated once.

The second consumer this module was created for, the exclusion-scope test,
was removed with the source-shape contract. It remains a separate module only
to keep the test module under the limit; a future second consumer gets the
same accessors rather than a copy.

Run via ``make test-workflow-contracts``.
"""

import pytest
from workflow_loading import (
    MUTATION_TESTING_WORKFLOW_PATH,
    load_workflow,
    require_mapping,
)


def _mutation_job() -> dict[str, object]:
    """Return the single calling job.

    Returns
    -------
    dict[str, object]
        The parsed ``jobs.mutation`` mapping.
    """
    jobs = require_mapping(
        load_workflow(MUTATION_TESTING_WORKFLOW_PATH).get("jobs"), "jobs"
    )
    return require_mapping(jobs["mutation"], "jobs.mutation")


def mutation_with_block() -> dict[str, object]:
    """Return the caller's ``with:`` block.

    Returns
    -------
    dict[str, object]
        The parsed ``jobs.mutation.with`` mapping.
    """
    return require_mapping(_mutation_job().get("with"), "jobs.mutation.with")


def require_str(value: object, description: str, consequence: str = "") -> str:
    """Return ``value`` as a string, failing the test when it is not one.

    The caller supplies the consequence rather than this helper, because only
    the caller knows *why* the type matters: for ``install-mold`` a YAML
    boolean is an argument-type error at workflow-call time, whereas for
    ``setup-commands`` any non-string is simply the wrong shape.

    Parameters
    ----------
    value
        The parsed YAML value to narrow.
    description
        How to name the value in a failure, e.g. the caller's dotted path.
    consequence
        A clause appended to the failure message explaining why the type
        matters. Empty when the wrong shape is self-evidently wrong.

    Returns
    -------
    str
        ``value`` itself, narrowed to ``str``.
    """
    match value:
        case str() as text:
            return text
        case other:
            pytest.fail(
                f"{description} must be a string, got {other!r} "
                f"({type(other).__name__}){consequence}"
            )
