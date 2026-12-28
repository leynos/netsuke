"""Check admission for the real Debian example builds without querying GitHub."""

import typing as typ

import pytest
from composite_action_execution import read_outputs, run_shell, write_stub
from workflow_loading import (
    WORKFLOW_DIR,
    job_steps,
    load_workflow,
    named_step,
    require_mapping,
    workflow_job,
)

if typ.TYPE_CHECKING:
    from pathlib import Path

WORKFLOW = WORKFLOW_DIR / "repository-examples.yml"


def test_only_nightly_and_manual_runs_build_examples() -> None:
    """Keep expensive builds off pull requests and downstream of admission."""
    workflow = load_workflow(WORKFLOW)
    triggers = require_mapping(workflow["on"], "example triggers")
    assert set(triggers) == {"schedule", "workflow_dispatch"}, (
        "Only scheduled and manual runs should be available"
    )
    assert triggers["schedule"] == [{"cron": "17 1 * * *"}], (
        "Expected a daily 01:17 UTC run"
    )
    admission = workflow_job(workflow, "admission")
    assert admission["outputs"] == {"run": "${{ steps.merges.outputs.run }}"}, (
        "The admission job must forward the merge decision"
    )
    examples = workflow_job(workflow, "examples")
    assert examples["needs"] == "admission", "Examples must wait for admission"
    assert examples["if"] == "needs.admission.outputs.run == 'true'", (
        "Only admitted runs may build the examples"
    )
    steps = job_steps(workflow, "examples")
    step = named_step(steps, "Exercise the examples on Debian")
    assert step["run"] == "bash tests/repository_examples/run.sh", (
        "Expected to run the real Debian suite"
    )


@pytest.mark.parametrize(
    ("event", "response", "expected"),
    [
        ("workflow_dispatch", "", "true"),
        ("schedule", '{"total_count":0,"incomplete_results":false}', "false"),
        ("schedule", '{"total_count":3,"incomplete_results":false}', "true"),
        ("schedule", '{"total_count":0,"incomplete_results":true}', None),
        ("schedule", "", None),
    ],
)
def test_merge_admission(
    tmp_path: Path, event: str, response: str, expected: str | None
) -> None:
    """Run the workflow shell with a fixed UTC date and simulated search results."""
    steps = job_steps(load_workflow(WORKFLOW), "admission")
    step = named_step(steps, "Check yesterday's merges to main")
    assert step["id"] == "merges", "The admission output must use this step"
    script = tmp_path / "check.sh"
    script.write_text(str(step["run"]), encoding="utf-8")
    write_stub(
        tmp_path / "date",
        '#!/bin/sh\n[ "$*" = "-u --date=yesterday +%F" ] && echo 2026-12-01\n',
    )
    write_stub(
        tmp_path / "gh",
        '#!/bin/sh\necho "$*" > query\n[ -n "$RESPONSE" ] && echo "$RESPONSE"\n',
    )
    output = tmp_path / "output"
    output.touch()
    result = run_shell(
        tmp_path,
        script,
        {
            "PATH": f"{tmp_path}:/usr/bin:/bin",
            "GITHUB_EVENT_NAME": event,
            "GITHUB_REPOSITORY": "owner/project",
            "GITHUB_OUTPUT": str(output),
            "RESPONSE": response,
        },
    )
    query = tmp_path / "query"
    if event == "schedule":
        assert query.read_text(encoding="utf-8").strip() == (
            "api -X GET search/issues -f q=repo:owner/project is:pr is:merged "
            "base:main merged:2026-12-01 -F per_page=1"
        ), "Expected yesterday's merged pull requests targeting main"
    else:
        assert not query.exists(), "Manual runs must bypass the search"
    if expected is None:
        assert result.returncode != 0, (
            "A failed or incomplete search must fail admission"
        )
        assert not read_outputs(output), "Failed searches must publish no decision"
    else:
        assert result.returncode == 0, result.stderr
        assert read_outputs(output) == {"run": expected}, (
            "Unexpected merge admission decision"
        )
