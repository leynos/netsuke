"""Prove the standalone archive publishes its archive and checksum as a pair.

``scripts/package_completions.py`` rewrites a binary-only binstall archive and
binds its ``.sha256`` sidecar to the final bytes. The archive validation cases
live in ``package_completions_test.py``; this module owns the publication
failure modes, which need a different fixture: a previously published pair,
then a forced fault during the second rename.

Two file renames cannot be atomic as a pair, so the recoverable window is the
one between them. These tests hold that window open and assert the shipped
behaviour: a failed sidecar rename restores the previous archive bytes and
leaves the previous digest in place, and no scratch sibling survives any
failure. They live here rather than in ``package_completions_test.py`` to keep
both modules inside the repository's 400-line file limit.

Run via ``make test-workflow-contracts``.
"""

import runpy
import typing as typ
from pathlib import Path

import pytest
from workflow_loading import REPO_ROOT

MODULE = runpy.run_path(str(REPO_ROOT / "scripts/package_completions.py"))
COMPLETIONS: typ.Final = MODULE["COMPLETIONS"]
SIDECAR_FAILURE = "simulated sidecar rename failure"
ARCHIVE_FAILURE = "simulated archive rename failure"


def _write_staged(directory: Path, binary: str, marker: bytes) -> None:
    """Write the binary and every completion script with a marker payload."""
    (directory / binary).write_bytes(marker + b" binary")
    for name in COMPLETIONS:
        path = directory / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(marker + name.encode())


def _scratch_leftovers(directory: Path) -> list[str]:
    """Return the names of scratch siblings the helper failed to remove."""
    return sorted(path.name for path in directory.glob(".*.tmp"))


def test_publication_failure_restores_the_previous_pair(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    """Fail the sidecar rename after the archive rename and require rollback.

    A failure between the two renames is the only state that can expose a new
    archive beside an old digest. Forcing it here proves the previous pair is
    restored rather than left mismatched.
    """
    assemble = MODULE["package_completions"]
    archive = tmp_path / "netsuke-target.tar.gz"
    binary = tmp_path / "netsuke"
    _write_staged(tmp_path, binary.name, b"first")
    assemble(archive, binary)
    previous_archive = archive.read_bytes()
    previous_sidecar = archive.with_suffix(".gz.sha256").read_bytes()
    _write_staged(tmp_path, binary.name, b"second")

    rename = Path.replace

    def fail_sidecar_rename(self: Path, target: Path) -> Path:
        """Refuse the sidecar rename to simulate a failing second publish."""
        if str(target).endswith(".sha256"):
            raise OSError(SIDECAR_FAILURE)
        return rename(self, target)

    monkeypatch.setattr(Path, "replace", fail_sidecar_rename)
    with pytest.raises(OSError, match=SIDECAR_FAILURE):
        assemble(archive, binary)
    monkeypatch.undo()

    assert archive.read_bytes() == previous_archive, (
        "A failed sidecar rename must restore the previous archive bytes"
    )
    assert archive.with_suffix(".gz.sha256").read_bytes() == previous_sidecar, (
        "A failed sidecar rename must leave the previous checksum in place"
    )
    assert not _scratch_leftovers(tmp_path), (
        "A failed publication must remove its scratch siblings"
    )


def test_failed_archive_rename_leaves_the_previous_pair(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    """Fail the first rename and require both published files to survive.

    The archive rename happens before the sidecar write is published, so a
    fault there must not disturb the pair already on disk.
    """
    assemble = MODULE["package_completions"]
    archive = tmp_path / "netsuke-target.tar.gz"
    binary = tmp_path / "netsuke"
    _write_staged(tmp_path, binary.name, b"first")
    assemble(archive, binary)
    previous_archive = archive.read_bytes()
    previous_sidecar = archive.with_suffix(".gz.sha256").read_bytes()
    _write_staged(tmp_path, binary.name, b"second")

    def fail_archive_rename(self: Path, target: Path) -> Path:
        """Refuse every rename to simulate a failing first publish."""
        raise OSError(ARCHIVE_FAILURE)

    monkeypatch.setattr(Path, "replace", fail_archive_rename)
    with pytest.raises(OSError, match=ARCHIVE_FAILURE):
        assemble(archive, binary)
    monkeypatch.undo()

    assert archive.read_bytes() == previous_archive, (
        "A failed archive rename must leave the previous archive untouched"
    )
    assert archive.with_suffix(".gz.sha256").read_bytes() == previous_sidecar, (
        "A failed archive rename must leave the previous checksum untouched"
    )
    assert not _scratch_leftovers(tmp_path), (
        "A failed publication must remove its scratch siblings"
    )
