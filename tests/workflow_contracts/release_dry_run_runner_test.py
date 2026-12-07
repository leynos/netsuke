"""Hold the release dry run's Linux builds to a GitHub-hosted runner.

A pull request's dry run is a rehearsal nothing waits on, so it does not spend
Ubicloud minutes; a real release keeps its Ubicloud runner.

Run via ``make test-workflow-contracts``.
"""

from actions_expressions import dry_run_runner_arms
from runner_placement_invariants import GITHUB_HOSTED_LABELS, UBICLOUD_DEFAULT_LABEL
from workflow_loading import REPO_ROOT, load_workflow, require_mapping, workflow_job

WORKFLOW_DIR = REPO_ROOT / ".github" / "workflows"


def test_release_dry_run_builds_linux_on_a_github_hosted_runner() -> None:
    """Send the dry run's Linux builds to GitHub and a real release to Ubicloud."""
    workflow = load_workflow(WORKFLOW_DIR / "release.yml")
    build_job = workflow_job(workflow, "build-linux")
    inputs = require_mapping(build_job.get("with"), "jobs.build-linux.with")
    arms = dry_run_runner_arms(str(inputs.get("runner")))
    assert arms is not None, (
        "release.yml build-linux must choose its runner by the dry-run output, "
        f"got {inputs.get('runner')!r}"
    )
    dry_run, real = arms
    assert dry_run in GITHUB_HOSTED_LABELS, (
        f"a dry run must run on a GitHub-hosted runner, got {dry_run!r}"
    )
    assert dry_run.startswith("ubuntu-"), (
        f"a dry run's Linux builds need an Ubuntu runner, got {dry_run!r}"
    )
    assert real == UBICLOUD_DEFAULT_LABEL, (
        f"a real release keeps its Ubicloud runner, got {real!r}"
    )
