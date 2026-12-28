"""Contract tests for the CI workflow's lint and test-shell prerequisites.

Two invariants in ``.github/workflows/ci.yml`` are load-bearing but easy to
lose to an innocuous edit, and both fail in ways that are slow and confusing
to diagnose from a red run:

* The hermetic build-tools sandbox probes ``awk`` through a capability-backed
  directory handle, which deliberately cannot follow a symlink that escapes
  its containing directory. Ubuntu ships ``awk`` as exactly such a symlink,
  so the job installs ``gawk`` and copies it to a regular executable on the
  job ``PATH``. Dropping any part of that dance turns into a sandbox probe
  failure far from its cause.
* ``make lint`` must run, and the Makefile's Clippy flags must stay
  workspace-wide. Narrowing them silently stops linting ``test_support``
  and the non-default targets.

The ``setup-rust`` input contract and the single-declaration ``NEXTEST_VERSION``
pin live here too, because both govern how the lint and test gates are
provisioned. The Windows job's own contracts live in
``ci_windows_job_test.py`` and the coverage wiring in
``ci_coverage_wiring_test.py``; the shared parsing helpers in
``workflow_loading.py``.

Run via ``make test-workflow-contracts``.
"""

import re
import typing as typ

import pytest
from workflow_loading import (
    CI_WORKFLOW_PATH,
    MAKEFILE_PATH,
    NEXTEST_JOBS,
    REPO_ROOT,
    SETUP_RUST_JOBS,
    job_steps,
    load_workflow,
    named_step,
    require_mapping,
    step_runs,
)
from workflow_yaml_loader import WorkflowLoader

if typ.TYPE_CHECKING:
    from pathlib import Path

TEST_SHELL_STEP = "Install test shell dependencies"

#: Clippy must stay workspace-wide with warnings denied; a narrower flag set
#: silently drops `test_support` and the non-default targets from the gate.
EXPECTED_CLIPPY_FLAGS = "--workspace --all-targets --all-features -- -D warnings"

#: The Cyclopts helper that installs gawk and stages a regular-file `awk`
#: the sandbox probe can follow. Its behaviour is covered by
#: `scripts/tests/test_ci_stage_test_shell.py`; the workflow contract is only
#: that the step runs it, through uv, after uv is set up.
TEST_SHELL_SCRIPT = "scripts/ci/stage_test_shell.py"

#: The `make lint` prerequisites that CI leaves out on purpose. The Weave hint
#: check serves contributors who use Weave locally, and CI runners do not install
#: Weave, so there it would only report that it skipped.
LOCAL_ONLY_LINT_TARGETS = frozenset({"check-weave-hints"})


def _tool_input(step: dict[str, object]) -> object:
    """Return a step's ``with.tool`` input, or ``""`` when it declares none."""
    match step.get("with"):
        case {"tool": tool}:
            return tool
        case _:
            return ""


def test_workflow_loader_keeps_github_actions_trigger_words_as_strings() -> None:
    """Keep GitHub Actions trigger words distinct from YAML boolean literals."""
    loader = WorkflowLoader("on: on\nyes: yes\noff: off\nno: no\n")
    try:
        document = loader.get_single_data()
    finally:
        loader.dispose()

    for word in ("on", "yes", "off", "no"):
        assert document[word] == word, (
            f"the GitHub Actions {word!r} trigger word must stay a string "
            "rather than becoming a YAML 1.1 boolean"
        )
        assert isinstance(document[word], str), (
            f"the GitHub Actions {word!r} trigger word must remain a string "
            "for workflow parsing"
        )
    assert "on" in document, "the GitHub Actions on: trigger key must remain a string"
    assert True not in document, (
        "the GitHub Actions on: trigger key must not become True"
    )


@pytest.mark.parametrize(
    ("literal", "expected"),
    [
        pytest.param("true", True, id="lowercase-true"),
        pytest.param("True", True, id="titlecase-true"),
        pytest.param("TRUE", True, id="uppercase-true"),
        pytest.param("false", False, id="lowercase-false"),
        pytest.param("False", False, id="titlecase-false"),
        pytest.param("FALSE", False, id="uppercase-false"),
    ],
)
def test_workflow_loader_boolean_literals(literal: str, *, expected: bool) -> None:
    """Resolve YAML 1.2 boolean literals in every permitted case variant."""
    loader = WorkflowLoader(f"value: {literal}\n")
    try:
        document = loader.get_single_data()
    finally:
        loader.dispose()

    assert document == {"value": expected}, (
        f"the YAML 1.2 literal {literal!r} must resolve to {expected!r}"
    )


