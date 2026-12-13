"""Prove the Linux gate's tool and Whitaker keys follow the installation inputs.

The tools and Whitaker archives hold installed binaries, so their keys must move
when a pin moves and stay put when an unrelated part of ``ci.yml`` changes.
Each case runs the real renderer body against a staged workflow file and
compares the rendered keys; none of them compares the text of a key.

Run via ``make test-workflow-contracts``.
"""

import typing as typ

import pytest
from toolchain_data_flow_support import (
    CHANNEL_A,
    load_definitions,
    render_request,
    rendered_value,
)
from toolchain_renderers import RenderOptions, render_all, renderer_scripts

if typ.TYPE_CHECKING:
    import pathlib

CI_YML = ".github/workflows/ci.yml"

#: A workflow with one of each kind of installation input and some content that
#: installs nothing, so a case can change one and leave the others alone.
BASE_WORKFLOW = """\
name: CI
env:
  NEXTEST_VERSION: '0.9.133'  # the cargo-nextest pin
  PYTHON_BASELINE: '3.14'
jobs:
  build-test:
    steps:
      - name: Setup uv
        uses: astral-sh/setup-uv@1c37ad07a6a961277cf70c0d37d6f313000f5884
        with:
          python-version: '3.14'
      - name: Install cargo-nextest
        uses: taiki-e/install-action@ab6895351a88b908e96a4697860d4ffea5e57dbe
        with:
          tool: nextest@0.9.133
      - name: Install mdtablefix
        uses: >-
          leynos/shared-actions/.github/actions/install-mdtablefix@a84a9e93fef3e4698bc736833c0900e52a9fc3a1
        with:
          version: '0.6.1'
      - name: Install Whitaker
        uses: >-
          leynos/shared-actions/.github/actions/install-whitaker@0eabb6bc07148981de5da395e30cd78d83f5c7c2
        with:
          installer-version: '0.2.12'
      - name: Download actionlint
        env:
          INPUT_ACTIONLINT_VERSION: '1.7.12'
          INPUT_ACTIONLINT_SHA256: 0123abcd
        run: uv run --script scripts/ci/install_actionlint.py
      - name: Lint
        run: make lint
"""

#: Pin changes: each must move both the tools key and the Whitaker key.
PIN_CHANGES = {
    "tool version variable": (
        "NEXTEST_VERSION: '0.9.133'",
        "NEXTEST_VERSION: '0.9.134'",
    ),
    "python baseline": ("PYTHON_BASELINE: '3.14'", "PYTHON_BASELINE: '3.15'"),
    "installer action revision": (
        "install-mdtablefix@a84a9e93fef3e4698bc736833c0900e52a9fc3a1",
        "install-mdtablefix@b84a9e93fef3e4698bc736833c0900e52a9fc3a1",
    ),
    "setup-uv revision": (
        "setup-uv@1c37ad07a6a961277cf70c0d37d6f313000f5884",
        "setup-uv@2c37ad07a6a961277cf70c0d37d6f313000f5884",
    ),
    "installer input": (
        "installer-version: '0.2.12'",
        "installer-version: '0.2.13'",
    ),
    "version input": ("version: '0.6.1'", "version: '0.6.2'"),
    "python-version input": ("python-version: '3.14'", "python-version: '3.15'"),
    "tool input": ("tool: nextest@0.9.133", "tool: nextest@0.9.134"),
    "checksum variable": (
        "0123abcd",
        "4567ef01",
    ),
}

#: Edits that install nothing: neither key may move.
UNRELATED_CHANGES = {
    "a new step": (
        "      - name: Lint\n",
        (
            "      - name: Show Ninja version\n        run: ninja --version\n"
            "      - name: Lint\n"
        ),
    ),
    "a changed command": ("run: make lint", "run: make lint-clippy"),
    "a renamed step": ("name: Lint", "name: Lint everything"),
    "a re-indented installation input": (
        "          installer-version: '0.2.12'",
        "            installer-version: '0.2.12'",
    ),
    "a changed pin comment": ("# the cargo-nextest pin", "# the nextest pin"),
    "a whole new job": (
        "jobs:\n",
        "jobs:\n  docs:\n    steps:\n      - run: make nixie\n",
    ),
}


def _gate_keys(tmp_path: pathlib.Path, workflow: str) -> tuple[str, str]:
    """Render the Linux gate and return its tools and Whitaker keys."""
    definitions = load_definitions()
    rendered = render_all(
        tmp_path,
        render_request(
            definitions,
            CHANNEL_A,
            scripts=renderer_scripts(definitions),
            options=RenderOptions(overrides={CI_YML: workflow}),
        ),
    )
    return (
        rendered_value(rendered, "linux", "tools"),
        rendered_value(rendered, "linux", "whitaker"),
    )


@pytest.mark.parametrize("change", sorted(PIN_CHANGES))
def test_a_pin_change_moves_the_tool_and_whitaker_keys(
    tmp_path: pathlib.Path, change: str
) -> None:
    """Changing an installation input must start a fresh archive for both."""
    old, new = PIN_CHANGES[change]
    assert old in BASE_WORKFLOW, f"the fixture must contain the {change} it edits"
    before = _gate_keys(tmp_path, BASE_WORKFLOW)
    after = _gate_keys(tmp_path, BASE_WORKFLOW.replace(old, new))
    assert before[0] != after[0], f"{change} must move the tools key"
    assert before[1] != after[1], f"{change} must move the Whitaker key"


@pytest.mark.parametrize("change", sorted(UNRELATED_CHANGES))
def test_an_unrelated_workflow_edit_keeps_the_tool_and_whitaker_keys(
    tmp_path: pathlib.Path, change: str
) -> None:
    """An edit to ci.yml that installs nothing must not discard the archives."""
    old, new = UNRELATED_CHANGES[change]
    assert old in BASE_WORKFLOW, f"the fixture must contain the text {change} edits"
    before = _gate_keys(tmp_path, BASE_WORKFLOW)
    after = _gate_keys(tmp_path, BASE_WORKFLOW.replace(old, new, 1))
    assert before == after, f"{change} must leave both keys unchanged"
