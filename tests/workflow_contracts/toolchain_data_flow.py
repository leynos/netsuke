"""Check that every workflow toolchain input follows rust-toolchain.toml.

The workflow literals this contract replaces were only ever *compared* with
the file's channel, so a literal copied from the file passed until the file
moved. These checks instead evaluate the data flow: each shared action's
``with.toolchain`` must be the resolver's exported expression, the cache
renderers must derive their prefixes from that same variable, and the restore
fields must name the outputs those renderers write. A literal YAML channel is
a violation even when it happens to equal today's pin, because it will not
follow the next one.

The module holds pure checks over loaded definitions. Executing the cache
renderers lives in ``toolchain_renderers.py``, and the test module runs both
the renderers and the resolver; it mutates copies of the real definitions and
requires the named violations here.

Run via ``make test-workflow-contracts``.
"""

import dataclasses
import typing as typ

from toolchain_contract_types import DefinitionShapeError, Violation
from toolchain_rendered_keys import check_rendered

if typ.TYPE_CHECKING:
    import collections.abc as cabc

SETUP_RUST = "leynos/shared-actions/.github/actions/setup-rust@"
RUST_BUILD_RELEASE = "leynos/shared-actions/.github/actions/rust-build-release@"
RESOLVER = "./.github/actions/resolve-toolchain"
TOOLCHAIN_EXPRESSION = "${{ env.NETSUKE_RUST_TOOLCHAIN }}"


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


