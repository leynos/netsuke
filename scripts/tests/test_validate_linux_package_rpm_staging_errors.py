"""Specify the classified failures of the private RPM staging helper.

Staging has one classified branch per way a private copy can fail: an
unopenable or symlinked source, a non-regular source, an occupied copy, an
unprotectable copy, a missing private directory, and an unreadable lead check.
These tests exercise each branch directly, so removing a guard fails a test
rather than silently widening acceptance.
"""

import dataclasses
import errno
import io
import os
import pathlib
import typing as typ

import pytest
from linux_package_validation_fixtures import RPM_LEAD_MAGIC, load_rpm_copy

if typ.TYPE_CHECKING:
    import collections.abc as cabc
    import types


def _lead_package(tmp_path: pathlib.Path) -> pathlib.Path:
    """Write a minimal package that passes the lead-magic check."""
    source = tmp_path / "package-source.rpm"
    source.write_bytes(RPM_LEAD_MAGIC + b"package bytes")
    return source


class _PreparedDirectory:
    """Stand in for TemporaryDirectory with a prepared directory on disk."""

    def __init__(self, directory: pathlib.Path) -> None:
        """Record the prepared directory's path."""
        self.name = str(directory)

    def cleanup(self) -> None:
        """Leave the prepared directory in place for the test to inspect."""


def _assert_staging_failure(
    module: types.ModuleType,
    source: pathlib.Path,
    issue: object,
    message: str,
) -> None:
    """Assert that staging ``source`` fails with the classified ``issue``."""
    with (
        pytest.raises(module.PackageValidationError) as excinfo,
        module.staged_rpm_copy(source),
    ):
        pytest.fail(message)
    assert excinfo.value.issue is issue, message


def test_staged_rpm_copy_rejects_a_symlink_source(
    tmp_path: pathlib.Path,
) -> None:
    """Refuse a symlink before copying its target's bytes."""
    module = load_rpm_copy()
    target = tmp_path / "target.rpm"
    target.write_bytes(RPM_LEAD_MAGIC + b"target bytes")
    link = tmp_path / "link.rpm"
    link.symlink_to(target)

    _assert_staging_failure(
        module,
        link,
        module.PackageValidationIssue.PACKAGE_OPEN,
        "a symlink must be refused at open time",
    )


@pytest.mark.skipif(
    not hasattr(os, "mkfifo"), reason="the non-regular-source probe needs mkfifo"
)
def test_staged_rpm_copy_rejects_a_non_regular_source(
    tmp_path: pathlib.Path,
) -> None:
    """Reject a FIFO even though a nonblocking open succeeds."""
    module = load_rpm_copy()
    fifo = tmp_path / "fifo.rpm"
    os.mkfifo(fifo)

    _assert_staging_failure(
        module,
        fifo,
        module.PackageValidationIssue.PACKAGE_REGULAR,
        "the fstat recheck must classify a FIFO as non-regular",
    )


