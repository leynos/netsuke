"""Contract tests keeping the Python toolchain pins in sync.

The Makefile pins the Ruff, Interrogate, and ty releases its gates run under.
``.github/workflows/ci.yml`` re-declares the Ruff and ty pins as workflow
``env`` values (Make's ``?=`` assignments yield to the environment, so the
workflow values control CI). Interrogate runs through the same Makefile target
in both environments. A drifted pair silently runs different rule sets locally
and in CI, which surfaces as version-skew lint failures far from the edit that
caused them.

These tests parse both files and assert the pins agree, without asserting
any specific version: bumping a pin is routine, and must simply happen in
both places in the same commit. The Python baseline receives the same
treatment across the Makefile, the CI workflow, the release workflow, and
the build-and-package workflow default.

Run via ``make test-workflow-contracts``.
"""

import os
import re

# This contract invokes `make` through a controlled command shim.
# ruff: ignore[suspicious-subprocess-import] - the boundary is under test.
import subprocess
import typing as typ

import pytest
from makefile_recipes import (
    load_makefile,
    makefile_command,
    makefile_target,
    makefile_variable,
)
from workflow_loading import (
    CI_WORKFLOW_PATH,
    PACKAGE_WORKFLOW_PATH,
    RELEASE_WORKFLOW_PATH,
    REPO_ROOT,
    load_workflow,
    require_mapping,
)

if typ.TYPE_CHECKING:
    from pathlib import Path

    from cmd_mox import CmdMox

#: Exercise Makefile commands without resolving their third-party tools.
pytest_plugins: tuple[str, ...] = ("cmd_mox.pytest_plugin",)

#: Pins that must agree between the Makefile and the CI workflow env block.
SYNCED_PINS = ("RUFF_VERSION", "TY_VERSION", "PYTHON_BASELINE")

#: Repository-owned Python roots that the quality targets must scan.
PYTHON_SOURCES: tuple[str, ...] = (
    ".github/scripts",
    "scripts",
    "tests/workflow_contracts",
)

#: Every owned Python root the docstring gate scans: the quality roots plus the
#: package-validation helper under `.github`.
INTERROGATE_SOURCES: tuple[str, ...] = (*PYTHON_SOURCES, ".github/package-validation")

#: Parsed shell tokens for the pinned Interrogate Makefile command.
INTERROGATE_COMMAND: tuple[str, ...] = (
    "$(UV_ENV)",
    "$(UV)",
    "tool",
    "run",
    "--python",
    "$(PYTHON_BASELINE)",
    "--from",
    "interrogate==$(INTERROGATE_VERSION)",
    "interrogate",
)

#: The flags the docstring gate passes: every definition printed, so the
#: `interrogate` target can fail on a MISSED row the rounded percentage hides.
INTERROGATE_FLAGS: tuple[str, ...] = ("-vv", "--fail-under", "100")


def _ci_env_value(name: str) -> str:
    """Return a workflow-level env value from ci.yml."""
    env = require_mapping(
        load_workflow(CI_WORKFLOW_PATH).get("env"),
        "ci.yml workflow-level env block",
    )
    value = env.get(name)
    assert isinstance(value, str), (
        f"ci.yml env must pin {name} as a string, got {value!r}"
    )
    return value


@pytest.mark.parametrize("name", SYNCED_PINS)
def test_ci_env_pin_matches_makefile_default(name: str) -> None:
    """Each toolchain pin in ci.yml equals the Makefile's default.

    The CI env value overrides the Makefile's ``?=`` default, so a drifted
    pair runs different tool versions locally and in CI. No specific version
    is asserted; only agreement is.
    """
    makefile_value = makefile_variable(name)
    ci_value = _ci_env_value(name)
    assert makefile_value == ci_value, (
        f"{name} must match between the Makefile ({makefile_value!r}) and "
        f"the ci.yml env block ({ci_value!r}); bump both in the same commit"
    )


@pytest.mark.parametrize("name", ["RUFF_VERSION", "INTERROGATE_VERSION", "TY_VERSION"])
def test_tool_pins_are_exact_versions(name: str) -> None:
    """The Ruff, Interrogate, and ty pins are exact dotted versions."""
    value = makefile_variable(name)
    assert re.fullmatch(r"\d+\.\d+\.\d+", value), (
        f"{name} must pin an exact X.Y.Z release so local runs and CI "
        f"resolve identical rule sets, got {value!r}"
    )


