"""Hold the shallow-end acceptance suite's CI tracer wiring.

The shallow-end acceptance suite's Linux tier reads a ``strace`` log to prove a
basic build attempts no network connection and writes nothing outside its
declared outputs. That evidence is worthless if the tier silently skips, so the
two lanes that run the full test set must both install the tracer before the test
step and set ``NETSUKE_REQUIRE_STRACE`` so an absent tracer fails the run. These
contracts hold that pairing, following ``runner_placement_test.py``.

Run via ``make test-workflow-contracts``.
"""

import pytest
from workflow_loading import (
    REPO_ROOT,
    job_steps,
    load_workflow,
    require_mapping,
    workflow_job,
)

WORKFLOW_DIR = REPO_ROOT / ".github" / "workflows"

#: The two lanes that run the full instrumented test set, and the step each one
#: must run after installing the tracer.
TRACER_LANES = (
    ("ci.yml", "build-test", "Test and Measure Coverage"),
    ("coverage-main.yml", "coverage-upload", "Test and Measure Coverage"),
)


@pytest.mark.parametrize(("workflow_name", "job_name", "test_step"), TRACER_LANES)
def test_full_test_lanes_require_strace(
    workflow_name: str, job_name: str, test_step: str
) -> None:
    """Reject a full-test lane that would silently skip the kernel tier."""
    workflow = load_workflow(WORKFLOW_DIR / workflow_name)
    job = workflow_job(workflow, job_name)
    env = require_mapping(job.get("env"), f"jobs.{job_name}.env")
    assert env.get("NETSUKE_REQUIRE_STRACE") == "1", (
        f"{workflow_name} job {job_name} must require the syscall tracer"
    )


@pytest.mark.parametrize(("workflow_name", "job_name", "test_step"), TRACER_LANES)
def test_tracer_is_installed_before_the_test_step(
    workflow_name: str, job_name: str, test_step: str
) -> None:
    """Reject a lane whose tracer install runs after the test step, or not at all."""
    workflow = load_workflow(WORKFLOW_DIR / workflow_name)
    steps = job_steps(workflow, job_name)
    names = [step.get("name") for step in steps]
    assert "Install the syscall tracer" in names, (
        f"{workflow_name} job {job_name} must install the syscall tracer"
    )
    assert test_step in names, (
        f"{workflow_name} job {job_name} should still run {test_step!r}"
    )
    tracer_index = names.index("Install the syscall tracer")
    test_index = names.index(test_step)
    assert tracer_index < test_index, (
        f"{workflow_name} job {job_name} must install the tracer before {test_step!r}"
    )
