"""Exercise every refusal branch of the dispatch trigger contract.

The live workflow only reaches the passing branch, so each case here feeds a
mutated trigger mapping and requires the violation the contract names.

Run via ``make test-workflow-contracts``.
"""

import copy

import pytest
from release_dispatch_trigger_contract import (
    DISPATCH_INPUT,
    check_dispatch_trigger,
)
from workflow_loading import REPO_ROOT, load_workflow, require_mapping

CALLER_WORKFLOW_PATH = REPO_ROOT / ".github" / "workflows" / "release-dry-run.yml"


def _triggers() -> dict[str, object]:
    """Return the live caller's trigger mapping."""
    workflow = load_workflow(CALLER_WORKFLOW_PATH)
    return require_mapping(workflow.get("on", workflow.get(True)), "triggers")


def _dispatch(triggers: dict[str, object]) -> dict[str, object]:
    """Return the dispatch trigger's mapping."""
    return require_mapping(triggers["workflow_dispatch"], "workflow_dispatch")


def _inputs(triggers: dict[str, object]) -> dict[str, object]:
    """Return the dispatch trigger's inputs mapping."""
    return require_mapping(_dispatch(triggers)["inputs"], "workflow_dispatch.inputs")


def _violations(triggers: dict[str, object]) -> list[str]:
    """Run the contract and return its violations."""
    violations: list[str] = []
    check_dispatch_trigger(triggers, violations)
    return violations


def test_the_live_trigger_is_accepted() -> None:
    """The checked-in caller passes the contract."""
    assert _violations(_triggers()) == [], (
        "the live caller should satisfy the dispatch trigger contract"
    )


def test_a_missing_dispatch_trigger_is_reported() -> None:
    """A caller without workflow_dispatch is refused."""
    triggers = copy.deepcopy(_triggers())
    triggers.pop("workflow_dispatch")

    violations = _violations(triggers)

    assert any(v.startswith("caller.workflow-dispatch:") for v in violations), (
        f"a missing dispatch trigger must be reported, got {violations!r}"
    )


def test_an_extra_input_is_reported() -> None:
    """A second input would widen the rehearsal interface."""
    triggers = copy.deepcopy(_triggers())
    _inputs(triggers)["extra"] = {"type": "string"}

    violations = _violations(triggers)

    assert any(v.startswith("caller.workflow-dispatch-inputs:") for v in violations), (
        f"an extra dispatch input must be reported, got {violations!r}"
    )


def test_a_non_mapping_candidate_is_reported() -> None:
    """The candidate input must be a mapping."""
    triggers = copy.deepcopy(_triggers())
    _inputs(triggers)[DISPATCH_INPUT] = "auto"

    violations = _violations(triggers)

    prefix = f"caller.workflow-dispatch-inputs.{DISPATCH_INPUT}: must be a mapping"
    assert any(v.startswith(prefix) for v in violations), (
        f"a non-mapping candidate must be reported, got {violations!r}"
    )


@pytest.mark.parametrize(
    ("field", "value", "fragment"),
    [
        pytest.param("type", "boolean", "type must be 'string'", id="wrong-type"),
        pytest.param("default", "main", "default must be 'auto'", id="wrong-default"),
    ],
)
def test_a_wrong_candidate_field_is_reported(
    field: str, value: str, fragment: str
) -> None:
    """A wrong type or default is refused with the field named."""
    triggers = copy.deepcopy(_triggers())
    candidate = require_mapping(_inputs(triggers)[DISPATCH_INPUT], "candidate")
    candidate[field] = value

    violations = _violations(triggers)

    assert any(fragment in v for v in violations), (
        f"a wrong {field} must be reported, got {violations!r}"
    )


def test_a_required_candidate_is_reported() -> None:
    """The candidate input must stay optional."""
    triggers = copy.deepcopy(_triggers())
    candidate = require_mapping(_inputs(triggers)[DISPATCH_INPUT], "candidate")
    candidate["required"] = True

    violations = _violations(triggers)

    assert any("must be optional" in v for v in violations), (
        f"a required candidate must be reported, got {violations!r}"
    )
