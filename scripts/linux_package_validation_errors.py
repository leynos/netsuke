"""Classify the failures reported by the Linux package metadata validator.

The validator, its inspector and its private RPM staging module all raise the
same error type, so the type and its issue catalogue live here rather than in
the command-line entry point.
"""

import enum
import typing as typ


class PackageValidationIssue(enum.Enum):
    """Name the package-validation failure cases reported by the validator."""

    MISSING_TOOL = "tool {!r} was not found on PATH"
    PACKAGE_COUNT = "{}: expected exactly one direct {} package, found {}"
    PACKAGE_FILE = "{}: expected a regular, non-symlink package file"
    DIST_DIRECTORY = "{}: expected a regular, non-symlink distribution directory"
    COMMAND_LAUNCH = "{}: field {}: unable to run inspection command: {}"
    COMMAND_FAILED = "{}: field {}: inspection command failed with status {}: {}"
    INVALID_UTF8 = "{}: field {}: inspection output is not UTF-8"
    PACKAGE_NAME = "invalid package name for Debian copyright lookup: {!r}"
    COPYRIGHT_COUNT = "{}: field Debian copyright: expected {}; actual {}"
    COPYRIGHT_FILE = "{}: field Debian copyright: expected {}; actual non-regular"
    COPYRIGHT_READ = "{}: field Debian copyright: expected {}; actual unreadable file"
    ARCHIVE_TIMEOUT = "{}: field Debian copyright: timed out within {} seconds"
    ARCHIVE_LIMIT = "{}: field Debian copyright: limit {} {}, observed at least {}"
    INVALID_ARCHIVE = "{}: field Debian copyright: invalid package file list: {}"
    PACKAGE_OPEN = "{}: unable to open package file for private staging: {}"
    PACKAGE_REGULAR = "{}: expected a regular package file for private staging"
    PACKAGE_DIRECTORY = "{}: unable to create a private staging directory: {}"
    PACKAGE_STAGE = "{}: unable to create a private package copy: {}"
    PACKAGE_COPY = "{}: unable to copy package into private staging: {}"
    PACKAGE_PROTECT = "{}: unable to make the private package copy read-only: {}"
    PACKAGE_LEAD = "{}: expected a binary RPM package, not manifest or foreign content"


class PackageValidationError(ValueError):
    """Carry a classified package-validation issue and its display values."""

    def __init__(
        self, issue: PackageValidationIssue, context: tuple[object, ...]
    ) -> None:
        """Store the issue and values used to render its diagnostic."""
        self.issue = issue
        self.context = context
        super().__init__(str(self))

    @typ.override
    def __str__(self) -> str:
        """Render the issue with its associated diagnostic values."""
        return self.issue.value.format(*self.context)
