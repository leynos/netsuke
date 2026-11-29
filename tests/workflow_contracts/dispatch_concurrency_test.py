"""Contract the separate concurrency lanes for a manual release rehearsal.

`release-dry-run.yml` cancels only a superseded pull-request run and falls back
to `github.run_id` for every other event. `release.yml` queues releases per ref,
but a manual dispatch instead groups on its own run identifier: a dispatch has
no successor whose work should replace a pending run, and sharing the ref group
would let a third dispatch replace a second still waiting or collide with a tag
release. These contracts pin both expressions and the no-cancellation rule.

Run via ``make test-workflow-contracts``.
"""

import typing as typ

from workflow_loading import (
    RELEASE_WORKFLOW_PATH,
    REPO_ROOT,
    load_workflow,
    require_mapping,
)

if typ.TYPE_CHECKING:
    from pathlib import Path

CALLER_WORKFLOW_PATH = REPO_ROOT / ".github" / "workflows" / "release-dry-run.yml"

#: A pull request's own number keeps its pushes together; every other event
#: falls back to the unique run identifier so nothing is replaced.
CALLER_GROUP = (
    "${{ github.workflow }}-${{ github.event.pull_request.number || github.run_id }}"
)

#: Cancellation is conditioned on the event, so a dispatch is never cancelled.
CALLER_CANCEL = "${{ github.event_name == 'pull_request' }}"

#: A dispatch groups on its run identifier; every other release groups per ref.
RELEASE_GROUP = (
    "release-${{ github.event_name == 'workflow_dispatch' && github.run_id "
    "|| github.ref }}"
)


def _concurrency(path: Path) -> dict[str, object]:
    """Return a workflow's top-level concurrency mapping.

    Returns
    -------
    dict[str, object]
        The workflow's ``concurrency:`` mapping.
    """
    return require_mapping(load_workflow(path).get("concurrency"), "concurrency")


def _release_group_for(event_name: str, ref: str, run_id: str) -> str:
    """Render the release group the way the pinned expression chooses it.

    The expression is a two-branch choice, so mirroring that choice here keeps
    the semantic check readable without reimplementing the Actions expression
    grammar. The exact expression is pinned separately.

    Returns
    -------
    str
        The concurrency group the expression renders for that run.
    """
    if event_name == "workflow_dispatch":
        return f"release-{run_id}"
    return f"release-{ref}"


def test_the_rehearsal_caller_cancels_only_pull_requests() -> None:
    """A dispatch falls back to its run identifier and is never cancelled."""
    concurrency = _concurrency(CALLER_WORKFLOW_PATH)
    assert concurrency.get("group") == CALLER_GROUP, (
        f"the rehearsal caller group changed: {concurrency.get('group')!r}"
    )
    assert concurrency.get("cancel-in-progress") == CALLER_CANCEL, (
        "the rehearsal caller must cancel only a pull-request run, got "
        f"{concurrency.get('cancel-in-progress')!r}"
    )


def test_a_dispatch_gets_its_own_release_group() -> None:
    """The called release lane isolates a dispatch from tags and other runs."""
    concurrency = _concurrency(RELEASE_WORKFLOW_PATH)
    assert concurrency.get("group") == RELEASE_GROUP, (
        f"the release concurrency group changed: {concurrency.get('group')!r}"
    )
    assert concurrency.get("cancel-in-progress") is False, (
        "a release must never cancel a run in progress, got "
        f"{concurrency.get('cancel-in-progress')!r}"
    )


def test_two_dispatches_and_a_tag_never_share_a_release_group() -> None:
    """Three runs that must stay apart render three distinct groups."""
    first = _release_group_for("workflow_dispatch", "refs/heads/main", "501")
    second = _release_group_for("workflow_dispatch", "refs/heads/main", "502")
    tag = _release_group_for("push", "refs/tags/v1.2.3", "503")

    assert len({first, second, tag}) == 3, (
        "two dispatches and a tag release must not share a group, got "
        f"{[first, second, tag]!r}"
    )
