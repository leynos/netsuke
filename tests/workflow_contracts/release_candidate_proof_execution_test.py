"""Exercise the candidate-package proof step of ``package-crate`` under Bash.

``release-admission-evidence`` reads ``release_candidate`` from the
``admission-proof`` output that ``package-crate``'s ``admission_proof`` step
writes after the crate is packaged and validated. The proof is the checked-out
commit and the UTC time the step observed it, and the producer refuses one
whose commit differs from the candidate. The step must therefore refuse to
publish any proof when the checkout is not the candidate: a mismatched commit
fails the step and leaves ``GITHUB_OUTPUT`` empty, so the producer sees a
failed job rather than a proof for the wrong commit.

The test runs the step's own ``run`` body from ``release.yml`` with a stub
``git`` that reports a chosen ``HEAD``, so the workflow text is what is tested.

Run via ``make test-workflow-contracts``.
"""

import re
import typing as typ

import pytest
from composite_action_execution import read_outputs, run_shell, write_stub
from workflow_loading import (
    RELEASE_WORKFLOW_PATH,
    job_steps,
    read_workflow_document,
    require_mapping,
)

if typ.TYPE_CHECKING:
    from pathlib import Path

CANDIDATE_COMMIT = "b" * 40
OTHER_COMMIT = "c" * 40
#: The ``date -u +%FT%TZ`` shape the producer parses as the completion time.
UTC_TIMESTAMP = re.compile(r"[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2}Z")


def _proof_step_script() -> str:
    """Return the ``run`` body of ``package-crate``'s ``admission_proof`` step."""
    workflow = require_mapping(
        read_workflow_document(RELEASE_WORKFLOW_PATH), "the release workflow"
    )
    steps = [
        step
        for step in job_steps(workflow, "package-crate")
        if step.get("id") == "admission_proof"
    ]
    assert len(steps) == 1, "package-crate must have exactly one admission_proof step"
    return str(steps[0]["run"])


@pytest.mark.parametrize(
    ("checked_out", "should_emit"),
    [
        pytest.param(CANDIDATE_COMMIT, True, id="candidate"),
        pytest.param(OTHER_COMMIT, False, id="mismatched-commit"),
    ],
)
def test_package_proof_names_only_the_candidate_commit(
    tmp_path: Path, checked_out: str, *, should_emit: bool
) -> None:
    """Publish a commit-and-time proof only when the checkout is the candidate."""
    script = tmp_path / "proof.sh"
    script.write_text(_proof_step_script(), encoding="utf-8")
    bin_dir = tmp_path / "bin"
    bin_dir.mkdir()
    write_stub(bin_dir / "git", '#!/bin/sh\nprintf "%s\\n" "$PROOF_TEST_HEAD"\n')
    output = tmp_path / "github-output"
    output.touch()

    completed = run_shell(
        tmp_path,
        script,
        {
            "PATH": f"{bin_dir}:/usr/bin:/bin",
            "CANDIDATE_COMMIT": CANDIDATE_COMMIT,
            "GITHUB_OUTPUT": str(output),
            "PROOF_TEST_HEAD": checked_out,
        },
    )

    assert (completed.returncode == 0) is should_emit, completed.stderr
    proof = read_outputs(output).get("admission-proof")
    if not should_emit:
        assert proof is None, f"a mismatched checkout must publish no proof: {proof!r}"
        return
    assert proof is not None, "the candidate checkout must publish a proof"
    commit, _separator, observed_at = proof.partition(" ")
    assert commit == CANDIDATE_COMMIT, f"the proof must name the candidate: {proof!r}"
    assert UTC_TIMESTAMP.fullmatch(observed_at), (
        f"the proof must carry a UTC completion time: {observed_at!r}"
    )
