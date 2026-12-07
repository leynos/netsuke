"""Specify the shared package inspector's classified failure paths.

The inspector is the one subprocess seam shared by the Debian and RPM checks,
so its launch, exit-status and UTF-8 classifications are asserted directly
rather than only through a caller that happens to trigger them.
"""

import subprocess  # ruff: ignore[suspicious-subprocess-import] - test seam.
import typing as typ

import pytest
from linux_package_validation_fixtures import load_inspector, load_rpm_copy

if typ.TYPE_CHECKING:
    import pathlib


def test_inspector_classifies_a_launch_failure(
    tmp_path: pathlib.Path,
) -> None:
    """Map a runner OSError to COMMAND_LAUNCH with the package basename."""
    module = load_inspector()

    def failing_runner(
        argv: list[str], **kwargs: object
    ) -> subprocess.CompletedProcess[bytes]:
        """Refuse to launch the command."""
        message = "spawn denied"
        raise OSError(message)

    inspector = module.PackageInspector("rpm", tmp_path / "netsuke.rpm", failing_runner)

    with pytest.raises(module.PackageValidationError) as excinfo:
        inspector.run(["rpm"], "PACKAGER")

    assert excinfo.value.issue is module.PackageValidationIssue.COMMAND_LAUNCH, (
        "a runner OSError must stay a launch failure"
    )
    assert "netsuke.rpm: field PACKAGER" in str(excinfo.value), (
        "the launch diagnostic must name the package and field"
    )


def test_inspector_classifies_a_command_failure(
    tmp_path: pathlib.Path,
) -> None:
    """Carry the exit status and decoded stderr in COMMAND_FAILED."""
    module = load_inspector()

    def failing_runner(
        argv: list[str], **kwargs: object
    ) -> subprocess.CompletedProcess[bytes]:
        """Fail with a non-zero status and diagnostic stderr."""
        return subprocess.CompletedProcess(argv, 3, b"", b"not an rpm package")

    inspector = module.PackageInspector("rpm", tmp_path / "netsuke.rpm", failing_runner)

    with pytest.raises(module.PackageValidationError) as excinfo:
        inspector.run(["rpm"], "PACKAGER")

    assert excinfo.value.issue is module.PackageValidationIssue.COMMAND_FAILED, (
        "a non-zero status must stay a command failure"
    )
    message = str(excinfo.value)
    assert "status 3" in message, "the diagnostic must carry the exit status"
    assert "not an rpm package" in message, (
        "the diagnostic must carry the decoded stderr"
    )


def test_inspector_classifies_invalid_utf8(
    tmp_path: pathlib.Path,
) -> None:
    """Map undecodable tag output to INVALID_UTF8."""
    module = load_inspector()

    def invalid_runner(
        argv: list[str], **kwargs: object
    ) -> subprocess.CompletedProcess[bytes]:
        """Return output that is not valid UTF-8."""
        return subprocess.CompletedProcess(argv, 0, b"\xff\xfe", b"")

    inspector = module.PackageInspector("rpm", tmp_path / "netsuke.rpm", invalid_runner)

    with pytest.raises(module.PackageValidationError) as excinfo:
        inspector.text(["rpm"], "PACKAGER")

    assert excinfo.value.issue is module.PackageValidationIssue.INVALID_UTF8, (
        "undecodable output must stay an encoding failure"
    )


def test_read_rpm_tag_maps_the_none_marker_to_empty(
    tmp_path: pathlib.Path,
) -> None:
    """Map RPM's ``(none)`` marker to an empty tag value."""
    inspector_module = load_inspector()
    rpm_copy = load_rpm_copy()

    def none_runner(
        argv: list[str], **kwargs: object
    ) -> subprocess.CompletedProcess[bytes]:
        """Report RPM's missing-tag marker."""
        return subprocess.CompletedProcess(argv, 0, b"(none)", b"")

    inspector = inspector_module.PackageInspector(
        "rpm", tmp_path / "netsuke.rpm", none_runner
    )

    assert not rpm_copy.read_rpm_tag(inspector, "PACKAGER"), (
        "RPM's (none) marker must map to an empty value"
    )
