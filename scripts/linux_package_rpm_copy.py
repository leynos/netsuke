"""Stage and query a private RPM copy so macros cannot reach the operand.

RPM treats non-package input as a manifest and macro-expands both manifest
lines and pathname operands. The validator therefore stages one immutable copy
under a fixed, macro-free name and queries that copy in a private directory.
``--nomanifest`` and the ``--`` terminator are retained as defence in depth.
"""

import contextlib
import os
import pathlib
import shutil
import stat
import tempfile
import typing as typ

from linux_package_validation_errors import (
    PackageValidationError,
    PackageValidationIssue,
)

if typ.TYPE_CHECKING:
    import collections.abc as cabc

    from linux_package_inspector import PackageInspector

#: RPM's lead magic: the first bytes of a binary package, never a manifest.
_RPM_LEAD_MAGIC = b"\xed\xab\xee\xdb"
#: The macro-free name under which every RPM query reads its private copy.
_RPM_COPY_NAME = "package.rpm"
_RPM_OPERAND = f"./{_RPM_COPY_NAME}"
_COPY_MODE = 0o600
_READ_ONLY_MODE = 0o400
# Windows has no descriptor-level equivalents; Linux package validation is the
# consumer, so an absent flag degrades to the platform's default behaviour.
_NO_FOLLOW = getattr(os, "O_NOFOLLOW", 0)
_NON_BLOCKING = getattr(os, "O_NONBLOCK", 0)
_CLOSE_ON_EXEC = getattr(os, "O_CLOEXEC", 0)


def _wrap_source_descriptor(descriptor: int, package: pathlib.Path) -> typ.IO[bytes]:
    """Wrap the raw descriptor, closing it when wrapping fails.

    Returns
    -------
    IO[bytes]
        The binary file object that owns the descriptor.

    Raises
    ------
    PackageValidationError
        If the descriptor cannot be wrapped as a binary file.
    """
    try:
        return os.fdopen(descriptor, "rb")
    except OSError as error:
        # fdopen rejects a directory descriptor before the fstat recheck, so
        # close the raw descriptor rather than leaking it.
        with contextlib.suppress(OSError):
            os.close(descriptor)
        raise PackageValidationError(
            PackageValidationIssue.PACKAGE_OPEN, (package.name, error)
        ) from error


@contextlib.contextmanager
def _open_package_source(package: pathlib.Path) -> cabc.Iterator[typ.IO[bytes]]:
    """Yield the sole descriptor from which the private copy is made.

    The descriptor refuses a symlink and does not block on a replaced FIFO,
    and the file type is rechecked after opening so a path swapped between the
    initial suffix search and the copy cannot redirect it.

    Yields
    ------
    IO[bytes]
        The opened regular-file descriptor positioned at its start.

    Raises
    ------
    PackageValidationError
        If the package cannot be opened or is not a regular file.
    """
    flags = os.O_RDONLY | _NO_FOLLOW | _NON_BLOCKING | _CLOSE_ON_EXEC
    try:
        descriptor = os.open(package, flags)
    except OSError as error:
        raise PackageValidationError(
            PackageValidationIssue.PACKAGE_OPEN, (package.name, error)
        ) from error
    with _wrap_source_descriptor(descriptor, package) as source:
        try:
            mode = os.fstat(source.fileno()).st_mode
        except OSError as error:
            raise PackageValidationError(
                PackageValidationIssue.PACKAGE_OPEN, (package.name, error)
            ) from error
        if not stat.S_ISREG(mode):
            raise PackageValidationError(
                PackageValidationIssue.PACKAGE_REGULAR, (package.name,)
            )
        yield source


def _create_private_copy(destination: pathlib.Path, package_name: str) -> typ.IO[bytes]:
    """Create the exclusive private copy file and return its binary sink.

    Returns
    -------
    IO[bytes]
        The newly created private file opened for writing.

    Raises
    ------
    PackageValidationError
        If the destination exists, is a link, or cannot be created.
    """
    flags = os.O_WRONLY | os.O_CREAT | os.O_EXCL | _NO_FOLLOW | _CLOSE_ON_EXEC
    try:
        descriptor = os.open(destination, flags, _COPY_MODE)
    except OSError as error:
        raise PackageValidationError(
            PackageValidationIssue.PACKAGE_STAGE, (package_name, error)
        ) from error
    try:
        return os.fdopen(descriptor, "wb")
    except OSError as error:
        with contextlib.suppress(OSError):
            os.close(descriptor)
        raise PackageValidationError(
            PackageValidationIssue.PACKAGE_STAGE, (package_name, error)
        ) from error