#: Every application-toolchain consumer. A job added to this list without the
#: resolver-and-expression shape fails the contract; one omitted is caught by
#: the scan that requires every setup-rust input to be listed.
TOOLCHAIN_JOBS: typ.Final[tuple[JobExpectation, ...]] = (
    JobExpectation("ci.yml", "build-test", "Setup Rust", SETUP_RUST),
    JobExpectation("ci.yml", "kani-smoke", "Setup Rust", SETUP_RUST),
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


def _mapping(value: object, detail: str) -> dict[str, object]:
    """Return a mapping value or fail with the expected shape."""
    if not isinstance(value, dict):
        raise DefinitionShapeError(detail)
    return value


def job_steps(document: object, job: str) -> list[dict[str, object]] | None:
    """Return a job's step mappings, or ``None`` when the job is absent."""
    jobs = document.get("jobs") if isinstance(document, dict) else None
    if not isinstance(jobs, dict) or job not in jobs:
        return None
    steps = _mapping(jobs[job], f"jobs.{job}").get("steps")
    if not isinstance(steps, list):
        return []
    return [step for step in steps if isinstance(step, dict)]


def named_step(
    steps: cabc.Iterable[dict[str, object]], name: str
) -> dict[str, object] | None:
    """Return the step with ``name``, or ``None``."""
    return next((step for step in steps if step.get("name") == name), None)


def inputs(step: dict[str, object]) -> dict[str, object]:
    """Return a step's ``with`` mapping, or an empty one."""
    with_block = step.get("with")
    return with_block if isinstance(with_block, dict) else {}


def evaluate_toolchain(value: object, channel: str) -> tuple[str | None, bool]:
    """Evaluate a toolchain input, reporting whether it was a literal.

    Returns
    -------
    tuple[str or None, bool]
        The evaluated value, or ``None`` when absent, and whether it was a
        literal YAML string rather than the resolver's expression.
    """
    if value is None:
        return None, False
    text = str(value)
    if text == TOOLCHAIN_EXPRESSION:
        return channel, False
    return text, True


def _resolver_index(steps: list[dict[str, object]]) -> int | None:
    """Return the resolver step's index, or ``None`` when it is absent."""
    return next(
        (
            index
            for index, candidate in enumerate(steps)
            if candidate.get("uses") == RESOLVER
        ),
        None,
    )


def _input_violations(value: object, channel: str, location: str) -> list[Violation]:
    """Check one shared action's ``with.toolchain`` value."""
    evaluated, is_literal = evaluate_toolchain(value, channel)
    if evaluated is None:
        return [Violation("missing-toolchain-input", location)]
    if is_literal:
        return [
            Violation(
                "literal-toolchain-input",
                f"{location} passes {evaluated!r} instead of {TOOLCHAIN_EXPRESSION}",
            )
        ]
    if evaluated != channel:
        return [
            Violation(
                "toolchain-input-mismatch",
                f"{location} resolves to {evaluated!r}, expected {channel!r}",
            )
        ]
    return []


def _job_violations(
    expectation: JobExpectation, steps: list[dict[str, object]], channel: str
) -> list[Violation]:
    """Check one job's shared-action step and the resolver before it."""
    location = f"{expectation.workflow} {expectation.job}"
    step = named_step(steps, expectation.step)
    if step is None:
        return [Violation("missing-step", f"{location} {expectation.step}")]
    found: list[Violation] = []
    if not str(step.get("uses", "")).startswith(expectation.action):
        found.append(
            Violation(
                "unexpected-action",
                f"{location} {expectation.step} uses {step.get('uses')!r}",
            )
        )
    resolver = _resolver_index(steps)
    if resolver is None:
        found.append(Violation("missing-resolver", location))
    elif resolver > steps.index(step):
        found.append(Violation("resolver-after-consumer", location))
    found.extend(_input_violations(inputs(step).get("toolchain"), channel, location))
    return found


def check_toolchain_jobs(
    definitions: cabc.Mapping[str, object], channel: str
) -> list[Violation]:
    """Check every shared action receives the resolver's exported channel."""
    found: list[Violation] = []
    for expectation in TOOLCHAIN_JOBS:
        document = definitions.get(expectation.workflow)
        if document is None:
            found.append(Violation("missing-workflow", expectation.workflow))
            continue
        steps = job_steps(document, expectation.job)
        if steps is None:
            found.append(
                Violation("missing-job", f"{expectation.workflow} {expectation.job}")
            )
            continue
        found.extend(_job_violations(expectation, steps, channel))
    return found


def check_windows_cache_inputs(
    definitions: cabc.Mapping[str, object], channel: str
) -> list[Violation]:
    """Check every Windows cache caller passes the resolved channel."""
    found: list[Violation] = []
    for workflow, job, step_name in WINDOWS_CACHE_INPUTS:
        location = f"{workflow} {job} {step_name}"
        document = definitions.get(workflow)
        steps = job_steps(document, job) if document is not None else None
        step = named_step(steps or [], step_name)
        if step is None:
            found.append(Violation("missing-cache-step", location))
            continue
        value, is_literal = evaluate_toolchain(inputs(step).get("toolchain"), channel)
        if value is None:
            found.append(Violation("missing-cache-toolchain-input", location))
        elif is_literal:
            found.append(
                Violation("cache-input-literal", f"{location} passes {value!r}")
            )
        elif value != channel:
            found.append(
                Violation(
                    "cache-input-mismatch",
                    f"{location} resolves to {value!r}, expected {channel!r}",
                )
            )
    return found


def _run_text(step: dict[str, object] | None) -> str:
    """Return a step's ``run`` body, or the empty string."""
    return str(step.get("run", "")) if step is not None else ""


def _requires(variable: str, text: str, detail: str) -> list[Violation]:
    """Require a renderer body to reference the channel variable."""
    if variable in text:
        return []
    return [Violation("renderer-missing-channel", detail)]


def check_renderer_wiring(definitions: cabc.Mapping[str, object]) -> list[Violation]:
    """Require each renderer to derive its prefixes from the channel variable."""
    found: list[Violation] = []
    linux = definitions.get("linux-gate-cache")
    linux_steps = action_steps(linux)
    found.extend(
        _requires(
            "${NETSUKE_RUST_TOOLCHAIN}",
            _run_text(named_step(linux_steps, "Render cache keys")),
            "linux-gate-cache Render cache keys",
        )
    )
    windows = definitions.get("windows-gate-cache")
    found.extend(
        _requires(
            "${NETSUKE_RUST_TOOLCHAIN}",
            _run_text(named_step(action_steps(windows), "Render cache keys")),
            "windows-gate-cache Render cache keys",
        )
    )
    for workflow, step_name in (
        ("coverage-main.yml", "Render cache key"),
        ("netsukefile-test.yml", "Render cache keys"),
    ):
        document = definitions.get(workflow)
        steps = job_steps(document, first_job(document)) if document else []
        found.extend(
            _requires(
                "${NETSUKE_RUST_TOOLCHAIN}",
                _run_text(named_step(steps or [], step_name)),
                f"{workflow} {step_name}",
            )
        )
    return found


def action_steps(document: object) -> list[dict[str, object]]:
    """Return a composite action's steps."""
    runs = document.get("runs") if isinstance(document, dict) else None
    steps = _mapping(runs, "runs").get("steps") if isinstance(runs, dict) else None
    return (
        [step for step in steps if isinstance(step, dict)]
        if isinstance(steps, list)
        else []
    )


def first_job(document: object) -> str:
    """Return the first job identifier in a workflow document."""
    jobs = (
        _mapping(document, "workflow").get("jobs")
        if isinstance(document, dict)
        else None
    )
    return next(iter(_mapping(jobs, "jobs")), "") if isinstance(jobs, dict) else ""


def check_restore_wiring(definitions: cabc.Mapping[str, object]) -> list[Violation]:
    """Require every restore field to name the output its renderer writes."""
    found: list[Violation] = []
    windows = action_steps(definitions.get("windows-gate-cache"))
    for name, key, prefix in (
        ("Restore Cargo download store", "registry", "registry-prefix"),
        ("Restore compiler cache", "sccache", "sccache-prefix"),
    ):
        step = named_step(windows, name)
        found.extend(
            _restore_violations(step, f"windows-gate-cache {name}", key, prefix)
        )
    linux = action_steps(definitions.get("linux-gate-cache"))
    found.extend(
        _restore_violations(
            named_step(linux, "Restore Cargo download store"),
            "linux-gate-cache Restore Cargo download store",
            "registry",
            "registry-prefix",
        )
    )
    for workflow, step_name in (
        ("coverage-main.yml", "Restore Cargo download store"),
        ("netsukefile-test.yml", "Restore Cargo download store"),
    ):
        document = definitions.get(workflow)
        steps = job_steps(document, first_job(document)) if document else []
        found.extend(
            _restore_violations(
                named_step(steps or [], step_name),
                f"{workflow} {step_name}",
                "CARGO_CACHE_KEY",
                "CARGO_CACHE_PREFIX",
            )
        )
    return found


def _restore_violations(
    step: dict[str, object] | None, detail: str, key: str, prefix: str
) -> list[Violation]:
    """Check one restore step's ``key`` and ``restore-keys`` inputs."""
    if step is None:
        return [Violation("missing-restore-step", detail)]
    with_block = inputs(step)
    expected_key = f"${{{{ steps.keys.outputs.{key} }}}}"
    expected_prefix = f"${{{{ steps.keys.outputs['{prefix}'] }}}}"
    if key.startswith("CARGO_"):
        expected_key = f"${{{{ env.{key} }}}}"
        expected_prefix = f"${{{{ env.{prefix} }}}}"
    found: list[Violation] = []
    if with_block.get("key") != expected_key:
        found.append(
            Violation(
                "disconnected-restore-field",
                f"{detail} key is {with_block.get('key')!r}, expected {expected_key!r}",
            )
        )
    if with_block.get("restore-keys") != expected_prefix:
        found.append(
            Violation(
                "disconnected-restore-field",
                f"{detail} restore-keys is {with_block.get('restore-keys')!r}, "
                f"expected {expected_prefix!r}",
            )
        )
    return found


def violations(
    definitions: cabc.Mapping[str, object],
    rendered: cabc.Mapping[str, cabc.Mapping[str, str]],
    channel: str,
) -> list[Violation]:
    """Return every defect across inputs, wiring and rendered keys."""
    return [
        *check_toolchain_jobs(definitions, channel),
        *check_windows_cache_inputs(definitions, channel),
        *check_renderer_wiring(definitions),
        *check_restore_wiring(definitions),
        *check_rendered(rendered, channel),
    ]
