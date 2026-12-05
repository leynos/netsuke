"""Hold the Linux downstream canary's disk-reclaim step in place.

A hosted Ubuntu runner ships SDKs the pinned Linux canary workspaces never use,
and the candidate build plus a downstream workspace's own Rust build can
exhaust its disk. ``downstream-canaries`` therefore removes the Android, .NET,
and GHC trees before it runs the canary action. The step is Linux-only: the
Windows canary job runs on a different image, where those paths do not exist,
and it must not acquire a ``sudo rm -rf`` copied from the Linux job.

Run via ``make test-workflow-contracts``.
"""

import shlex

from workflow_loading import (
    RELEASE_WORKFLOW_PATH,
    job_steps,
    read_workflow_document,
    require_mapping,
)

RECLAIM_STEP = "Reclaim disk space for the downstream build"
CANARY_ACTION = "./.github/actions/downstream-canary"
#: The SDK trees the Linux step removes, and nothing else.
RECLAIMED_PATHS = ("/usr/local/lib/android", "/usr/share/dotnet", "/opt/ghc")


def _steps(job: str) -> list[dict[str, object]]:
    """Return the steps of one ``release.yml`` job."""
    workflow = require_mapping(
        read_workflow_document(RELEASE_WORKFLOW_PATH), "the release workflow"
    )
    return job_steps(workflow, job)


def _removal_commands(run: str) -> list[list[str]]:
    """Return each ``rm`` command line in a step body as its argument list."""
    commands = (shlex.split(line, comments=True) for line in run.splitlines())
    return [words for words in commands if "rm" in words]


def test_linux_canary_reclaims_only_the_unused_sdks_before_the_canary() -> None:
    """Remove the three unused SDK trees before the canary action starts."""
    steps = _steps("downstream-canaries")
    names = [step.get("name") for step in steps]
    assert names.count(RECLAIM_STEP) == 1, "the Linux canary must reclaim disk once"
    reclaim_index = names.index(RECLAIM_STEP)
    action_indices = [
        index for index, step in enumerate(steps) if step.get("uses") == CANARY_ACTION
    ]
    assert action_indices == [reclaim_index + 1], (
        "disk must be reclaimed immediately before the canary action runs"
    )

    removals = _removal_commands(str(steps[reclaim_index]["run"]))
    assert removals == [["sudo", "rm", "-rf", *RECLAIMED_PATHS]], (
        f"the step must remove exactly the unused SDK trees, got {removals!r}"
    )


def test_windows_canary_does_not_inherit_the_linux_reclaim() -> None:
    """Keep the Linux-only removal out of the Windows canary job."""
    steps = _steps("downstream-canaries-windows")
    assert all(step.get("name") != RECLAIM_STEP for step in steps), (
        "the Windows canary must not carry the Linux disk-reclaim step"
    )
    runs = " ".join(str(step.get("run", "")) for step in steps)
    assert not any(path in runs for path in RECLAIMED_PATHS), (
        "the Windows canary must not remove the Linux SDK paths"
    )