@pytest.mark.parametrize(
    ("document", "expected_fragment"),
    [
        pytest.param("", "got NoneType", id="empty-document"),
        pytest.param("build-test\n", "got str", id="scalar-document"),
        pytest.param("- build-test\n", "got list", id="list-document"),
        pytest.param(
            "true: build-test\n",
            "string-keyed",
            id="non-string-mapping-key",
        ),
    ],
)
def test_load_workflow_rejects_invalid_document_roots(
    tmp_path: Path,
    document: str,
    expected_fragment: str,
) -> None:
    """Reject malformed documents before workflow-specific contracts run."""
    workflow_path = tmp_path / "workflow.yml"
    workflow_path.write_text(document, encoding="utf-8")

    # ``pytest.fail`` raises this private exception so tests can assert the
    # loader's user-facing validation message without treating it as an error.
    with pytest.raises(pytest.fail.Exception, match=re.escape(expected_fragment)):
        load_workflow(workflow_path)


def test_test_shell_step_runs_the_staging_script_through_uv() -> None:
    """The step delegates the awk staging to the checked-in, tested script."""
    steps = job_steps(load_workflow(), "build-test")
    step = named_step(steps, TEST_SHELL_STEP)

    assert str(step.get("run", "")).strip() == f"uv run --script {TEST_SHELL_SCRIPT}", (
        f"{TEST_SHELL_STEP} must run {TEST_SHELL_SCRIPT} and nothing else, "
        f"got {step.get('run')!r}"
    )
    assert (REPO_ROOT / TEST_SHELL_SCRIPT).is_file(), f"{TEST_SHELL_SCRIPT} must exist"
    assert steps.index(named_step(steps, "Setup uv")) < steps.index(step), (
        f"Setup uv must precede {TEST_SHELL_STEP}, which runs through uv"
    )


def _make_goals(runs: list[str]) -> set[str]:
    """Return the goals of every `make` invocation that starts a line.

    Only executed invocations count: a goal named inside an `echo` or a
    comment is not run, so it must not satisfy a contract about what runs.

    Returns
    -------
    set[str]
        The goals named by executed `make` invocations.
    """
    goals: set[str] = set()
    for run in runs:
        for invocation in re.finditer(
            r"^\s*(?:/usr/bin/)?make\s+(?P<arguments>[^\n;&|]*)", run, re.MULTILINE
        ):
            goals.update(
                word
                for word in invocation["arguments"].split()
                if not word.startswith("-") and "=" not in word
            )
    return goals


def test_make_goals_ignores_names_that_are_not_executed() -> None:
    """A goal inside `echo` or a comment is not an executed `make` goal."""
    runs = [
        "echo make lint-clippy\n# make lint-whitaker\n",
        '/usr/bin/make ACTIONLINT="x" lint-python -j4\nmake github-actions-lint',
    ]
    assert _make_goals(runs) == {"lint-python", "github-actions-lint"}, (
        "only invocations that start a line may contribute goals"
    )


def test_the_two_lint_jobs_together_run_everything_make_lint_runs() -> None:
    """Splitting `make lint` across jobs must not drop a prerequisite.

    The Rust half runs in `build-test` and the Python and GitHub Actions half
    in `non-rust-gates`; between them they must name every prerequisite of the
    Makefile's `lint` target, so a target added to `lint` cannot be skipped.
    The only exceptions are listed in `LOCAL_ONLY_LINT_TARGETS`, and an entry
    that `lint` no longer runs, or that CI does run, is stale.
    """
    makefile = MAKEFILE_PATH.read_text(encoding="utf-8")
    match = re.search(r"^lint:\s*([^#\n]+?)\s*(?:##.*)?$", makefile, re.MULTILINE)
    assert match is not None, "the Makefile must define a `lint` target"
    required = set(match.group(1).split())
    runs = [
        str(run)
        for job in ("build-test", "non-rust-gates")
        for run in step_runs(job_steps(load_workflow(), job))
        if run
    ]
    named = _make_goals(runs) & required
    omitted = required - named
    assert omitted == LOCAL_ONLY_LINT_TARGETS, (
        f"CI omits {sorted(omitted)} from `make lint`, but the recorded "
        f"local-only targets are {sorted(LOCAL_ONLY_LINT_TARGETS)}"
    )


