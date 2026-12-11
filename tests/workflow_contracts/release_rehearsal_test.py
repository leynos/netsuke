"""Prove `make release-rehearsal` passes one literal ref to both inputs.

A manual Release Dry Run has two independent refs: the dispatched workflow's
own SHA drives packaging and the Windows native recipe smoke, while the
workflow's ``candidate-ref`` input drives the downstream migration canaries.
The Make target is the seam that keeps those refs equal, so these tests run it
from a temporary directory with a stub ``gh`` and inspect the argument vector
rather than the recipe text.

The child's ``PATH`` is a Make command-line override, so the Makefile's curated
``PATH`` cannot outrank the stub, and it contains no other command named
``gh``. The stub never reaches the network, so no test can dispatch a live
workflow.

Run via ``make test-workflow-contracts``.
"""

import typing as typ

import pytest
from release_rehearsal_support import (
    TARGET,
    GhStub,
    captured_argv,
    create_gh_stub,
    expected_argv,
    invocation_count,
    run_make,
    run_rehearsal,
)
from workflow_loading import MAKEFILE_PATH

if typ.TYPE_CHECKING:
    from pathlib import Path


@pytest.fixture
def gh_stub(tmp_path: Path) -> GhStub:
    """Create a recording ``gh`` stub and the tools the Makefile needs.

    Returns
    -------
    GhStub
        The stub, its tool wrappers, and the files it records into.
    """
    return create_gh_stub(tmp_path)


class TestReleaseRehearsal:
    """Contract the release-rehearsal dispatch behaviour."""

    @pytest.mark.parametrize(
        "ref",
        [
            pytest.param("main", id="branch"),
            pytest.param("release/v0.1.0", id="branch-with-slash"),
            pytest.param("v0.1.0", id="tag"),
            pytest.param("release/$HOME-candidate", id="literal-dollar"),
            pytest.param("release/$(id)", id="literal-make-function"),
            pytest.param("release/$(", id="unterminated-make-variable"),
            pytest.param("release/a;b", id="literal-semicolon"),
        ],
    )
    def test_one_ref_reaches_both_workflow_inputs(
        self, gh_stub: GhStub, tmp_path: Path, ref: str
    ) -> None:
        """Pass one unchanged ref to ``--ref`` and ``candidate-ref``.

        The argument vector is inspected as a list, so a slash, a dollar sign, or
        any other shell metacharacter must arrive as one literal argument to both
        inputs.
        """
        result = run_rehearsal(gh_stub, tmp_path, f"RELEASE_REF={ref}")

        assert result.returncode == 0, (
            f"the target must dispatch, got {result.returncode}: {result.stderr!r}"
        )
        assert invocation_count(gh_stub) == 1, "the target must dispatch exactly once"
        assert captured_argv(gh_stub) == expected_argv(ref), (
            "one ref must reach both workflow inputs unchanged"
        )

    @pytest.mark.parametrize(
        ("arguments", "message"),
        [
            pytest.param((), "RELEASE_REF is required", id="missing"),
            pytest.param(("RELEASE_REF=",), "RELEASE_REF is required", id="blank"),
            pytest.param(
                ("RELEASE_REF=   ",), "RELEASE_REF is required", id="whitespace-only"
            ),
            pytest.param(("RELEASE_REF=auto",), "reserved", id="reserved-auto"),
            pytest.param(("RELEASE_REF=release/a b",), "whitespace", id="whitespace"),
        ],
    )
    def test_invalid_refs_fail_before_dispatch(
        self,
        gh_stub: GhStub,
        tmp_path: Path,
        arguments: tuple[str, ...],
        message: str,
    ) -> None:
        """Refuse a missing, blank, reserved, or malformed ref without calling gh."""
        result = run_rehearsal(gh_stub, tmp_path, *arguments)

        assert result.returncode != 0, "an invalid RELEASE_REF must fail the target"
        assert message in result.stderr, (
            f"the failure must explain the problem, got {result.stderr!r}"
        )
        assert "usage: make release-rehearsal" in result.stderr, (
            f"the failure must print the usage hint, got {result.stderr!r}"
        )
        assert invocation_count(gh_stub) == 0, "gh must not run when validation fails"

    def test_a_failed_dispatch_fails_the_target(
        self, gh_stub: GhStub, tmp_path: Path
    ) -> None:
        """Propagate the dispatch failure instead of reporting the target done."""
        result = run_rehearsal(gh_stub, tmp_path, "RELEASE_REF=main", status=7)

        assert result.returncode != 0, "a failed gh dispatch must fail the target"
        assert "stub gh: dispatch failed" in result.stderr, (
            f"the stub's diagnostic must survive, got {result.stderr!r}"
        )
        assert "Error 7" in result.stderr, (
            f"the target must report gh's own status, got {result.stderr!r}"
        )
        assert invocation_count(gh_stub) == 1, "the failing dispatch must run once"
        assert "candidate-ref=main" in captured_argv(gh_stub), (
            "the failing dispatch must receive the validated ref"
        )

    def test_the_target_is_phony_and_help_listed(
        self, gh_stub: GhStub, tmp_path: Path
    ) -> None:
        """Advertise the target and dispatch past a same-named file."""
        makefile = MAKEFILE_PATH.read_text(encoding="utf-8")
        phony_line = next(
            (line for line in makefile.splitlines() if line.startswith(".PHONY:")),
            "",
        )
        assert TARGET in phony_line.split(), (
            f".PHONY must include {TARGET}, found {phony_line!r}"
        )

        help_result = run_make(gh_stub, tmp_path, "help")
        assert help_result.returncode == 0, (
            f"`make help` must succeed, got {help_result.returncode}: "
            f"{help_result.stderr!r}"
        )
        assert TARGET in help_result.stdout, (
            f"`make help` must list {TARGET}, got {help_result.stdout!r}"
        )

        (tmp_path / TARGET).write_text("", encoding="utf-8")
        dispatch = run_rehearsal(gh_stub, tmp_path, "RELEASE_REF=main")
        assert dispatch.returncode == 0, (
            f"a same-named file must not suppress the target: {dispatch.stderr!r}"
        )
        assert invocation_count(gh_stub) == 1, (
            "the phony target must dispatch despite the same-named file"
        )
