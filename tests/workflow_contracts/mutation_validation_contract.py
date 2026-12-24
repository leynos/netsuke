"""Check the mutation caller's pre-provisioning toolchain gate.

The shared mutation workflow takes no toolchain input and reads
``rust-toolchain.toml`` itself, falling back to ``stable`` when the file is
missing. This repository therefore gates the caller with a local
``validate-toolchain`` job that checks out ``github.sha``, proves the checkout
is that commit, refuses the legacy ``rust-toolchain`` file, and runs the strict
reader before the external workflow may provision anything.

The checks return stable kebab-case names so the mutation tests can require a
specific violation rather than merely a non-empty list.

Run via ``make test-workflow-contracts``.
"""

import typing as typ

from toolchain_contract_types import DefinitionShapeError

if typ.TYPE_CHECKING:
    import collections.abc as cabc

VALIDATION_JOB = "validate-toolchain"
MUTATION_JOB = "mutation"
REPORT_JOB = "report-failure"
#: The only action the reporting job may run. It opens or comments on an issue.
REPORT_ACTION = "leynos/shared-actions/.github/actions/report-scheduled-failure@"
HEAD_STEP = "Verify the checkout is the requested commit"
LEGACY_STEP = "Reject the legacy rust-toolchain file"
READER_STEP = "Read the pinned toolchain channel"
READER_SCRIPT = "scripts/read-toolchain-channel.sh"

#: Fragments that would mean the validation job installed a tool it does not
#: need. The job exists to read one file with Bash and Git.
_RUST_INSTALLERS = ("setup-rust", "rust-toolchain@", "actions-rs", "dtolnay/")
_RUST_COMMANDS = ("rustup ", "cargo ", "uv run", "python ")


def _mapping(value: object, detail: str) -> dict[str, object]:
    """Return a mapping value or fail with the expected shape."""
    match value:
        case dict() as mapping:
            return mapping
        case _:
            raise DefinitionShapeError(detail)


def _mapping_or_none(value: object) -> dict[str, object] | None:
    """Return a mapping value, or ``None`` for any other shape."""
    match value:
        case dict() as mapping:
            return mapping
        case _:
            return None


def _steps(job: dict[str, object]) -> list[dict[str, object]]:
    """Return a job's step mappings."""
    match job.get("steps"):
        case list() as declared:
            found: list[dict[str, object]] = []
            for item in declared:
                match item:
                    case dict() as step:
                        found.append(step)
            return found
        case _:
            return []


def _named(
    steps: cabc.Iterable[dict[str, object]], name: str
) -> dict[str, object] | None:
    """Return the step with ``name``, or ``None``."""
    return next((step for step in steps if step.get("name") == name), None)


def _job_set_violation(jobs: dict[str, object]) -> list[str]:
    """Require exactly the validation job, the mutation caller and the reporter."""
    if set(jobs) == {VALIDATION_JOB, MUTATION_JOB, REPORT_JOB}:
        return []
    return ["unexpected-job-graph"]


def _report_violations(jobs: dict[str, object]) -> list[str]:
    """Require the reporting job to write issues and do nothing else.

    It runs outside the validation gate, so it may neither hold another
    permission nor run a step besides the shared reporting action.

    Returns
    -------
    list[str]
        ``report-permissions`` and ``report-steps``, where they apply.
    """
    report = _mapping_or_none(jobs.get(REPORT_JOB))
    if report is None:
        return []
    found: list[str] = []
    if report.get("permissions") != {"issues": "write"}:
        found.append("report-permissions")
    match _steps(report):
        case [step] if str(step.get("uses", "")).startswith(REPORT_ACTION):
            pass
        case _:
            found.append("report-steps")
    return found


def _validation_permissions(validation: object) -> list[str]:
    """Require the validation job to hold only read access."""
    match validation:
        case dict() as job:
            if job.get("permissions") == {"contents": "read"}:
                return []
            return ["validation-permissions"]
        case _:
            return ["missing-validation-job"]


def _mutation_edges(mutation: object) -> list[str]:
    """Require the caller to depend on validation and not bypass it."""
    match mutation:
        case dict() as job:
            found: list[str] = []
            if job.get("needs") != [VALIDATION_JOB]:
                found.append("missing-needs-edge")
            if "if" in job:
                found.append("mutation-if-bypasses-validation")
            return found
        case _:
            return ["missing-mutation-job"]


def _graph_violations(
    jobs: dict[str, object],
) -> tuple[list[str], dict[str, object] | None, dict[str, object] | None]:
    """Check the job set, the ``needs`` edge and each job's permissions."""
    validation = jobs.get(VALIDATION_JOB)
    mutation = jobs.get(MUTATION_JOB)
    found = [
        *_job_set_violation(jobs),
        *_validation_permissions(validation),
        *_mutation_edges(mutation),
    ]
    return found, _mapping_or_none(validation), _mapping_or_none(mutation)