def _setup_uv_python_versions(path: Path) -> list[str]:
    """Return every setup-uv ``python-version`` input in a workflow file."""
    versions: list[str] = []
    workflow = load_workflow(path)
    jobs = require_mapping(workflow.get("jobs"), f"{path.name} jobs")
    for job in jobs.values():
        job_mapping = require_mapping(job, f"{path.name} job")
        match job_mapping.get("steps", []):
            case list() as steps:
                pass
            case value:
                pytest.fail(f"{path.name} job steps must be a list, got {value!r}")
        for step in steps:
            step_mapping = require_mapping(step, f"{path.name} setup step")
            match step_mapping.get("uses"):
                case str() as uses if uses.startswith("astral-sh/setup-uv@"):
                    pass
                case _:
                    continue
            with_ = require_mapping(
                step_mapping.get("with"), f"{path.name} setup-uv with block"
            )
            match with_.get("python-version"):
                case str() as version:
                    versions.append(version)
                case None:
                    continue
                case value:
                    pytest.fail(
                        f"{path.name} setup-uv python-version must be a string, "
                        f"got {value!r}"
                    )
    return versions


def test_release_workflow_pins_the_python_baseline() -> None:
    """The release hoist job installs the repository's Python baseline."""
    baseline = makefile_variable("PYTHON_BASELINE")
    versions = _setup_uv_python_versions(RELEASE_WORKFLOW_PATH)
    assert versions, "release.yml must install a pinned Python via setup-uv"
    assert all(version == baseline for version in versions), (
        f"every setup-uv python-version in release.yml must equal the "
        f"Makefile PYTHON_BASELINE ({baseline!r}), got {versions!r}"
    )
    text = RELEASE_WORKFLOW_PATH.read_text(encoding="utf-8")
    stray = sorted(set(re.findall(r"--python (\S+)", text)) - {baseline})
    assert not stray, (
        f"release.yml passes uv --python versions other than the "
        f"baseline {baseline!r}: {stray!r}"
    )


def test_ci_setup_uv_steps_install_the_python_baseline() -> None:
    """Every setup-uv step in ci.yml that pins a Python pins the baseline.

    The steps reference ``${{ env.PYTHON_BASELINE }}`` rather than a literal,
    so the workflow-level env value (already held equal to the Makefile by
    ``test_ci_env_pin_matches_makefile_default``) is the single source.
    """
    versions = _setup_uv_python_versions(CI_WORKFLOW_PATH)
    assert versions, "ci.yml must install a pinned Python via setup-uv"
    literal = [v for v in versions if v != "${{ env.PYTHON_BASELINE }}"]
    assert not literal, (
        f"setup-uv python-version inputs in ci.yml must reference "
        f"${{{{ env.PYTHON_BASELINE }}}} so the pin has one source, "
        f"got literals {literal!r}"
    )


def test_package_workflow_default_matches_the_python_baseline() -> None:
    """The build-and-package python-version input defaults to the baseline."""
    baseline = makefile_variable("PYTHON_BASELINE")
    workflow = load_workflow(PACKAGE_WORKFLOW_PATH)
    triggers = require_mapping(workflow.get("on"), "build-and-package.yml on mapping")
    workflow_call = require_mapping(
        triggers.get("workflow_call"), "build-and-package.yml workflow_call mapping"
    )
    inputs = require_mapping(
        workflow_call.get("inputs"), "build-and-package.yml workflow_call inputs"
    )
    python_version = require_mapping(
        inputs.get("python-version"), "build-and-package.yml python-version input"
    )
    default = python_version.get("default")
    assert default == baseline, (
        f"build-and-package.yml python-version default must equal the "
        f"Makefile PYTHON_BASELINE ({baseline!r}), got {default!r}"
    )


def _mocked_command(cmd_mox: CmdMox, name: str) -> str:
    """Return a CmdMox shim path for a Makefile command variable."""
    shim_dir = cmd_mox.environment.shim_dir
    assert shim_dir is not None, "CmdMox must create its command shim directory"
    shim_name = f"{name}.cmd" if os.name == "nt" else name
    return str(shim_dir / shim_name)


def _run_python_lint(cmd_mox: CmdMox) -> subprocess.CompletedProcess[str]:
    """Run ``lint-python`` through the controlled uv command shim."""
    # The command and its arguments are fixed test values; no untrusted input
    # reaches the child process.
    # ruff: ignore[subprocess-without-shell-equals-true] - shell is False.
    return subprocess.run(
        [  # ruff: ignore[start-process-with-partial-path] - CmdMox controls the test command path.
            "make",
            f"UV={_mocked_command(cmd_mox, 'uv')}",
            "lint-python",
        ],
        check=False,
        cwd=REPO_ROOT,
        text=True,
        capture_output=True,
    )


def _interrogate_invocation(baseline: str, version: str) -> list[str]:
    """Return the expanded Interrogate arguments required by ``lint-python``."""
    return [
        "tool",
        "run",
        "--python",
        baseline,
        "--from",
        f"interrogate=={version}",
        "interrogate",
        *INTERROGATE_FLAGS,
        *INTERROGATE_SOURCES,
    ]


def test_python_quality_targets_preserve_their_dependency_graph() -> None:
    """The Rust umbrella gates depend on their corresponding Python gates."""
    lint_prerequisites, _ = makefile_target("lint")
    typecheck_prerequisites, _ = makefile_target("typecheck")

    assert "lint-python" in lint_prerequisites, (
        "make lint must depend on lint-python so Python lint failures block CI"
    )
    assert "typecheck-python" in typecheck_prerequisites, (
        "make typecheck must depend on typecheck-python so ty failures block CI"
    )


