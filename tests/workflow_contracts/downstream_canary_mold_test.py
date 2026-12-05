"""Contract that the Linux downstream canary installs mold before it builds.

The canary builds the candidate through ``.cargo/mold-linker``, and the
``ubuntu-latest`` image ships no ``mold``, so the link fails unless the job
installs it first. Removing the step, reordering it after the canary, or
drifting from the repository's mold pin leaves every other contract green and
fails only the live canary, so those three properties are asserted here.

Run via ``make test-workflow-contracts``.
"""

from workflow_loading import (
    RELEASE_WORKFLOW_PATH,
    REPO_ROOT,
    job_steps,
    load_workflow,
)

CANARY_JOB = "downstream-canaries"
CANARY_ACTION = "./.github/actions/downstream-canary"
SETUP_RUST = "leynos/shared-actions/.github/actions/setup-rust@"


def _steps() -> list[dict[str, object]]:
    """Return the Linux canary job's steps in order."""
    return job_steps(load_workflow(RELEASE_WORKFLOW_PATH), CANARY_JOB)


def _mold_step_index(steps: list[dict[str, object]]) -> int:
    """Return the index of the one setup-rust step that installs mold."""
    found = [
        index
        for index, step in enumerate(steps)
        if str(step.get("uses", "")).startswith(SETUP_RUST)
        and isinstance(step.get("with"), dict)
        and step["with"].get("install-mold") == "true"
    ]
    assert len(found) == 1, (
        f"{CANARY_JOB} must have exactly one setup-rust step with "
        f"install-mold: 'true' (a string, as the action declares), got {found}"
    )
    return found[0]


def test_the_canary_installs_the_repository_mold_pin() -> None:
    """The mold step requests the version in ``tools/mold/VERSION``."""
    steps = _steps()
    pin = (REPO_ROOT / "tools" / "mold" / "VERSION").read_text("utf-8").strip()
    step_with = steps[_mold_step_index(steps)]["with"]
    assert str(step_with.get("mold-version")) == pin, (
        f"the canary must install mold {pin}, got {step_with.get('mold-version')!r}"
    )


def test_mold_is_installed_before_the_canary_builds() -> None:
    """The installer's cargo build needs mold on PATH, so the step comes first."""
    steps = _steps()
    canary = [i for i, step in enumerate(steps) if step.get("uses") == CANARY_ACTION]
    assert len(canary) == 1, f"expected one canary step, got {canary}"
    assert _mold_step_index(steps) < canary[0], (
        "the mold install must precede the canary step, or the build links without mold"
    )
