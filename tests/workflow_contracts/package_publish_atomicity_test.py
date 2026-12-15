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

import itertools
import runpy
import typing as typ
from pathlib import Path

import pytest
from workflow_loading import REPO_ROOT

MODULE = runpy.run_path(str(REPO_ROOT / "scripts/package_completions.py"))
COMPLETIONS: typ.Final = MODULE["COMPLETIONS"]
SIDECAR_FAILURE = "simulated sidecar rename failure"
ARCHIVE_FAILURE = "simulated archive rename failure"
ROLLBACK_FAILURE = "simulated rollback failure"
CLEANUP_FAILURE = "simulated scratch cleanup failure"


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


def test_rollback_failure_does_not_mask_the_publication_error(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    """Fail publication and then the rollback, and keep the publication error.

    A rollback that fails must be reported as a note on the original failure,
    not replace it, so the caller learns why publication failed rather than only
    that recovery failed. This test does not assert the archive is restored: the
    point is the failure it is forced through, and the successful-restore path
    is covered by ``test_publication_failure_restores_the_previous_pair``.
    """
    assemble = MODULE["package_completions"]
    archive = tmp_path / "netsuke-target.tar.gz"
    binary = tmp_path / "netsuke"
    _write_staged(tmp_path, binary.name, b"first")
    assemble(archive, binary)
    _write_staged(tmp_path, binary.name, b"second")

    calls = itertools.count(1)
    rename = Path.replace

    def fail_selected_renames(self: Path, target: Path) -> Path:
        """Succeed the archive publish, fail the sidecar publish and archive restore.

        Call order is the archive rename, the sidecar rename, then the archive
        restore. Failing calls two and three forces both the publication fault
        and a rollback fault, which is the masking case under test.

        Returns
        -------
        Path
            The destination, for the renames that are allowed to succeed.

        Raises
        ------
        OSError
            On the sidecar publish and the archive restore.
        """
        call = next(calls)
        if call in {2, 3}:
            raise OSError(SIDECAR_FAILURE if call == 2 else ROLLBACK_FAILURE)
        return rename(self, target)

    monkeypatch.setattr(Path, "replace", fail_selected_renames)
    with pytest.raises(OSError, match=SIDECAR_FAILURE) as raised:
        assemble(archive, binary)
    monkeypatch.undo()

    notes = getattr(raised.value, "__notes__", [])
    assert any(ROLLBACK_FAILURE in note for note in notes), (
        f"the rollback failure must be recorded as a note, got {notes!r}"
    )


def test_first_rename_failure_leaves_the_pair_unrestored(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    """Fail the first rename and prove no rollback rewrites either file."""
    assemble = MODULE["package_completions"]
    archive = tmp_path / "netsuke-target.tar.gz"
    binary = tmp_path / "netsuke"
    _write_staged(tmp_path, binary.name, b"first")
    assemble(archive, binary)
    previous_archive = archive.read_bytes()
    previous_sidecar = archive.with_suffix(".gz.sha256").read_bytes()
    _write_staged(tmp_path, binary.name, b"second")

    writes: list[str] = []
    real_write_bytes = Path.write_bytes

    def fail_archive_rename(self: Path, target: Path) -> Path:
        """Refuse the first rename so nothing is published."""
        raise OSError(ARCHIVE_FAILURE)

    def record_scratch_write(self: Path, data: bytes) -> int:
        """Record any write the rollback must not perform."""
        writes.append(self.name)
        return real_write_bytes(self, data)

    monkeypatch.setattr(Path, "replace", fail_archive_rename)
    monkeypatch.setattr(Path, "write_bytes", record_scratch_write)
    with pytest.raises(OSError, match=ARCHIVE_FAILURE):
        assemble(archive, binary)
    monkeypatch.undo()

    assert archive.read_bytes() == previous_archive, (
        "A failed first rename must leave the archive untouched"
    )
    assert archive.with_suffix(".gz.sha256").read_bytes() == previous_sidecar, (
        "A failed first rename must leave the checksum untouched"
    )
    assert not writes, f"A failed first rename must not rewrite any file: {writes!r}"


def test_double_failure_preserves_the_previous_archive_for_recovery(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    """Fail the sidecar publish and the archive restore, and keep a recovery copy.

    When both the publication and its rollback fail, the previous archive bytes
    cannot be restored in place, so they must survive at a ``.recovery`` sibling
    for the operator. The publication error still propagates.
    """
    assemble = MODULE["package_completions"]
    archive = tmp_path / "netsuke-target.tar.gz"
    binary = tmp_path / "netsuke"
    _write_staged(tmp_path, binary.name, b"first")
    assemble(archive, binary)
    previous_archive = archive.read_bytes()
    _write_staged(tmp_path, binary.name, b"second")

    calls = itertools.count(1)
    rename = Path.replace

    def fail_sidecar_and_archive_restore(self: Path, target: Path) -> Path:
        """Succeed the archive publish, fail the sidecar publish and the restore.

        Returns
        -------
        Path
            The destination, for the rename that is allowed to succeed.

        Raises
        ------
        OSError
            On the sidecar publish and the archive restore.
        """
        call = next(calls)
        if call == 2:
            raise OSError(SIDECAR_FAILURE)
        if call == 3:
            raise OSError(ROLLBACK_FAILURE)
        return rename(self, target)

    monkeypatch.setattr(Path, "replace", fail_sidecar_and_archive_restore)
    with pytest.raises(OSError, match=SIDECAR_FAILURE) as raised:
        assemble(archive, binary)
    monkeypatch.undo()

    recovery = archive.with_name(f"{archive.name}.recovery")
    assert recovery.read_bytes() == previous_archive, (
        "The previous archive must be preserved for recovery when restore fails"
    )
    notes = getattr(raised.value, "__notes__", [])
    assert any(recovery.name in note for note in notes), (
        f"the recovery location must be recorded as a note, got {notes!r}"
    )


def test_scratch_cleanup_failure_does_not_mask_the_publication_error(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    """Make a scratch removal fail and keep the publication error as the cause."""
    assemble = MODULE["package_completions"]
    archive = tmp_path / "netsuke-target.tar.gz"
    binary = tmp_path / "netsuke"
    _write_staged(tmp_path, binary.name, b"first")
    assemble(archive, binary)
    _write_staged(tmp_path, binary.name, b"second")

    def fail_archive_rename(self: Path, target: Path) -> Path:
        """Refuse the first rename so publication fails on the archive."""
        raise OSError(ARCHIVE_FAILURE)

    def fail_unlink(self: Path, *, missing_ok: bool = False) -> None:
        """Refuse every scratch removal, as a full or locked filesystem might."""
        raise OSError(CLEANUP_FAILURE)

    monkeypatch.setattr(Path, "replace", fail_archive_rename)
    monkeypatch.setattr(Path, "unlink", fail_unlink)
    with pytest.raises(OSError, match=ARCHIVE_FAILURE):
        assemble(archive, binary)
    monkeypatch.undo()
