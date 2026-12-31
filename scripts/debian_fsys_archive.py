"""Inspect one uncompressed Debian filesystem tar without retaining its members."""

import dataclasses
import pathlib
import tarfile
import typing as typ

from linux_package_validation_errors import (
    PackageValidationError,
    PackageValidationIssue,
)

if typ.TYPE_CHECKING:
    import collections.abc as cabc
    import io

MAX_ARCHIVE_BYTES = 256 * 1024 * 1024
MAX_MEMBERS = 4096
MAX_COPYRIGHT_BYTES = 1024 * 1024
_MAX_HEADER_BYTES = 1024 * 1024
_CHUNK = 64 * 1024


@dataclasses.dataclass(slots=True)
class _Budget:
    """Charge expanded bytes once, including lookahead and trailing output."""

    source: io.Reader[bytes]
    package: str
    served: int = 0
    header_start: int | None = 0

    def refuse(self, units: str, maximum: int, observed: int) -> typ.Never:
        """Reject a limit violation without exposing archive contents.

        Raises
        ------
        PackageValidationError
            Always, naming the exceeded budget.
        """
        raise PackageValidationError(
            PackageValidationIssue.ARCHIVE_LIMIT,
            (self.package, maximum, units, observed),
        )

    def read(self, size: int = -1, /) -> bytes:
        """Probe at most one byte past the active limits, including tar padding."""
        allowance = MAX_ARCHIVE_BYTES - self.served
        if self.header_start is not None:
            allowance = min(
                allowance, self.header_start + _MAX_HEADER_BYTES - self.served
            )
        requested = min(_CHUNK, size if size >= 0 else _CHUNK, allowance + 1)
        data = self.source.read(requested)
        self.served += len(data)
        if self.served > MAX_ARCHIVE_BYTES:
            self.refuse("expanded bytes", MAX_ARCHIVE_BYTES, self.served)
        if (
            self.header_start is not None
            and self.served - self.header_start > _MAX_HEADER_BYTES
        ):
            self.refuse(
                "header bytes", _MAX_HEADER_BYTES, self.served - self.header_start
            )
        return data


@dataclasses.dataclass(slots=True)
class Copyright:
    """Keep just the first match and the count needed for duplicate diagnostics."""

    matches: int = 0
    regular: bool = False
    contents: bytes | None = None

    def record(
        self, archive: tarfile.TarFile, member: tarfile.TarInfo, budget: _Budget
    ) -> None:
        """Read at most one regular member after checking its logical size."""
        self.matches += 1
        if self.matches != 1 or not member.isfile():
            return
        self.regular = True
        if member.size > MAX_COPYRIGHT_BYTES:
            budget.refuse("copyright bytes", MAX_COPYRIGHT_BYTES, member.size)
        contents = archive.extractfile(member)
        if contents is not None:
            with contents:
                data = contents.read(MAX_COPYRIGHT_BYTES + 1)
                if len(data) == member.size:
                    self.contents = data


def _scan(budget: _Budget, path: pathlib.PurePosixPath) -> Copyright:
    """Walk the uncompressed stream once, including PAX and GNU header overhead."""
    result = Copyright()
    # Python 3.14 supports stream=True to discard member history. The pinned
    # typechecker's tarfile.open overloads omit that keyword.
    open_tar = typ.cast("cabc.Callable[..., tarfile.TarFile]", tarfile.open)
    # One block at a time prevents prefetching a refused copyright body.
    with open_tar(
        fileobj=budget, mode="r|", stream=True, bufsize=tarfile.BLOCKSIZE
    ) as archive:
        for count, member in enumerate(archive, 1):
            if count > MAX_MEMBERS:
                budget.refuse("archive members", MAX_MEMBERS, count)
            budget.header_start = None
            if pathlib.PurePosixPath(member.name) == path:
                result.record(archive, member, budget)
            # next() skips the previous member's body before consuming the
            # next header. Charge header lookahead from that absolute offset.
            budget.header_start = archive.offset
    return result


def scan(
    source: io.Reader[bytes], package: str, path: pathlib.PurePosixPath
) -> Copyright | PackageValidationError:
    """Drain through EOF so the command status takes precedence over parser errors."""
    budget = _Budget(source, package)
    try:
        result = _scan(budget, path)
    except PackageValidationError:
        raise
    except (tarfile.TarError, ValueError, OverflowError, RecursionError) as error:
        result = PackageValidationError(
            PackageValidationIssue.INVALID_ARCHIVE, (package, error)
        )
    budget.header_start = None
    while budget.read(_CHUNK):
        pass
    return result
