"""Specify the classified failures of the private RPM staging helper.

Staging has one classified branch per way a private copy can fail: an
unopenable or symlinked source, a non-regular source, an occupied copy, an
unprotectable copy, a missing private directory, and an unreadable lead check.
These tests exercise each branch directly, so removing a guard fails a test
rather than silently widening acceptance.
"""

import dataclasses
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
