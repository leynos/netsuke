"""Bundle the Netsuke executable and five staged shell completion scripts.

Users who install through binstall can extract matching scripts from the archive.
The build-and-package workflow calls this script for each target. It replaces
the SHA-256 sidecar before the producer records the final archive and digest.
"""

import hashlib
import os
import sys
import tarfile
import tempfile
from pathlib import Path

COMPLETIONS = (
    "completions/bash/netsuke",
    "completions/zsh/_netsuke",
    "completions/fish/netsuke.fish",
    "completions/elvish/netsuke.elv",
    "completions/powershell/_netsuke.ps1",
)


def package_completions(archive: Path, binary: Path) -> None:
    """Replace the binary-only archive and bind its sidecar to the final bytes.

    The archive and its checksum are assembled in temporary siblings, and every
    staged input is validated before either is written, so invalid input never
    touches the published pair. Publication then renames both files in turn and
    restores the previous bytes if the second rename fails, so a failure leaves
    the old archive and checksum together rather than a new archive beside a
    stale digest. Two renames are not atomic as a pair: a process killed between
    them can still expose the new archive with the previous sidecar. The
    workflow runs this script alone per target, so no concurrent writer can
    interleave.

    Examples
    --------
    Given ``staging/netsuke`` and the five ``staging/completions/`` scripts, a
    call such as ``package_completions(staging / "netsuke-target.tar.gz",
    staging / "netsuke")`` writes that archive holding the six members and a
    matching ``netsuke-target.tar.gz.sha256`` sidecar. A missing, empty or
    symlinked script raises ``ValueError`` and leaves any existing pair
    untouched.
    """
    destinations = (binary.name, *COMPLETIONS)
    sources = [_staged_source(binary.parent, name) for name in destinations]
    sidecar = archive.with_name(f"{archive.name}.sha256")
    scratch: list[Path] = []
    try:
        scratch_archive = _scratch_sibling(archive)
        scratch.append(scratch_archive)
        scratch_sidecar = _scratch_sibling(sidecar)
        scratch.append(scratch_sidecar)
        _build_archive(scratch_archive, sources, destinations)
        digest = _sha256(scratch_archive)
        scratch_sidecar.write_text(
            f"{digest}  {archive.name}\n", encoding="utf-8", newline="\n"
        )
        _publish_pair(scratch_archive, archive, scratch_sidecar, sidecar)
    finally:
        _discard(scratch)


def _scratch_sibling(target: Path) -> Path:
    """Create an empty sibling file for an atomic replacement of ``target``.

    ``NamedTemporaryFile`` creates mode 0600; the files it replaces are written
    under the umask, so restore that before publication. A failure while
    adjusting the mode removes the scratch file rather than leaking it.

    Returns
    -------
    Path
        The scratch path, which the caller owns and must remove.
    """
    with tempfile.NamedTemporaryFile(
        dir=target.parent, prefix=f".{target.name}.", suffix=".tmp", delete=False
    ) as scratch:
        path = Path(scratch.name)
    try:
        umask = os.umask(0)
        os.umask(umask)
        path.chmod(0o666 & ~umask)
    except BaseException:
        path.unlink(missing_ok=True)
        raise
    return path


def _build_archive(
    path: Path, sources: list[Path], destinations: tuple[str, ...]
) -> None:
    """Write the gzip archive holding each validated source under its name."""
    with tarfile.open(path, "w:gz") as package:
        for source, name in zip(sources, destinations, strict=True):
            package.add(source, arcname=name, recursive=False)


def _sha256(path: Path) -> str:
    """Return the hexadecimal SHA-256 digest of a file's bytes."""
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def _publish_pair(
    scratch_archive: Path, archive: Path, scratch_sidecar: Path, sidecar: Path
) -> None:
    """Rename the archive and its sidecar into place as one recoverable pair.

    The published files are small, so their previous bytes are held in memory
    and restored if either rename fails. Only a file whose rename actually
    succeeded is restored, so a failure on the first rename leaves both
    published files untouched. If a restore itself fails, the previous bytes are
    also written to a preserved ``.recovery`` sibling and noted on the original
    error, so the lost archive is recoverable after the process exits and the
    publication error still propagates rather than being masked.
    """
    previous_archive = _snapshot(archive)
    previous_sidecar = _snapshot(sidecar)
    published: list[tuple[Path, bytes | None]] = []
    try:
        scratch_archive.replace(archive)
        published.append((archive, previous_archive))
        scratch_sidecar.replace(sidecar)
        published.append((sidecar, previous_sidecar))
    except BaseException as error:
        _roll_back(published, error)
        raise


def _roll_back(
    published: list[tuple[Path, bytes | None]], error: BaseException
) -> None:
    """Restore each renamed file, preserving its bytes if the restore fails."""
    for path, previous in reversed(published):
        try:
            _restore(path, previous)
        except OSError as rollback_error:
            _note_failed_restore(path, previous, error, rollback_error)


def _note_failed_restore(
    path: Path,
    previous: bytes | None,
    error: BaseException,
    rollback_error: OSError,
) -> None:
    """Record a failed restore, preserving the bytes it could not write back."""
    recovery = path.with_name(f"{path.name}.recovery")
    try:
        if previous is None:
            recovery.unlink(missing_ok=True)
        else:
            recovery.write_bytes(previous)
    except OSError as save_error:
        error.add_note(
            f"rollback of {path.name} failed: {rollback_error}; "
            f"could not preserve previous bytes at {recovery}: {save_error}"
        )
        return
    error.add_note(
        f"rollback of {path.name} failed: {rollback_error}; "
        f"previous bytes preserved at {recovery}"
    )


def _snapshot(path: Path) -> bytes | None:
    """Return a file's bytes, or ``None`` when it does not exist yet."""
    return path.read_bytes() if path.is_file() else None


def _restore(path: Path, content: bytes | None) -> None:
    """Return a published file to its prior bytes, removing it if it was new.

    Restoring through a renamed scratch sibling keeps the published file whole:
    writing its bytes in place would truncate it first, so a failure part-way
    through would leave a partial file beside a stale digest.
    """
    if content is None:
        path.unlink(missing_ok=True)
        return
    scratch = _scratch_sibling(path)
    try:
        scratch.write_bytes(content)
        scratch.replace(path)
    finally:
        _discard([scratch])


def _discard(paths: list[Path]) -> None:
    """Remove scratch files without letting a removal failure mask a real error."""
    for path in paths:
        try:
            path.unlink(missing_ok=True)
        except OSError:
            # A leftover scratch file is harmless; a masked publication error
            # is not, so removal failures here are deliberately swallowed.
            continue


def _staged_source(directory: Path, name: str) -> Path:
    """Return a validated staged file, rejecting missing, empty and symlink input."""
    source = directory / name
    if source.is_symlink() or not source.is_file():
        msg = f"Missing or invalid staged file: {source}"
        raise ValueError(msg)
    if not source.stat().st_size:
        msg = f"Empty staged file: {source}"
        raise ValueError(msg)
    return source


if __name__ == "__main__":
    package_completions(Path(sys.argv[1]), Path(sys.argv[2]))
