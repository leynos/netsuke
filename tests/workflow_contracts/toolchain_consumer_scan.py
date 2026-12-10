"""Reject a workflow job that consumes the application toolchain unlisted.

The data-flow checker validates the jobs named in ``TOOLCHAIN_JOBS``. Without
this scan, a new job using ``setup-rust`` or ``rust-build-release`` could
escape the contract by being absent from that table. The scan walks every
workflow definition the caller loaded, so a consumer must be listed to pass.

Run via ``make test-workflow-contracts``.
"""

import typing as typ

from toolchain_contract_types import Violation
from toolchain_expectations import RUST_BUILD_RELEASE, SETUP_RUST

if typ.TYPE_CHECKING:
    import collections.abc as cabc


def check_unlisted_consumers(
    definitions: cabc.Mapping[str, object],
    listed: cabc.Collection[tuple[str, str]],
) -> list[Violation]:
    """Return one violation per unlisted job that uses a toolchain action."""
    found: list[Violation] = []
    for workflow, document in definitions.items():
        if not workflow.endswith((".yml", ".yaml")):
            continue
        match document:
            case dict() as parsed:
                found.extend(_workflow_violations(workflow, parsed, listed))
    return found


def _workflow_violations(
    workflow: str,
    document: dict[str, object],
    listed: cabc.Collection[tuple[str, str]],
) -> list[Violation]:
    """Return the unlisted consumers in one workflow document."""
    match document.get("jobs"):
        case dict() as jobs:
            return [
                Violation("unlisted-toolchain-consumer", f"{workflow} {job_name}")
                for job_name, job in jobs.items()
                if (workflow, str(job_name)) not in listed and _job_consumes(job)
            ]
        case _:
            return []


def _job_consumes(job: object) -> bool:
    """Return whether a job has a step using a toolchain action."""
    match job:
        case dict() as body:
            match body.get("steps"):
                case list() as steps:
                    return any(_step_consumes(step) for step in steps)
                case _:
                    return False
        case _:
            return False


def _step_consumes(step: object) -> bool:
    """Return whether a step uses setup-rust or rust-build-release."""
    match step:
        case dict() as body:
            uses = str(body.get("uses", ""))
            return uses.startswith((SETUP_RUST, RUST_BUILD_RELEASE))
        case _:
            return False
