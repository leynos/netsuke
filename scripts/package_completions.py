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

    The archive is assembled and validated in a temporary sibling file, then
    moved into place only after every input is checked, so an invalid or empty
    staged file never leaves a truncated archive beside a stale checksum. The
    sidecar is rewritten last, from the final bytes.

    Examples
    --------
    Given ``staging/netsuke`` and the five ``staging/completions/`` scripts, a
    call such as ``package_completions(staging / "netsuke-target.tar.gz",
    staging / "netsuke")`` writes that archive holding the six members and a
    matching ``netsuke-target.tar.gz.sha256`` sidecar. A missing, empty or
    symlinked script raises ``ValueError`` and leaves any existing archive
    untouched.
    """
    destinations = (binary.name, *COMPLETIONS)
    sources = [_staged_source(binary.parent, name) for name in destinations]
    with tempfile.NamedTemporaryFile(
        dir=archive.parent, suffix=".tar.gz", delete=False
    ) as scratch:
        scratch_path = Path(scratch.name)
    # NamedTemporaryFile creates mode 0600; the archive it replaces was written
    # under the umask, so restore that before the rename publishes it.
    umask = os.umask(0)
    os.umask(umask)
    scratch_path.chmod(0o666 & ~umask)
    try:
        with tarfile.open(scratch_path, "w:gz") as package:
            for source, name in zip(sources, destinations, strict=True):
                package.add(source, arcname=name, recursive=False)
        with scratch_path.open("rb") as stream:
            digest = hashlib.file_digest(stream, "sha256").hexdigest()
        scratch_path.replace(archive)
    except BaseException:
        scratch_path.unlink(missing_ok=True)
        raise
    archive.with_name(f"{archive.name}.sha256").write_text(
        f"{digest}  {archive.name}\n", encoding="utf-8", newline="\n"
    )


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
