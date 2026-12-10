"""Read the step shapes shared by the toolchain workflow contracts.

Workflow and composite-action documents are loaded as plain YAML mappings. The
restore-expression checker and the data-flow checker both need to find a job's
steps, a named step, and a step's ``with`` block, so those helpers live here
rather than in either checker.

Run via ``make test-workflow-contracts``.
"""

import typing as typ

from toolchain_contract_types import DefinitionShapeError

if typ.TYPE_CHECKING:
    import collections.abc as cabc


def _mapping(value: object, detail: str) -> dict[str, object]:
    """Return a mapping value or fail with the expected shape."""
    match value:
        case dict() as mapping:
            return mapping
        case _:
            raise DefinitionShapeError(detail)


def _step_mappings(steps: object) -> list[dict[str, object]]:
    """Return the mapping entries of a step list."""
    match steps:
        case list() as declared:
            found: list[dict[str, object]] = []
            for item in declared:
                match item:
                    case dict() as step:
                        found.append(step)
            return found
        case _:
            return []


def job_steps(document: object, job: str) -> list[dict[str, object]] | None:
    """Return a job's step mappings, or ``None`` when the job is absent."""
    match document:
        case dict() as parsed:
            match parsed.get("jobs"):
                case dict() as jobs if job in jobs:
                    return _step_mappings(
                        _mapping(jobs[job], f"jobs.{job}").get("steps")
                    )
                case _:
                    return None
        case _:
            return None


def named_step(
    steps: cabc.Iterable[dict[str, object]], name: str
) -> dict[str, object] | None:
    """Return the step with ``name``, or ``None``."""
    return next((step for step in steps if step.get("name") == name), None)


def inputs(step: dict[str, object]) -> dict[str, object]:
    """Return a step's ``with`` mapping, or an empty one."""
    match step.get("with"):
        case dict() as with_block:
            return with_block
        case _:
            return {}


def action_steps(document: object) -> list[dict[str, object]]:
    """Return a composite action's steps."""
    match document:
        case dict() as parsed:
            match parsed.get("runs"):
                case dict() as runs:
                    return _step_mappings(_mapping(runs, "runs").get("steps"))
                case _:
                    return []
        case _:
            return []


def first_job(document: object) -> str:
    """Return the first job identifier in a workflow document."""
    match document:
        case dict() as parsed:
            match parsed.get("jobs"):
                case dict() as jobs:
                    return next(iter(jobs), "")
                case _:
                    return ""
        case _:
            return ""
