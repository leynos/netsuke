"""Bundle the Netsuke executable and five staged shell completion scripts.

Users who install through binstall can extract matching scripts from the archive.
The build-and-package workflow calls this script for each target. It replaces
the SHA-256 sidecar before the producer records the final archive and digest.
"""

import hashlib
import sys
import tarfile
from pathlib import Path

COMPLETIONS = (
    "completions/bash/netsuke",
    "completions/zsh/_netsuke",
    "completions/fish/netsuke.fish",
    "completions/elvish/netsuke.elv",
    "completions/powershell/_netsuke.ps1",
)


def package_completions(archive: Path, binary: Path) -> None:
    """Replace the binary-only archive and bind its sidecar to the final bytes."""
    with tarfile.open(archive, "w:gz") as package:
        for name in (binary.name, *COMPLETIONS):
            source = binary.parent / name
            if source.is_symlink() or not source.is_file():
                msg = f"Missing or invalid staged file: {source}"
                raise ValueError(msg)
            if not source.stat().st_size:
                msg = f"Empty staged file: {source}"
                raise ValueError(msg)
            package.add(source, arcname=name, recursive=False)
    with archive.open("rb") as stream:
        digest = hashlib.file_digest(stream, "sha256").hexdigest()
    archive.with_name(f"{archive.name}.sha256").write_text(
        f"{digest}  {archive.name}\n", encoding="utf-8", newline="\n"
    )


if __name__ == "__main__":
    package_completions(Path(sys.argv[1]), Path(sys.argv[2]))