def test_staged_rpm_copy_refuses_an_occupied_private_copy(
    tmp_path: pathlib.Path,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    """Report an occupied package.rpm instead of overwriting it."""
    module = load_rpm_copy()
    source = _lead_package(tmp_path)
    prepared = tmp_path / "private"
    prepared.mkdir()
    (prepared / "package.rpm").write_bytes(b"occupied")
    monkeypatch.setattr(
        module.tempfile,
        "TemporaryDirectory",
        lambda *args, **kwargs: _PreparedDirectory(prepared),
    )

    _assert_staging_failure(
        module,
        source,
        module.PackageValidationIssue.PACKAGE_STAGE,
        "exclusive creation must refuse a pre-existing copy",
    )


def _deny_chmod(
    self: pathlib.Path, mode: int, *args: object, **kwargs: object
) -> typ.NoReturn:
    """Refuse every permission change."""
    message = "permission denied"
    raise OSError(message)


def _deny_open(self: pathlib.Path, *args: object, **kwargs: object) -> typ.NoReturn:
    """Refuse every path read."""
    message = "read denied"
    raise OSError(message)


@dataclasses.dataclass(frozen=True, slots=True)
class PathFailureCase:
    """Describe one Path method whose failure staging must classify."""

    attribute: str
    denial: cabc.Callable[..., typ.NoReturn]
    issue_name: str
    message: str


_PATH_FAILURE_CASES = [
    pytest.param(
        PathFailureCase(
            "chmod",
            _deny_chmod,
            "PACKAGE_PROTECT",
            "a failed read-only change must stay classified",
        ),
        id="protect",
    ),
    pytest.param(
        PathFailureCase(
            "open",
            _deny_open,
            "PACKAGE_COPY",
            "a lead-check read failure must stay classified",
        ),
        id="lead-read",
    ),
]


@pytest.mark.parametrize("case", _PATH_FAILURE_CASES)
def test_staged_rpm_copy_classifies_path_failures(
    case: PathFailureCase,
    tmp_path: pathlib.Path,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    """Classify a failing Path operation during staging."""
    module = load_rpm_copy()
    source = _lead_package(tmp_path)
    monkeypatch.setattr(pathlib.Path, case.attribute, case.denial)
    _assert_staging_failure(
        module,
        source,
        getattr(module.PackageValidationIssue, case.issue_name),
        case.message,
    )


def test_staged_rpm_copy_reports_a_missing_private_directory(
    tmp_path: pathlib.Path,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    """Classify a temporary-directory creation failure and copy nothing."""
    module = load_rpm_copy()
    source = _lead_package(tmp_path)

    def deny_directory(*args: object, **kwargs: object) -> object:
        """Refuse every temporary-directory request."""
        message = "no temporary directory"
        raise OSError(message)

    monkeypatch.setattr(module.tempfile, "TemporaryDirectory", deny_directory)

    _assert_staging_failure(
        module,
        source,
        module.PackageValidationIssue.PACKAGE_DIRECTORY,
        "a staging-directory failure must stay classified",
    )
    assert not list(tmp_path.rglob("package.rpm")), (
        "no private copy may be created when the directory cannot be made"
    )


@dataclasses.dataclass(frozen=True, slots=True)
class FdopenFailureCase:
    """Describe which descriptor wrapping call fails and how it is classified."""

    fail_on_call: int
    issue_name: str
    message: str


_FDOPEN_FAILURE_CASES = [
    pytest.param(
        FdopenFailureCase(
            1,
            "PACKAGE_OPEN",
            "a source descriptor that cannot be wrapped must stay an open failure",
        ),
        id="source",
    ),
    pytest.param(
        FdopenFailureCase(
            2,
            "PACKAGE_STAGE",
            "a private sink that cannot be wrapped must stay a staging failure",
        ),
        id="sink",
    ),
]


@pytest.mark.parametrize("case", _FDOPEN_FAILURE_CASES)
def test_staged_rpm_copy_reports_a_fdopen_failure(
    case: FdopenFailureCase,
    tmp_path: pathlib.Path,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    """Classify a descriptor wrapping failure and close the raw descriptor."""
    module = load_rpm_copy()
    source = _lead_package(tmp_path)
    descriptors: list[int] = []

    def deny_selected(descriptor: int, mode: str = "rb") -> object:
        """Wrap descriptors until the selected call, then refuse."""
        descriptors.append(descriptor)
        if len(descriptors) == case.fail_on_call:
            raise OSError(case.message)
        return io.FileIO(descriptor, mode)

    monkeypatch.setattr(os, "fdopen", deny_selected)

    _assert_staging_failure(
        module,
        source,
        getattr(module.PackageValidationIssue, case.issue_name),
        case.message,
    )
    assert len(descriptors) == case.fail_on_call, (
        "wrapping must reach the selected descriptor"
    )
    with pytest.raises(OSError, match="Bad file descriptor") as excinfo:
        os.fstat(descriptors[-1])
    assert excinfo.value.errno == errno.EBADF, "the failed descriptor must be closed"


def test_staged_rpm_copy_reports_a_fstat_failure(
    tmp_path: pathlib.Path,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    """Classify a failed regular-file recheck on the source descriptor."""
    module = load_rpm_copy()
    source = _lead_package(tmp_path)

    def deny_fstat(descriptor: int) -> object:
        """Refuse every descriptor inspection."""
        message = "fstat denied"
        raise OSError(message)

    monkeypatch.setattr(os, "fstat", deny_fstat)

    _assert_staging_failure(
        module,
        source,
        module.PackageValidationIssue.PACKAGE_OPEN,
        "a failed descriptor recheck must stay an open failure",
    )


def test_staged_rpm_copy_rejects_a_directory_source(
    tmp_path: pathlib.Path,
) -> None:
    """Classify a directory rejected by fdopen as an open failure."""
    module = load_rpm_copy()
    source = tmp_path / "directory.rpm"
    source.mkdir()

    _assert_staging_failure(
        module,
        source,
        module.PackageValidationIssue.PACKAGE_OPEN,
        "a directory source must be refused without leaking its descriptor",
    )
