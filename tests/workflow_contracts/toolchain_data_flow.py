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

from toolchain_consumer_scan import check_unlisted_consumers
from toolchain_contract_types import Rendered, Violation
from toolchain_expectations import (
    TOOLCHAIN_JOBS,
    WINDOWS_CACHE_INPUTS,
    JobExpectation,
)
from toolchain_rendered_keys import check_rendered
from toolchain_restore_wiring import check_restore_wiring
from toolchain_steps import action_steps, first_job, inputs, job_steps, named_step

if typ.TYPE_CHECKING:
    import collections.abc as cabc

RESOLVER = "./.github/actions/resolve-toolchain"
TOOLCHAIN_EXPRESSION = "${{ env.NETSUKE_RUST_TOOLCHAIN }}"


@dataclasses.dataclass(frozen=True, slots=True)
class InputViolationNames:
    """The missing and literal violation names one caller reports.

    Attributes
    ----------
    missing
        Name used when the toolchain input is absent.
    literal
        Name used when the input is a literal rather than the expression.
    """

    missing: str
    literal: str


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


def _input_violations(
    value: object,
    channel: str,
    location: str,
    names: InputViolationNames,
) -> list[Violation]:
    """Check one action's ``with.toolchain`` value under the caller's names."""
    evaluated, is_literal = evaluate_toolchain(value, channel)
    if evaluated is None:
        return [Violation(names.missing, location)]
    if is_literal:
        return [
            Violation(
                names.literal,
                f"{location} passes {evaluated!r} instead of {TOOLCHAIN_EXPRESSION}",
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
    found.extend(
        _input_violations(
            inputs(step).get("toolchain"),
            channel,
            location,
            InputViolationNames("missing-toolchain-input", "literal-toolchain-input"),
        )
    )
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
        found.extend(
            _input_violations(
                inputs(step).get("toolchain"),
                channel,
                location,
                InputViolationNames(
                    "missing-cache-toolchain-input", "cache-input-literal"
                ),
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


def violations(
    definitions: cabc.Mapping[str, object],
    rendered: cabc.Mapping[str, Rendered],
    channel: str,
) -> list[Violation]:
    """Return every defect across consumers, inputs, wiring and rendered keys."""
    listed = frozenset((job.workflow, job.job) for job in TOOLCHAIN_JOBS)
    return [
        *check_unlisted_consumers(definitions, listed),
        *check_toolchain_jobs(definitions, channel),
        *check_windows_cache_inputs(definitions, channel),
        *check_renderer_wiring(definitions),
        *check_restore_wiring(definitions, rendered),
        *check_rendered(rendered, channel),
    ]