def _copy_package_bytes(
    source: typ.IO[bytes], sink: typ.IO[bytes], package_name: str
) -> None:
    """Copy the source bytes into the private sink.

    Raises
    ------
    PackageValidationError
        If the copy itself fails.
    """
    try:
        shutil.copyfileobj(source, sink)
    except OSError as error:
        raise PackageValidationError(
            PackageValidationIssue.PACKAGE_COPY, (package_name, error)
        ) from error


def _protect_copy(destination: pathlib.Path, package_name: str) -> None:
    """Make the completed private copy read-only.

    Raises
    ------
    PackageValidationError
        If the read-only mode cannot be applied.
    """
    try:
        destination.chmod(_READ_ONLY_MODE)
    except OSError as error:
        raise PackageValidationError(
            PackageValidationIssue.PACKAGE_PROTECT, (package_name, error)
        ) from error


def _write_read_only_copy(
    source: typ.IO[bytes], destination: pathlib.Path, package_name: str
) -> None:
    """Copy the opened source into a new private file and make it read-only.

    Raises
    ------
    PackageValidationError
        If the destination cannot be created exclusively, the copy fails, a
        buffered write fails while the sink closes, or the read-only mode
        cannot be applied.
    """
    try:
        with _create_private_copy(destination, package_name) as sink:
            _copy_package_bytes(source, sink, package_name)
    except OSError as error:
        # The buffered sink flushes on close, so a full disk can surface here
        # rather than inside copyfileobj; classify it like any copy failure.
        raise PackageValidationError(
            PackageValidationIssue.PACKAGE_COPY, (package_name, error)
        ) from error
    _protect_copy(destination, package_name)


def _require_rpm_lead(destination: pathlib.Path, package_name: str) -> None:
    """Require the staged copy to begin with RPM's binary-package lead magic.

    Raises
    ------
    PackageValidationError
        If the copy cannot be read or starts with anything but the lead magic,
        which classifies textual manifests and foreign content as non-RPM.
    """
    try:
        with destination.open("rb") as stream:
            lead = stream.read(len(_RPM_LEAD_MAGIC))
    except OSError as error:
        raise PackageValidationError(
            PackageValidationIssue.PACKAGE_COPY, (package_name, error)
        ) from error
    if lead != _RPM_LEAD_MAGIC:
        raise PackageValidationError(
            PackageValidationIssue.PACKAGE_LEAD, (package_name,)
        )


@contextlib.contextmanager
def staged_rpm_copy(package: pathlib.Path) -> cabc.Iterator[pathlib.Path]:
    """Stage one private, read-only copy of ``package`` and yield its directory.

    The lead-magic check refuses textual manifests before RPM can interpret
    them. The directory's default ``0700`` mode and the copy's fixed name keep
    the caller's path and any macro syntax out of the query.

    Yields
    ------
    pathlib.Path
        The private directory holding the read-only ``package.rpm`` copy.

    Raises
    ------
    PackageValidationError
        If the private directory, the copy, or the lead-magic check fails.
    """
    try:
        directory_context = tempfile.TemporaryDirectory(prefix="netsuke-rpm-")
    except OSError as error:
        raise PackageValidationError(
            PackageValidationIssue.PACKAGE_DIRECTORY, (package.name, error)
        ) from error
    directory = pathlib.Path(directory_context.name)
    try:
        destination = directory / _RPM_COPY_NAME
        with _open_package_source(package) as source:
            _write_read_only_copy(source, destination, package.name)
        _require_rpm_lead(destination, package.name)
        yield directory
    finally:
        # A cleanup failure must not replace the validation error in flight.
        with contextlib.suppress(OSError):
            directory_context.cleanup()


def read_rpm_tag(inspector: PackageInspector, tag: str) -> str:
    """Read an RPM tag and map RPM's ``(none)`` marker to an empty value.

    The operand is the fixed ``./package.rpm`` name resolved in the private
    child directory. ``--nomanifest`` refuses manifest fallback, and the
    ``--`` terminator ensures the operand cannot be read as an option even
    when the caller's package name begins with a hyphen.

    Returns
    -------
    str
        The tag value, or an empty string for RPM's ``(none)`` marker.
    """
    value = inspector.text(
        [
            inspector.command,
            "-qp",
            "--nomanifest",
            "--queryformat",
            f"%{{{tag}}}",
            "--",
            _RPM_OPERAND,
        ],
        tag,
    )
    return "" if value == "(none)" else value
