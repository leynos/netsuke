"""Exercise the history-scan proof boundary under Bash.

The ``scan`` step of ``release.yml``'s ``release-history-scan`` job runs
checksum-pinned Gitleaks over every commit reachable from the candidate and
writes ``admission-proof`` (the commit and a UTC time) to ``GITHUB_OUTPUT``.
``release-admission-evidence`` turns that proof into the ``history_scan``
result. Gitleaks can exit ``0`` after Git failed to read part of the history,
so a zero exit is not enough: the step emits proof only when the scanner's own
log ends in a clean summary and records no Git read error.

The test extracts the step's ``run`` body from the workflow, from the point it
enters its private scan directory, and runs it under Bash with a stub
``gitleaks`` that replays a chosen log and exit status. The workflow text is
therefore what is tested. ``composite_action_execution`` supplies the stub
writer, the shell runner, and the ``GITHUB_OUTPUT`` decoder;
``workflow_loading`` locates the step. The cases cover a clean scan, a benign
Git warning, a Git read error on standard error, an aborted Git command, a scan
with findings, and a log with no completion summary. With findings, at most 20
are published, each reduced to its commit, file, line, and rule.

Run via ``make test-workflow-contracts``.
"""

import json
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

CLEAN_SUMMARY = "12:00AM INF no leaks found"
CANDIDATE_COMMIT = "a" * 40


FINDING = {
    "Commit": CANDIDATE_COMMIT,
    "File": "fixtures/example.txt",
    "StartLine": 7,
    "RuleID": "fixture",
}


@pytest.fixture
def stage_findings(tmp_path: Path) -> None:
    """Stage one extra finding to exercise the provenance output bound."""
    report = [FINDING | {"Secret": "private-scan-value"}] * 21
    (tmp_path / "findings.json").write_text(json.dumps(report), encoding="utf-8")


@pytest.mark.usefixtures("stage_findings")
@pytest.mark.parametrize(
    ("diagnostics", "scanner_status", "should_emit"),
    [
        pytest.param(CLEAN_SUMMARY, 0, True, id="clean"),
        pytest.param(
            f"12:00AM WRN exhaustive rename detection was skipped\n{CLEAN_SUMMARY}",
            0,
            True,
            id="benign-git-warning",
        ),
        pytest.param(
            f"12:00AM ERR [git] failed to read object\n{CLEAN_SUMMARY}",
            0,
            False,
            id="git-stderr",
        ),
        pytest.param(
            f'12:00AM DBG command aborted error="exit status 128"\n{CLEAN_SUMMARY}',
            0,
            False,
            id="git-exit",
        ),
        pytest.param("12:00AM WRN leaks found: 1", 1, False, id="findings"),
        pytest.param("", 0, False, id="missing-completion"),
    ],
)
def test_history_scan_emits_proof_only_after_complete_clean_read(
    tmp_path: Path,
    diagnostics: str,
    scanner_status: int,
    *,
    should_emit: bool,
) -> None:
    """Refuse a scanner that exits successfully after reading partial history."""
    workflow = require_mapping(
        read_workflow_document(RELEASE_WORKFLOW_PATH), "the release workflow"
    )
    steps = job_steps(workflow, "release-history-scan")
    scan = next(step for step in steps if step.get("id") == "scan")
    _, private_cwd, script_body = str(scan["run"]).partition('cd "$scan_dir"\n')
    assert private_cwd, "the scan should start from a private workspace"
    script = tmp_path / "scan.sh"
    script.write_text(
        f"set -euo pipefail\n{private_cwd}{script_body}", encoding="utf-8"
    )
    write_stub(
        tmp_path / "gitleaks",
        '#!/bin/sh\nprintf "%s\\n" "$SCAN_TEST_LOG" >&2\nexit "$SCAN_TEST_STATUS"\n',
    )
    output = tmp_path / "github-output"
    output.touch()
    completed = run_shell(
        tmp_path,
        script,
        {
            "PATH": "/usr/bin:/bin",
            "scan_dir": str(tmp_path),
            "git_dir": str(tmp_path / "git"),
            "actual_commit": CANDIDATE_COMMIT,
            "GITHUB_OUTPUT": str(output),
            "SCAN_TEST_LOG": diagnostics,
            "SCAN_TEST_STATUS": str(scanner_status),
        },
    )
    assert (completed.returncode == 0) is should_emit, completed.stderr
    if scanner_status:
        assert json.loads(completed.stdout) == [FINDING] * 20, (
            "emit at most twenty findings and project only their provenance"
        )
    proof = read_outputs(output).get("admission-proof")
    assert (proof is not None) is should_emit, "a partial scan must publish no proof"
    if proof is not None:
        assert proof.split(" ", 1)[0] == CANDIDATE_COMMIT, proof