def test_python_quality_targets_run_the_pinned_local_commands() -> None:
    """Local Make targets invoke each pinned Python formatter, linter, and typer."""
    expected_commands = {
        "lint-python": (
            "$(RUFF) check $(PYTHON_SOURCES)",
            "$(PYLINT) -j 0 $(PYLINT_TARGETS)",
            "$(DF12_PYLINT) -j $(DF12_PYLINT_JOBS) $(PYLINT_TARGETS)",
            "$(AMBRLEAKS) $(PYTHON_SOURCES)",
        ),
        "typecheck-python": (
            "ty check --python-version $(PYTHON_BASELINE)",
            # The PEP 723 dependencies ty cannot read out of the scripts. The
            # bounded ranges name the band each exact pin sits in, which
            # `kani_proof_scope_decision_test.py` holds this target to.
            "--with 'cyclopts>=4.25.3,<5'",
            "--with 'cuprum>=0.1.0,<0.2.0'",
            "--extra-search-path scripts",
            "--extra-search-path .github/scripts",
            "$(PYTHON_SOURCES)",
        ),
        "fmt": ("$(RUFF) format $(PYTHON_SOURCES)",),
        "check-fmt": ("$(RUFF) format --check $(PYTHON_SOURCES)",),
    }
    for target, commands in expected_commands.items():
        _, recipe = makefile_target(target)
        missing = [command for command in commands if command not in recipe]
        assert not missing, (
            f"{target} must preserve its pinned Python command wiring; "
            f"missing {missing!r} from {recipe!r}"
        )


def test_interrogate_pin_is_the_selected_release() -> None:
    """Interrogate remains pinned to the issue-selected 1.7.0 release."""
    assert makefile_variable("INTERROGATE_VERSION") == "1.7.0", (
        "INTERROGATE_VERSION must remain pinned to interrogate 1.7.0"
    )


def test_interrogate_command_uses_the_pinned_baseline_and_release() -> None:
    """Interrogate selects the baseline interpreter and exact pinned package."""
    assert makefile_command("INTERROGATE") == list(INTERROGATE_COMMAND), (
        "INTERROGATE must select the baseline, pinned package and executable"
    )


def test_interrogate_flags_demand_a_full_exact_report() -> None:
    """The Makefile's default flags are exactly the verbose threshold-100 flags."""
    found = re.findall(
        r"^INTERROGATE_FLAGS \?= (.+)$", load_makefile(), flags=re.MULTILINE
    )
    assert len(found) == 1, "the Makefile must assign INTERROGATE_FLAGS once with ?="
    assert found[0].split() == list(INTERROGATE_FLAGS), (
        "INTERROGATE_FLAGS must be exactly the verbose threshold-100 flags"
    )


def test_lint_python_reaches_the_interrogate_target() -> None:
    """Dropping the prerequisite would remove the docstring gate from lint."""
    prerequisites, _ = makefile_target("lint-python")
    assert "interrogate" in prerequisites, (
        "lint-python must depend on the interrogate target"
    )


@pytest.mark.parametrize(
    ("platform_name", "expected_suffix"), [("nt", ".cmd"), ("posix", "")]
)
def test_mocked_command_uses_the_platform_launcher_suffix(
    cmd_mox: CmdMox,
    monkeypatch: pytest.MonkeyPatch,
    platform_name: str,
    expected_suffix: str,
) -> None:
    """The controlled Make command selects CmdMox's platform launcher."""
    monkeypatch.setattr(os, "name", platform_name)

    command = _mocked_command(cmd_mox, "uv")

    assert command.endswith(f"uv{expected_suffix}"), (
        f"{platform_name} must select the CmdMox uv launcher suffix "
        f"{expected_suffix!r}, got {command!r}"
    )


def test_lint_python_runs_interrogate_over_the_documented_scope(
    cmd_mox: CmdMox,
) -> None:
    """The lint boundary expands the Interrogate baseline, exclusions, and scope."""
    uv = cmd_mox.spy("uv").returns(exit_code=0)

    result = _run_python_lint(cmd_mox)

    assert result.returncode == 0, (
        f"the controlled lint-python command must succeed; stderr was: {result.stderr}"
    )
    interrogate_calls = [
        invocation.args
        for invocation in uv.invocations
        if invocation.args[:2] == ["tool", "run"] and "interrogate" in invocation.args
    ]
    expected = _interrogate_invocation(
        makefile_variable("PYTHON_BASELINE"),
        makefile_variable("INTERROGATE_VERSION"),
    )
    assert interrogate_calls == [expected], (
        "lint-python must pass Interrogate its baseline, pin, threshold, "
        "spelling exclusions, and owned source scope"
    )
