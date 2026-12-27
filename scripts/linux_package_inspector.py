"""Run Debian and RPM package queries through an injectable command runner.

Text fields share launch, exit-status and UTF-8 handling. The binary Debian
filesystem query has its own streaming launcher to bound expanded output.
"""

import collections.abc as cabc
import dataclasses
import subprocess  # ruff: ignore[suspicious-subprocess-import] - package queries.
import typing as typ

from debian_fsys_process import ArchiveLauncher, launch
from linux_package_validation_errors import (
    PackageValidationError,
    PackageValidationIssue,
)

if typ.TYPE_CHECKING:
    import pathlib

type SubprocessRunner = cabc.Callable[..., subprocess.CompletedProcess[bytes]]


@dataclasses.dataclass(frozen=True, slots=True)
class PackageInspector:
    """Run Debian and RPM queries through an injectable command runner.

    ``package`` keeps the caller-supplied path so diagnostics name the
    original basename, while ``cwd`` optionally selects a private child
    working directory, as the staged RPM copy requires.
    """

    command: str
    package: pathlib.Path
    runner: SubprocessRunner
    cwd: pathlib.Path | None = None
    launcher: ArchiveLauncher = launch

    def run(self, argv: list[str], field: str) -> bytes:
        """Run one query and return stdout bytes or raise a classified failure."""
        try:
            result = self.runner(argv, capture_output=True, check=False, cwd=self.cwd)
        except OSError as error:
            raise PackageValidationError(
                PackageValidationIssue.COMMAND_LAUNCH,
                (self.package.name, field, error),
            ) from error
        if result.returncode:
            detail = result.stderr.decode("utf-8", errors="replace").strip()
            raise PackageValidationError(
                PackageValidationIssue.COMMAND_FAILED,
                (self.package.name, field, result.returncode, detail),
            )
        return result.stdout

    def text(self, argv: list[str], field: str) -> str:
        """Decode one query's UTF-8 stdout, such as ``b"ISC"`` as ``"ISC"``."""
        output = self.run(argv, field)
        try:
            return output.decode("utf-8").strip()
        except UnicodeDecodeError as error:
            raise PackageValidationError(
                PackageValidationIssue.INVALID_UTF8, (self.package.name, field)
            ) from error
