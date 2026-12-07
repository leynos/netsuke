"""Verify that the evidence producer reads each canary's latest run attempt.

A rerun of failed jobs uploads a second provenance artefact for the rerun
canary, suffixed with the new run attempt. These cases lay the artefacts out
as ``actions/download-artifact`` extracts them and require the reader to pick
the highest attempt per canary, so a canary that failed and then passed on a
rerun is judged by the passing run, and a later failure is never hidden by an
earlier pass.
"""

import importlib.util
import json
import sys
import typing as typ
from pathlib import Path

import pytest
from downstream_canary_provenance import CanaryIdentity, provenance_record
from hypothesis import given, settings
from hypothesis import strategies as st

if typ.TYPE_CHECKING:
    import collections.abc as cabc

SCRIPT = (
    Path(__file__).resolve().parents[2]
    / ".github"
    / "scripts"
    / "canary_provenance_records.py"
)
_SPEC = importlib.util.spec_from_file_location("canary_provenance_records", SCRIPT)
if _SPEC is None or _SPEC.loader is None:
    message = f"cannot load {SCRIPT}"
    raise ImportError(message)
records = importlib.util.module_from_spec(_SPEC)
sys.modules[_SPEC.name] = records
_SPEC.loader.exec_module(records)

COMMIT = "a" * 40
REVISION = "c" * 40
CANARIES = ("ortho-config", "ortho-config-windows", "mxd-sqlite")


def _record(canary: str, *, passed: bool, completed_at: str) -> dict[str, object]:
    """Build the record the canary runner writes for one attempt."""
    identity = CanaryIdentity(
        canary=canary,
        repository="leynos/example",
        downstream_revision=REVISION,
        netsuke_revision=COMMIT,
        netsuke_version="0.1.0",
        platform="Linux",
        selectors={},
        targets=("test",),
    )
    status = "passed" if passed else "failed"
    state = {"generate": "passed", "isolation": "passed", "targets": {"test": status}}
    return provenance_record(identity, state, REVISION, completed_at)


def _lay_out(directory: Path, artefacts: cabc.Mapping[str, object]) -> None:
    """Extract each named artefact's record into its own directory."""
    for name, record in artefacts.items():
        (directory / name).mkdir(parents=True)
        (directory / name / records.PROVENANCE_FILE).write_text(
            json.dumps(record), encoding="utf-8"
        )


def _completion(directory: Path, canary: str) -> str | None:
    """Return the completion time the producer would declare for a canary."""
    read = records.read_records(directory, CANARIES)
    return records.canary_completion(
        canary, read.get(canary), commit=COMMIT, job_result="success"
    )


@pytest.mark.parametrize(
    ("first_passed", "second_passed", "expected"),
    [
        pytest.param(False, True, "2026-12-07T11:00:00Z", id="rerun-recovers"),
        pytest.param(True, False, None, id="later-failure-wins"),
    ],
)
def test_the_highest_attempt_decides_the_canary(
    tmp_path: Path, *, first_passed: bool, second_passed: bool, expected: str | None
) -> None:
    """The rerun's record, not the first attempt's, decides the result."""
    _lay_out(
        tmp_path,
        {
            "downstream-canary-provenance-mxd-sqlite-1": _record(
                "mxd-sqlite", passed=first_passed, completed_at="2026-12-07T10:00:00Z"
            ),
            "downstream-canary-provenance-mxd-sqlite-2": _record(
                "mxd-sqlite", passed=second_passed, completed_at="2026-12-07T11:00:00Z"
            ),
        },
    )

    assert _completion(tmp_path, "mxd-sqlite") == expected, (
        "the second attempt's record must decide the canary"
    )


def test_attempts_compare_as_numbers_and_names_do_not_alias(tmp_path: Path) -> None:
    """Attempt 10 beats attempt 9, and a prefixing canary claims nothing else."""
    _lay_out(
        tmp_path,
        {
            "downstream-canary-provenance-ortho-config-9": _record(
                "ortho-config", passed=False, completed_at="2026-12-07T09:00:00Z"
            ),
            "downstream-canary-provenance-ortho-config-10": _record(
                "ortho-config", passed=True, completed_at="2026-12-07T10:00:00Z"
            ),
            "downstream-canary-provenance-ortho-config-windows-11": _record(
                "ortho-config-windows", passed=True, completed_at="2026-12-07T11:00:00Z"
            ),
            "downstream-canary-provenance-mxd-sqlite": _record(
                "mxd-sqlite", passed=True, completed_at="2026-12-07T12:00:00Z"
            ),
        },
    )

    assert _completion(tmp_path, "ortho-config") == "2026-12-07T10:00:00Z", (
        "attempt 10 must outrank attempt 9 numerically"
    )
    assert _completion(tmp_path, "ortho-config-windows") == "2026-12-07T11:00:00Z", (
        "the Windows canary must read its own artefact"
    )
    assert _completion(tmp_path, "mxd-sqlite") is None, (
        "an artefact without a run-attempt suffix must not be read"
    )


@pytest.mark.parametrize(
    ("canary", "expected"),
    [
        pytest.param("ortho-config-windows", "2026-12-07T11:00:00Z", id="named"),
        pytest.param("ortho-config", None, id="other-canary-absent"),
    ],
)
def test_a_lone_artefact_extracted_in_place_is_read(
    tmp_path: Path, canary: str, expected: str | None
) -> None:
    """One matching artefact lands directly in the directory and still counts.

    The download action extracts a single match without a directory named
    after it, so only the Windows canary uploading must still be judged.
    """
    (tmp_path / records.PROVENANCE_FILE).write_text(
        json.dumps(
            _record(
                "ortho-config-windows", passed=True, completed_at="2026-12-07T11:00:00Z"
            )
        ),
        encoding="utf-8",
    )

    assert _completion(tmp_path, canary) == expected, (
        f"the in-place record must decide only the canary it names: {canary}"
    )


def test_an_unreadable_download_directory_yields_no_records(tmp_path: Path) -> None:
    """A missing download directory leaves every canary to fail, not crash."""
    assert records.read_records(tmp_path / "absent", CANARIES) == {}, (
        "an absent download directory must yield no records"
    )


@settings(max_examples=200, deadline=None, derandomize=True)
@given(
    attempts=st.sets(st.integers(min_value=1, max_value=200), min_size=1, max_size=6),
    noise=st.sets(st.integers(min_value=1, max_value=200), max_size=6),
)
def test_latest_attempt_is_the_numeric_maximum(
    attempts: set[int], noise: set[int]
) -> None:
    """The chosen artefact is the canary's largest attempt, whatever surrounds it."""
    names = [f"downstream-canary-provenance-ortho-config-{n}" for n in attempts]
    names += [f"downstream-canary-provenance-ortho-config-windows-{n}" for n in noise]

    assert records.latest_attempt(sorted(names), "ortho-config") == (
        f"downstream-canary-provenance-ortho-config-{max(attempts)}"
    ), f"the largest of {sorted(attempts)} must be chosen"