def test_workflow_runs_make_typecheck() -> None:
    """CI runs the typecheck gate through the Makefile, not an ad hoc command."""
    runs = step_runs(job_steps(load_workflow(), "build-test"))
    assert "make typecheck" in runs, (
        f"the build-test job must run `make typecheck`, got run steps: {runs!r}"
    )


def test_makefile_clippy_flags_stay_workspace_wide() -> None:
    """CLIPPY_FLAGS covers the whole workspace with warnings denied."""
    makefile = MAKEFILE_PATH.read_text(encoding="utf-8")
    match = re.search(r"^CLIPPY_FLAGS \?= (.+)$", makefile, re.MULTILINE)
    assert match is not None, "the Makefile must define CLIPPY_FLAGS"
    assert match.group(1).strip() == EXPECTED_CLIPPY_FLAGS, (
        f"CLIPPY_FLAGS must be {EXPECTED_CLIPPY_FLAGS!r} so Clippy covers "
        f"every workspace crate, target, and feature with warnings denied; "
        f"got {match.group(1).strip()!r}"
    )


def test_nextest_version_declared_once_at_workflow_scope() -> None:
    r"""NEXTEST_VERSION is declared once, at workflow scope.

    AGENTS.md documents a local-install recipe that extracts the pin with:

        sed -n "s/.*NEXTEST_VERSION: '\(.*\)'.*/\1/p" \
            .github/workflows/ci.yml

    A job-scoped duplicate would make that command emit two newline-separated
    values, which `cargo install --version "$NEXTEST_VERSION"` rejects. The pin
    therefore lives in the workflow-level `env:` block — the only declaration
    in the file — and both jobs read it via `${{ env.NEXTEST_VERSION }}`.
    """
    text = CI_WORKFLOW_PATH.read_text(encoding="utf-8")
    declarations = re.findall(r"^\s*NEXTEST_VERSION:\s*'([^']+)'", text, re.MULTILINE)
    assert declarations == ["0.9.133"], (
        "NEXTEST_VERSION must be declared exactly once at workflow scope "
        f"with the pinned value, got {declarations!r}"
    )

    workflow = load_workflow()
    env = require_mapping(workflow.get("env"), "the workflow-level env")
    assert env.get("NEXTEST_VERSION") == "0.9.133", (
        "NEXTEST_VERSION must be pinned at workflow scope, "
        f"got {env.get('NEXTEST_VERSION')!r}"
    )

    for workflow_path, job_name in NEXTEST_JOBS:
        installs = [
            tool
            for step in job_steps(load_workflow(workflow_path), job_name)
            if "nextest" in str(tool := _tool_input(step))
        ]
        assert installs == ["nextest@${{ env.NEXTEST_VERSION }}"], (
            f"{job_name} must install nextest via the workflow-scoped "
            f"${{{{ env.NEXTEST_VERSION }}}}, got {installs!r}"
        )


def test_setup_rust_does_not_pass_unsupported_components_input() -> None:
    """No setup-rust invocation passes the unsupported `components` input.

    The shared `setup-rust` action installs `rustfmt` and `clippy` internally
    through `actions-rust-lang/setup-rust-toolchain`; its declared inputs do not
    include `components`, so passing one emits an "Unexpected input(s)
    'components'" warning on every run. The contract is that every `Setup Rust`
    step uses the shared action and passes only supported inputs, so `check-fmt`
    and `lint-clippy` still find the components the action installs.
    """
    for workflow_path, job_name in SETUP_RUST_JOBS:
        steps = job_steps(load_workflow(workflow_path), job_name)
        setup_steps = [
            step for step in steps if "setup-rust" in str(step.get("uses", ""))
        ]
        assert setup_steps, f"{job_name} must use the shared setup-rust action"
        for step in setup_steps:
            with_ = require_mapping(
                step.get("with"), f"{job_name} Setup Rust's with block"
            )
            assert "components" not in with_, (
                f"{job_name} Setup Rust must not pass the unsupported "
                f"'components' input, got {sorted(with_.keys())!r}"
            )
