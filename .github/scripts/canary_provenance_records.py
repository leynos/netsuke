"""Read and judge the downstream canaries' provenance records for the producer.

Each downstream canary job uploads its provenance record as the artefact
``downstream-canary-provenance-<canary>-<run attempt>``. The attempt suffix is
what lets a rerun of failed jobs recover: the rerun uploads a second artefact
beside the first attempt's instead of colliding with it, and the producer reads
each canary's highest attempt, so a canary that failed and then passed on a
rerun is judged by the run that passed. ``actions/download-artifact`` extracts
each artefact into a directory named after it.

This module owns that naming, the record schema the producer accepts, and the
per-canary decision ``write_release_admission_evidence.py`` turns into a
manifest result. Its only effect is listing and reading the downloaded
directory; the decisions are pure. The producer is its only caller.
"""

import collections.abc as cabc
import datetime as dt
import json
import re
import typing as typ

if typ.TYPE_CHECKING:
    from pathlib import Path

#: The provenance schema the canary records are written in.
PROVENANCE_SCHEMA = "netsuke.downstream-canary.provenance/v2"
#: The provenance outcome a passing canary reports.
PASSED = "passed"
#: The artefact name prefix each canary job uploads its record under.
PROVENANCE_ARTEFACT_PREFIX = "downstream-canary-provenance-"
#: The record's file name inside each artefact.
PROVENANCE_FILE = "downstream-canary-provenance.json"
#: The job result GitHub reports for a job whose every matrix row passed.
JOB_SUCCESS = "success"


def utc_observation(text: object) -> str | None:
    """Return a UTC timestamp spelled with ``Z``, or ``None`` if it is not one.

    Returns
    -------
    str | None
        The normalized timestamp, or ``None`` for anything else.

    Examples
    --------
    >>> utc_observation("2026-12-05T22:00:01Z")
    '2026-12-05T22:00:01Z'
    >>> utc_observation("2026-12-05T22:00:01+01:00") is None
    True
    """
    if not isinstance(text, str):
        return None
    try:
        observed = dt.datetime.fromisoformat(text)
    except ValueError:
        return None
    if observed.tzinfo != dt.UTC:
        return None
    return observed.isoformat().replace("+00:00", "Z")


def latest_attempt(names: cabc.Iterable[str], canary: str) -> str | None:
    """Return the artefact name of a canary's highest run attempt, if any.

    The suffix must be all digits, so one canary's name never claims another
    whose name it prefixes, such as ``ortho-config`` and ``ortho-config-windows``.

    Returns
    -------
    str | None
        The matching artefact name with the largest attempt number.

    Examples
    --------
    >>> names = ["downstream-canary-provenance-ortho-config-1",
    ...          "downstream-canary-provenance-ortho-config-windows-3",
    ...          "downstream-canary-provenance-ortho-config-10"]
    >>> latest_attempt(names, "ortho-config")
    'downstream-canary-provenance-ortho-config-10'
    >>> latest_attempt(names, "mxd-sqlite") is None
    True
    """
    pattern = re.compile(rf"{re.escape(PROVENANCE_ARTEFACT_PREFIX + canary)}-([0-9]+)")
    attempts = [
        (int(match[1]), name)
        for name in names
        if (match := pattern.fullmatch(name)) is not None
    ]
    return max(attempts)[1] if attempts else None


def _load_record(path: Path) -> object | None:
    """Return the decoded record at ``path``, or ``None`` if unreadable."""
    try:
        return json.loads(path.read_text(encoding="utf-8"))
    except OSError, ValueError:
        return None


def read_records(directory: Path, canaries: cabc.Iterable[str]) -> dict[str, object]:
    """Read each canary's latest decodable provenance record.

    ``actions/download-artifact`` extracts a lone matching artefact straight
    into ``directory`` rather than into a directory named after it. That record
    is then the only one, so it is keyed by the canary it names.

    A canary with no artefact, or whose latest record is absent or not JSON, is
    left out, which the manifest then reports as that canary's failure. An
    unreadable download directory leaves every canary out in the same way.

    Returns
    -------
    dict[str, object]
        Each decodable record, keyed by canary.
    """
    wanted = tuple(canaries)
    lone = _load_record(directory / PROVENANCE_FILE)
    if isinstance(lone, cabc.Mapping):
        canary = lone.get("canary")
        return {canary: lone} if canary in wanted else {}
    try:
        names = [entry.name for entry in directory.iterdir() if entry.is_dir()]
    except OSError:
        return {}
    records: dict[str, object] = {}
    for canary in wanted:
        artefact = latest_attempt(names, canary)
        record = (
            None
            if artefact is None
            else _load_record(directory / artefact / PROVENANCE_FILE)
        )
        if record is not None:
            records[canary] = record
    return records


def canary_succeeded(
    canary: str, record: object, *, commit: str, job_result: str
) -> bool:
    """Return whether one canary's record admits it.

    Returns
    -------
    bool
        Whether the job passed and the record names this canary, the expected
        schema and commit, and a passing outcome.

    Examples
    --------
    >>> record = {"schema": PROVENANCE_SCHEMA, "canary": "mxd-sqlite",
    ...           "netsuke_revision": "a" * 40, "outcome": "passed"}
    >>> canary_succeeded("mxd-sqlite", record, commit="a" * 40, job_result="success")
    True
    >>> canary_succeeded("mxd-sqlite", record, commit="b" * 40, job_result="success")
    False
    """
    if job_result != JOB_SUCCESS or not isinstance(record, cabc.Mapping):
        return False
    expected = {
        "schema": PROVENANCE_SCHEMA,
        "canary": canary,
        "netsuke_revision": commit,
        "outcome": PASSED,
    }
    return all(record.get(key) == value for key, value in expected.items())


def canary_completion(
    canary: str, record: object, *, commit: str, job_result: str
) -> str | None:
    """Return when a passing canary completed, or ``None`` if it did not pass.

    Returns
    -------
    str | None
        The record's UTC ``completed_at``, or ``None``, declared a failure.
    """
    if not isinstance(record, cabc.Mapping) or not canary_succeeded(
        canary, record, commit=commit, job_result=job_result
    ):
        return None
    return utc_observation(record.get("completed_at"))
