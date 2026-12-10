"""The accepted application-toolchain jobs and cache callers.

The data-flow checkers consume these tables. Keeping them separate from the
checks lets the omission scan share the action prefixes without importing the
checkers, and keeps the checker module inside the file-length rule.

Run via ``make test-workflow-contracts``.
"""

import dataclasses
import typing as typ

SETUP_RUST = "leynos/shared-actions/.github/actions/setup-rust@"
RUST_BUILD_RELEASE = "leynos/shared-actions/.github/actions/rust-build-release@"


@dataclasses.dataclass(frozen=True, slots=True)
class JobExpectation:
    """One job whose shared-action input must follow the file.

    Attributes
    ----------
    workflow
        Workflow file name under ``.github/workflows``.
    job
        Job identifier within that file.
    step
        Name of the step invoking the shared action.
    action
        Required ``uses`` prefix for that step.
    """

    workflow: str
    job: str
    step: str
    action: str


#: Every application-toolchain consumer. A job in this table without the
#: resolver-and-expression shape fails the contract. A job that uses
#: ``setup-rust`` or ``rust-build-release`` but is absent from this table is
#: rejected by ``toolchain_consumer_scan.check_unlisted_consumers``.
TOOLCHAIN_JOBS: typ.Final[tuple[JobExpectation, ...]] = (
    JobExpectation("ci.yml", "build-test", "Setup Rust", SETUP_RUST),
    JobExpectation("ci.yml", "kani-smoke", "Setup Rust", SETUP_RUST),
    JobExpectation("ci.yml", "mutation-selection", "Setup Rust", SETUP_RUST),
    JobExpectation(
        "ci-default-features.yml", "default-features", "Setup Rust", SETUP_RUST
    ),
    JobExpectation("ci-windows.yml", "lint-windows", "Setup Rust", SETUP_RUST),
    JobExpectation("ci-windows.yml", "build-test-windows", "Setup Rust", SETUP_RUST),
    JobExpectation("ci-macos.yml", "read-policy", "Setup Rust", SETUP_RUST),
    JobExpectation("coverage-main.yml", "coverage-upload", "Setup Rust", SETUP_RUST),
    JobExpectation("netsukefile-test.yml", "netsukefile", "Setup Rust", SETUP_RUST),
    JobExpectation(
        "release.yml", "windows-native-recipe-smoke", "Setup Rust", SETUP_RUST
    ),
    JobExpectation("release.yml", "package-crate", "Install Rust", SETUP_RUST),
    JobExpectation(
        "build-and-package.yml", "build", "Build release binary", RUST_BUILD_RELEASE
    ),
)

#: Windows cache callers, each passing the resolved channel as an input.
WINDOWS_CACHE_INPUTS: typ.Final[tuple[tuple[str, str, str], ...]] = (
    ("ci-windows.yml", "lint-windows", "Restore gate caches"),
    ("ci-windows.yml", "lint-windows", "Save gate caches"),
    ("ci-windows.yml", "build-test-windows", "Restore gate caches"),
    ("ci-windows.yml", "build-test-windows", "Save gate caches"),
    ("release.yml", "windows-native-recipe-smoke", "Restore gate caches"),
)
