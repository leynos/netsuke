"""Hold the runner shapes the Linux jobs are sized to.

Placement says which provider runs a job; this module says how large that
runner is and holds the job's own worker bounds to it. Two jobs are escalated
from `ubicloud-standard-2` on evidence rather than intuition, so the same
contracts require the memory measurement that lets the escalation be reviewed
and, if the peak turns out to be modest, reversed.

Run via ``make test-workflow-contracts``.
"""

import pytest
from fork_fallback import owned_runner
from nextest_budgets import global_timeout
from runner_placement_invariants import (
    INSTRUMENTED_BUILD_JOBS,
    LANE_VCPUS,
    UBICLOUD_DEFAULT_LABEL,
    is_bounded_worker_count,
)
from timeout_budgets import NEXTEST_CONFIG
from workflow_loading import (
    REPO_ROOT,
    job_steps,
    load_workflow,
    require_mapping,
    workflow_job,
)

WORKFLOW_DIR = REPO_ROOT / ".github" / "workflows"
MEMORY_SAMPLER = "./.github/actions/memory-sampler"


def _workflow_env(workflow: dict[str, object]) -> dict[str, object]:
    """Return a workflow's top-level environment mapping."""
    return require_mapping(workflow.get("env", {}), "the workflow env")


UBICLOUD_WORKER_BOUNDS = (
    # The instrumented run reads cargo's and nextest's own variables rather
    # than the Make variables the folded-away test step consumed.
    (
        "ci.yml",
        "build-test",
        ("BUILD_JOBS", "CARGO_BUILD_JOBS", "NEXTEST_TEST_THREADS"),
    ),
    # The Kani lane runs the mutation compile gate through nextest, so it
    # declares a test-process bound like every other nextest lane. It sets no
    # cargo build bound: the gate's compilation is `cargo kani`'s, on a shared
    # `CARGO_TARGET_DIR` serialized by the build queue rather than by a worker
    # count.
    ("ci.yml", "kani-smoke", ("NEXTEST_TEST_JOBS",)),
    (
        "coverage-main.yml",
        "coverage-upload",
        ("CARGO_BUILD_JOBS", "NEXTEST_TEST_THREADS"),
    ),
    ("netsukefile-test.yml", "netsukefile", ("BUILD_JOBS",)),
)


@pytest.mark.parametrize(
    ("workflow_name", "job_name"),
    [
        ("ci.yml", "build-test"),
        ("ci.yml", "kani-smoke"),
        ("coverage-main.yml", "coverage-upload"),
        ("netsukefile-test.yml", "netsukefile"),
    ],
)
def test_every_ubicloud_job_declares_a_timeout(
    workflow_name: str, job_name: str
) -> None:
    """Require a timeout so a stuck Ubicloud VM cannot bill indefinitely."""
    job = workflow_job(load_workflow(WORKFLOW_DIR / workflow_name), job_name)
    timeout = job.get("timeout-minutes")
    assert isinstance(timeout, int), (
        f"{workflow_name} job {job_name} must set timeout-minutes, got {timeout!r}"
    )
    assert timeout > 0, (
        f"{workflow_name} job {job_name} must set a positive timeout, got {timeout!r}"
    )


def test_kani_smoke_job_contains_its_measured_mutation_budget() -> None:
    """Keep the Kani job above setup, both whole runs, and finalisation.

    The gate launches two Nextest invocations and the profile bounds each
    separately, so the ceiling must contain two caps rather than one.
    """
    job = workflow_job(load_workflow(WORKFLOW_DIR / "ci.yml"), "kani-smoke")
    timeout = job.get("timeout-minutes")
    # Measured on hosted run 41840367244: the whole job spent this long before
    # and after nextest itself, so the ceiling has to cover both.
    setup_seconds = 824
    finalisation_seconds = 7
    invocations = 2
    whole_run = global_timeout(
        NEXTEST_CONFIG.read_text(encoding="utf-8"), profile="kani"
    )
    assert whole_run is not None, "the kani profile must set a whole-run budget"
    # Derived rather than restated: a change to the profile's budget must move
    # this ceiling with it rather than leave a green test over a too-short job.
    required_seconds = setup_seconds + invocations * whole_run + finalisation_seconds
    assert isinstance(timeout, int), (
        f"ci.yml job kani-smoke must set timeout-minutes, got {timeout!r}"
    )
    assert timeout * 60 >= required_seconds, (
        f"ci.yml job kani-smoke must cover {setup_seconds}s of measured setup, "
        f"{invocations} {whole_run}s Kani run caps, and {finalisation_seconds}s "
        f"of finalization; needs {required_seconds}s, got {timeout!r} minutes"
    )


def test_release_linux_package_job_declares_a_timeout() -> None:
    """Require the caller-selected Linux package job to bound its runtime.

    `release.yml`'s `build-linux` job calls the reusable
    `build-and-package.yml` workflow with `runner: UBICLOUD_DEFAULT_LABEL`, so
    the reusable job's `runs-on: ${{ inputs.runner }}` resolves to a Ubicloud
    shape here although its YAML names no literal label. The parametrised jobs
    above only enumerate literal labels, so this placement needs its own
    contract: without it, deleting `timeout-minutes` from the reusable `build`
    job would leave a stuck Ubicloud VM billing with nothing to catch it.
    """
    release_workflow = load_workflow(WORKFLOW_DIR / "release.yml")
    release_job = workflow_job(release_workflow, "build-linux")
    inputs = require_mapping(release_job.get("with"), "build-linux with")
    assert owned_runner(inputs.get("runner")) == UBICLOUD_DEFAULT_LABEL, (
        "release.yml build-linux must pass the default Ubicloud label to "
        f"build-and-package.yml, got {inputs.get('runner')!r}"
    )
    build_job = workflow_job(
        load_workflow(WORKFLOW_DIR / "build-and-package.yml"), "build"
    )
    timeout = build_job.get("timeout-minutes")
    assert isinstance(timeout, int), (
        "build-and-package.yml build must set timeout-minutes, since "
        f"release.yml selects it with {UBICLOUD_DEFAULT_LABEL!r}, got {timeout!r}"
    )
    assert timeout > 0, (
        f"build-and-package.yml build must set a positive timeout, got {timeout!r}"
    )


