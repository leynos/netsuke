"""Name the exact argument vectors one release-admission run must build.

The gate builds each external command from its configured adapter and a fixed
argument list. Those lists are part of the frozen boundary contract: a changed
flag, an invented option, or a subject that is no longer the candidate is a
behaviour change no record would reveal. They live here rather than beside the
doubles so that the byte-for-byte expectations stay readable in one place, and
so the doubles module keeps to the repository's module-length ceiling.
"""

import typing as typ

from release_admission_test_doubles import GITHUB_REPOSITORY, REVISION, WORKFLOW_RUN_ID

#: The rehearsal commit-resolution request, as the gate's own argument vector
#: renders it. A rehearsal names no tag, so the resolution is asked about the
#: revision.
REHEARSAL_COMMIT_QUERY: typ.Final[tuple[str, ...]] = (
    "api",
    f"repos/{GITHUB_REPOSITORY}/commits/{REVISION}",
    "--jq",
    ".sha",
)
#: The workflow-run request, which asks about the run this gate is executing in
#: rather than about whichever run is newest for the revision.
RUN_QUERY: typ.Final[tuple[str, ...]] = (
    "api",
    f"repos/{GITHUB_REPOSITORY}/actions/runs/{WORKFLOW_RUN_ID}",
    "--jq",
    ".head_sha // empty",
)
#: The bounded fetch, with the separator that stops a revision being an option.
FETCH_ARGUMENTS: typ.Final[tuple[str, ...]] = (
    "fetch",
    "--depth",
    "1",
    "--no-tags",
    "origin",
    "--",
    REVISION,
)
