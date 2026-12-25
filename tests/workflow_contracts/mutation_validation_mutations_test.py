"""Negative controls for the mutation caller's validation gate.

Each case rewrites a copy of the real workflow with ``replace_once`` and
requires the checker to name the defect that rewrite introduces. Without these
controls a checker that silently stopped inspecting the gate would keep
passing the positive test over the unchanged workflow.

Run via ``make test-workflow-contracts``.
"""

import re
import typing as typ

import pytest
import yaml
from mutation_validation_contract import validation_violations
from release_mutation_support import replace_once
from workflow_loading import MUTATION_TESTING_WORKFLOW_PATH

if typ.TYPE_CHECKING:
    import collections.abc as cabc

NEEDS = "    needs: [validate-toolchain]\n"
READER_HEADER = "      - name: Read the pinned toolchain channel\n        shell: bash\n"
CHECKOUT_REF = "          ref: ${{ github.sha }}\n"
HEAD_READ = '          actual_commit="$(git rev-parse HEAD)"\n'


def _remove_needs(text: str) -> str:
    """Remove the edge that serializes validation before mutation."""
    return replace_once(text, re.escape(NEEDS), "")


def _bypass_with_if(text: str) -> str:
    """Run the mutation job even when validation fails."""
    return replace_once(text, re.escape(NEEDS), NEEDS + "    if: always()\n")


def _rename_reader(text: str) -> str:
    """Drop the reader step's identity, leaving an unverified job."""
    return replace_once(
        text,
        "      - name: Read the pinned toolchain channel",
        "      - name: Read nothing",
    )


def _make_reader_non_fatal(text: str) -> str:
    """Keep the reader but let its failure pass the job."""
    return replace_once(
        text,
        READER_HEADER,
        READER_HEADER + "        continue-on-error: true\n",
    )


def _checkout_a_branch(text: str) -> str:
    """Check out a moving branch instead of the event's commit."""
    return replace_once(text, re.escape(CHECKOUT_REF), "          ref: main\n")


def _drop_head_comparison(text: str) -> str:
    """Stop reading the checkout's own HEAD."""
    return replace_once(
        text,
        re.escape(HEAD_READ),
        '          actual_commit="$REQUESTED_COMMIT"\n',
    )


def _rename_legacy_rejection(text: str) -> str:
    """Stop rejecting the legacy rust-toolchain file."""
    return replace_once(
        text,
        "      - name: Reject the legacy rust-toolchain file",
        "      - name: Skip the legacy rust-toolchain file",
    )


def _add_third_job(text: str) -> str:
    """Add a job the validation graph does not expect."""
    return replace_once(
        text,
        re.escape("\n  mutation:\n"),
        "\n  extra:\n    runs-on: ubuntu-latest\n    steps: []\n\n  mutation:\n",
    )


def _widen_report_permissions(text: str) -> str:
    """Let the reporting job push commits as well as write issues."""
    return replace_once(
        text,
        "      issues: write\n",
        "      issues: write\n      contents: write\n",
    )


def _add_a_report_step(text: str) -> str:
    """Run a script beside the shared reporting action."""
    return text.rstrip("\n") + "\n      - run: echo extra\n"


def _widen_permissions(text: str) -> str:
    """Grant the validation job write access."""
    return replace_once(
        text,
        "    permissions:\n      contents: read\n    steps:\n",
        "    permissions:\n      contents: write\n    steps:\n",
    )


def _allow_checkout_credentials(text: str) -> str:
    """Let the validation checkout persist its credentials."""
    return replace_once(
        text,
        "          persist-credentials: false\n",
        "          persist-credentials: true\n",
    )


def _delay_head_comparison(text: str) -> str:
    """Put another step between the checkout and the HEAD comparison."""
    header = "      - name: Verify the checkout is the requested commit\n"
    return replace_once(
        text,
        header,
        "      - name: Intermediate\n        run: true\n" + header,
    )


def _reader_runs_before_legacy(text: str) -> str:
    """Put a reader step ahead of the legacy-file rejection."""
    return replace_once(
        text,
        "      - name: Reject the legacy rust-toolchain file\n",
        "      - name: Read the pinned toolchain channel\n"
        "        shell: bash\n"
        "        run: |\n"
        "          set -euo pipefail\n"
        "          bash scripts/read-toolchain-channel.sh rust-toolchain.toml\n"
        "      - name: Reject the legacy rust-toolchain file\n",
    )


def _condition_the_reader(text: str) -> str:
    """Make the reader step skippable."""
    return replace_once(
        text,
        re.escape(READER_HEADER),
        READER_HEADER + "        if: ${{ false }}\n",
    )


def _install_a_toolchain(text: str) -> str:
    """Add a Cargo invocation to the validation job."""
    return replace_once(
        text,
        re.escape(
            '          set -euo pipefail\n          if [[ ! "$REQUESTED_COMMIT" =~'
        ),
        (
            "          set -euo pipefail\n"
            "          cargo --version\n"
            '          if [[ ! "$REQUESTED_COMMIT" =~'
        ),
    )


#: Mutation name to its rewrite and the violation the checker must report.
MUTATIONS: typ.Final[tuple[tuple[str, cabc.Callable[[str], str], str], ...]] = (
    ("remove-needs", _remove_needs, "missing-needs-edge"),
    ("bypass-if", _bypass_with_if, "mutation-if-bypasses-validation"),
    ("rename-reader", _rename_reader, "missing-reader-step"),
    ("non-fatal-reader", _make_reader_non_fatal, "non-fatal-step"),
    ("checkout-branch", _checkout_a_branch, "checkout-ref"),
    ("drop-head-comparison", _drop_head_comparison, "missing-head-comparison"),
    ("rename-legacy-rejection", _rename_legacy_rejection, "missing-legacy-rejection"),
    ("add-third-job", _add_third_job, "unexpected-job-graph"),
    ("widen-permissions", _widen_permissions, "validation-permissions"),
    ("widen-report-permissions", _widen_report_permissions, "report-permissions"),
    ("add-report-step", _add_a_report_step, "report-steps"),
    ("persist-credentials", _allow_checkout_credentials, "checkout-credentials"),
    ("delay-head-comparison", _delay_head_comparison, "head-comparison-not-immediate"),
    (
        "reader-before-legacy",
        _reader_runs_before_legacy,
        "reader-before-legacy-rejection",
    ),
    ("install-toolchain", _install_a_toolchain, "installs-toolchain"),
    ("conditional-reader", _condition_the_reader, "conditional-validation-step"),
)


@pytest.mark.parametrize(
    ("name", "rewrite", "expected"),
    MUTATIONS,
    ids=[name for name, _, _ in MUTATIONS],
)
def test_each_validation_regression_is_named(
    name: str, rewrite: cabc.Callable[[str], str], expected: str
) -> None:
    """The checker reports the specific defect each rewrite introduces."""
    text = MUTATION_TESTING_WORKFLOW_PATH.read_text(encoding="utf-8")
    mutated = rewrite(text)
    found = validation_violations(yaml.safe_load(mutated))
    assert expected in found, (
        f"the {name} control must report {expected!r}, reported {found!r}"
    )