@pytest.mark.parametrize(
    ("workflow_name", "job_name", "flag_names"), UBICLOUD_WORKER_BOUNDS
)
def test_worker_counts_match_the_lane_vcpu_count(
    workflow_name: str, job_name: str, flag_names: tuple[str, ...]
) -> None:
    """Keep compilation and test workers within the placed shape's vCPUs."""
    workflow = load_workflow(WORKFLOW_DIR / workflow_name)
    job = workflow_job(workflow, job_name)
    # The owned arm, not the declaration: a fork's run is GitHub-hosted and its
    # shape is not what these worker bounds are derived from.
    runner = owned_runner(job.get("runs-on"))
    assert runner in LANE_VCPUS, (
        f"{workflow_name} job {job_name} runs on {runner!r}, whose vCPU count "
        "this suite does not know; add it to LANE_VCPUS"
    )
    vcpus = LANE_VCPUS[runner]
    env = require_mapping(job.get("env"), f"jobs.{job_name}.env")
    missing = [name for name in flag_names if name not in env]
    assert not missing, (
        f"{workflow_name} job {job_name} must declare {missing!r}; a missing "
        "bound is a contract failure, not a KeyError"
    )
    flags = {name: str(env[name]) for name in flag_names}
    assert is_bounded_worker_count(vcpus, flags), (
        f"{workflow_name} job {job_name} runs on {runner} with {vcpus} vCPUs "
        f"but declares {flags!r}"
    )
    declared = env.get("LINUX_LANE_VCPUS") or _workflow_env(workflow).get(
        "LINUX_LANE_VCPUS"
    )
    assert str(declared) == str(vcpus), (
        f"{workflow_name} job {job_name} must name its vCPU count once, "
        f"got {declared!r}"
    )


def test_windows_lane_names_its_vcpu_count_once() -> None:
    """Derive the Windows worker counts from one named constant."""
    workflow = load_workflow(WORKFLOW_DIR / "ci-windows.yml")
    vcpus = LANE_VCPUS["windows-latest"]
    assert str(_workflow_env(workflow).get("WINDOWS_LANE_VCPUS")) == str(vcpus), (
        "ci-windows.yml must declare the windows-latest vCPU count once"
    )
    job = workflow_job(workflow, "build-test-windows")
    env = require_mapping(job.get("env"), "jobs.build-test-windows.env")
    flags = {
        name: str(env[name])
        for name in ("BUILD_JOBS", "NEXTEST_BUILD_JOBS", "NEXTEST_TEST_JOBS")
    }
    assert is_bounded_worker_count(vcpus, flags), (
        f"build-test-windows declares {flags!r} for a {vcpus} vCPU runner"
    )


@pytest.mark.parametrize(("workflow_name", "job_name"), INSTRUMENTED_BUILD_JOBS)
def test_escalated_jobs_measure_the_memory_that_escalated_them(
    workflow_name: str, job_name: str
) -> None:
    """Require both escalated jobs to sample memory and publish the peak.

    The escalation from `ubicloud-standard-2` rests on an inference: a runner
    vanished mid-build with no log. Without the measurement the shape can
    never be reviewed, so the sampler is part of the escalation rather than a
    convenience.
    """
    steps = job_steps(load_workflow(WORKFLOW_DIR / workflow_name), job_name)
    modes = [
        require_mapping(step.get("with"), f"{job_name} sampler inputs").get("mode")
        for step in steps
        if str(step.get("uses", "")) == "./.github/actions/memory-sampler"
    ]
    assert modes == ["start", "report"], (
        f"{workflow_name} {job_name} must start the sampler and report its "
        f"peak, in that order; got {modes!r}"
    )
    report = next(
        step
        for step in steps
        if str(step.get("uses", "")) == "./.github/actions/memory-sampler"
        and require_mapping(step.get("with"), "sampler inputs").get("mode") == "report"
    )
    assert report.get("if") == "always()", (
        f"{workflow_name} {job_name} must report the peak even when the job fails"
    )


def test_both_instrumented_jobs_share_one_lane_size() -> None:
    """Keep the two instrumented jobs on the same shape.

    They run the same workload, so a shape change that reached only one of
    them would leave the other with the failure the escalation addressed.
    """
    sizes = {
        f"{workflow_name} {job_name}": str(
            require_mapping(
                workflow_job(load_workflow(WORKFLOW_DIR / workflow_name), job_name).get(
                    "env"
                ),
                f"{job_name} env",
            ).get("LINUX_LANE_VCPUS")
        )
        for workflow_name, job_name in INSTRUMENTED_BUILD_JOBS
    }
    assert len(set(sizes.values())) == 1, (
        f"the instrumented jobs must share one lane size, got {sizes!r}"
    )