def _checkout_violations(
    steps: list[dict[str, object]],
) -> tuple[list[str], int]:
    """Check the checkout pins the event's commit and keeps its credentials."""
    checkout = next(
        (
            step
            for step in steps
            if str(step.get("uses", "")).startswith("actions/checkout@")
        ),
        None,
    )
    if checkout is None:
        return ["missing-checkout"], -1
    match checkout.get("with"):
        case dict() as with_block:
            inputs = with_block
        case _:
            inputs = {}
    found: list[str] = _conditional(checkout)
    if inputs.get("ref") != "${{ github.sha }}":
        found.append("checkout-ref")
    if inputs.get("persist-credentials") is not False:
        found.append("checkout-credentials")
    return found, steps.index(checkout)


def _head_violations(steps: list[dict[str, object]], checkout_index: int) -> list[str]:
    """Check the checkout's own HEAD is compared against the request."""
    head = _named(steps, HEAD_STEP)
    if head is None:
        return ["missing-head-comparison"]
    found: list[str] = _conditional(head)
    if steps.index(head) != checkout_index + 1:
        found.append("head-comparison-not-immediate")
    script = str(head.get("run", ""))
    if "git rev-parse HEAD" not in script or "!=" not in script:
        found.append("missing-head-comparison")
    return found


def _gate_step_violations(steps: list[dict[str, object]]) -> list[str]:
    """Check the legacy-file rejection and the strict reader are present."""
    found: list[str] = []
    legacy = _named(steps, LEGACY_STEP)
    reader = _named(steps, READER_STEP)
    found.extend(_conditional(legacy))
    found.extend(_conditional(reader))
    if legacy is None or "-e rust-toolchain" not in str(legacy.get("run", "")):
        found.append("missing-legacy-rejection")
    if reader is None or READER_SCRIPT not in str(reader.get("run", "")):
        found.append("missing-reader-step")
    if _reader_runs_before_legacy(steps, legacy, reader):
        found.append("reader-before-legacy-rejection")
    return found


def _conditional(step: dict[str, object] | None) -> list[str]:
    """Reject a condition that could skip a required validation step."""
    if step is not None and "if" in step:
        return ["conditional-validation-step"]
    return []


def _reader_runs_before_legacy(
    steps: list[dict[str, object]],
    legacy: dict[str, object] | None,
    reader: dict[str, object] | None,
) -> bool:
    """Return whether both steps exist and the reader runs first."""
    if legacy is None or reader is None:
        return False
    return steps.index(legacy) > steps.index(reader)


def _tooling_violations(steps: list[dict[str, object]]) -> list[str]:
    """Check the job neither hides a failure nor installs a toolchain."""
    found: list[str] = []
    for step in steps:
        if "continue-on-error" in step:
            found.append("non-fatal-step")
        if _installs_toolchain(step):
            found.append("installs-toolchain")
    return found


def _installs_toolchain(step: dict[str, object]) -> bool:
    """Return whether a step would provision Rust, Python or uv."""
    uses = str(step.get("uses", "")).lower()
    script = str(step.get("run", "")).lower()
    return any(fragment in uses for fragment in _RUST_INSTALLERS) or any(
        fragment in script for fragment in _RUST_COMMANDS
    )


def validation_violations(workflow: dict[str, object]) -> list[str]:
    """Return the named defects in the validation gate and its edge.

    Parameters
    ----------
    workflow
        Parsed ``mutation-testing.yml`` document.

    Returns
    -------
    list[str]
        Stable violation names: ``unexpected-job-graph``,
        ``missing-validation-job``, ``missing-mutation-job``,
        ``missing-needs-edge``, ``mutation-if-bypasses-validation``,
        ``validation-permissions``, ``missing-checkout``, ``checkout-ref``,
        ``checkout-credentials``, ``missing-head-comparison``,
        ``head-comparison-not-immediate``, ``missing-legacy-rejection``,
        ``missing-reader-step``, ``reader-before-legacy-rejection``,
        ``conditional-validation-step``, ``non-fatal-step`` and
        ``installs-toolchain``, plus ``report-permissions`` and
        ``report-steps`` for the reporting job.
    """
    jobs = _mapping(workflow.get("jobs"), "the workflow jobs")
    graph_found, validation, _ = _graph_violations(jobs)
    found = [*graph_found, *_report_violations(jobs)]
    if validation is None:
        return found
    steps = _steps(validation)
    checkout_found, checkout_index = _checkout_violations(steps)
    return [
        *found,
        *checkout_found,
        *_head_violations(steps, checkout_index),
        *_gate_step_violations(steps),
        *_tooling_violations(steps),
    ]
