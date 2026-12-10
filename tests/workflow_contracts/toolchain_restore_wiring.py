"""Evaluate cache restore expressions against the rendered step outputs.

A restore field can contain text that resembles the renderer's output reference
and still be disconnected: it can name a different step identifier, a different
output, or the wrong destination file. These checks resolve each actual ``key``
and ``restore-keys`` expression from the renderer step's declared identifier and
decoded output scope, then compare the resolved value with the value that
renderer wrote. A renamed renderer identifier therefore fails even though the
expression still looks plausible.

Run via ``make test-workflow-contracts``.
"""

import dataclasses
import re
import typing as typ

from toolchain_contract_types import ENV_SCOPE, OUTPUT_SCOPE, Rendered, Violation
from toolchain_steps import action_steps, first_job, inputs, job_steps, named_step

if typ.TYPE_CHECKING:
    import collections.abc as cabc

_STEP_OUTPUT = re.compile(
    r"\$\{\{\s*steps\.(?P<step>[A-Za-z0-9_-]+)\.outputs\."
    r"(?P<name>[A-Za-z0-9_-]+)\s*\}\}"
)
_STEP_OUTPUT_BRACKET = re.compile(
    r"\$\{\{\s*steps\.(?P<step>[A-Za-z0-9_-]+)\.outputs\["
    r"['\"](?P<name>[^'\"]+)['\"]\]\s*\}\}"
)
_ENV = re.compile(r"\$\{\{\s*env\.(?P<name>[A-Za-z0-9_-]+)\s*\}\}")


@dataclasses.dataclass(frozen=True, slots=True, kw_only=True)
class RestoreCase:
    """One restore step and the renderer output it must consume.

    Attributes
    ----------
    detail
        Location used in violation details.
    definition
        Key in the loaded definitions holding the steps.
    is_action
        Whether the definition is a composite action rather than a workflow.
    renderer_step
        Name of the step that renders the cache keys.
    restore_step
        Name of the restore step.
    family
        Rendered family the renderer belongs to.
    key_name
        Output name the ``key`` field must resolve to.
    prefix_name
        Output name the ``restore-keys`` field must resolve to.
    scope
        Destination scope the renderer writes: ``output`` or ``env``.
    """

    detail: str
    definition: str
    is_action: bool
    renderer_step: str
    restore_step: str
    family: str
    key_name: str
    prefix_name: str
    scope: str


#: Every restore connection the application toolchain contract owns.
RESTORE_CASES: typ.Final[tuple[RestoreCase, ...]] = (
    RestoreCase(
        detail="windows-gate-cache Restore Cargo download store",
        definition="windows-gate-cache",
        is_action=True,
        renderer_step="Render cache keys",
        restore_step="Restore Cargo download store",
        family="windows-gate",
        key_name="registry",
        prefix_name="registry-prefix",
        scope=OUTPUT_SCOPE,
    ),
    RestoreCase(
        detail="windows-gate-cache Restore compiler cache",
        definition="windows-gate-cache",
        is_action=True,
        renderer_step="Render cache keys",
        restore_step="Restore compiler cache",
        family="windows-gate",
        key_name="sccache",
        prefix_name="sccache-prefix",
        scope=OUTPUT_SCOPE,
    ),
    RestoreCase(
        detail="linux-gate-cache Restore Cargo download store",
        definition="linux-gate-cache",
        is_action=True,
        renderer_step="Render cache keys",
        restore_step="Restore Cargo download store",
        family="linux",
        key_name="registry",
        prefix_name="registry-prefix",
        scope=OUTPUT_SCOPE,
    ),
    RestoreCase(
        detail="coverage-main.yml Restore Cargo download store",
        definition="coverage-main.yml",
        is_action=False,
        renderer_step="Render cache key",
        restore_step="Restore Cargo download store",
        family="coverage",
        key_name="CARGO_CACHE_KEY",
        prefix_name="CARGO_CACHE_PREFIX",
        scope=ENV_SCOPE,
    ),
    RestoreCase(
        detail="netsukefile-test.yml Restore Cargo download store",
        definition="netsukefile-test.yml",
        is_action=False,
        renderer_step="Render cache keys",
        restore_step="Restore Cargo download store",
        family="netsukefile",
        key_name="CARGO_CACHE_KEY",
        prefix_name="CARGO_CACHE_PREFIX",
        scope=ENV_SCOPE,
    ),
)


def _steps(
    definitions: cabc.Mapping[str, object], case: RestoreCase
) -> list[dict[str, object]]:
    """Return the steps holding one restore connection."""
    document = definitions.get(case.definition)
    if case.is_action:
        return action_steps(document)
    return job_steps(document, first_job(document)) or []


def check_restore_wiring(
    definitions: cabc.Mapping[str, object],
    rendered: cabc.Mapping[str, Rendered],
) -> list[Violation]:
    """Resolve every restore field against its renderer's actual step output."""
    found: list[Violation] = []
    for case in RESTORE_CASES:
        found.extend(_case_violations(definitions, rendered, case))
    return found


def _case_violations(
    definitions: cabc.Mapping[str, object],
    rendered: cabc.Mapping[str, Rendered],
    case: RestoreCase,
) -> list[Violation]:
    """Check one restore step's two fields against the rendered family."""
    steps = _steps(definitions, case)
    renderer = named_step(steps, case.renderer_step)
    if renderer is None:
        return [Violation("missing-renderer-step", case.detail)]
    restore = named_step(steps, case.restore_step)
    if restore is None:
        return [Violation("missing-restore-step", case.detail)]
    rendered_family = rendered.get(case.family)
    if rendered_family is None:
        return [Violation("missing-renderer-output", case.family)]
    found: list[Violation] = []
    if _step_index(steps, renderer) > _step_index(steps, restore):
        found.append(Violation("restore-before-renderer", case.detail))
    match renderer.get("id"):
        case str() as step_id if step_id.strip():
            renderer_id = step_id
        case _ if case.scope == ENV_SCOPE:
            # An env restore reads the job environment, not a step output, so
            # the renderer needs no step identifier for this connection.
            renderer_id = ""
        case _:
            found.append(Violation("missing-renderer-step-id", case.detail))
            return found
    found.extend(_field_violations(case, renderer_id, inputs(restore), rendered_family))
    return found


def _step_index(
    steps: cabc.Sequence[dict[str, object]], step: dict[str, object]
) -> int:
    """Return the position of one named step in its definition's step list."""
    return next(index for index, candidate in enumerate(steps) if candidate is step)


def _field_violations(
    case: RestoreCase,
    renderer_id: str,
    with_block: cabc.Mapping[str, object],
    rendered: Rendered,
) -> list[Violation]:
    """Check the ``key`` and ``restore-keys`` expressions of one restore step."""
    found: list[Violation] = []
    for field, expected_name in (
        ("key", case.key_name),
        ("restore-keys", case.prefix_name),
    ):
        expected = rendered.value(expected_name, case.scope)
        if not expected:
            found.append(
                Violation(
                    "disconnected-restore-field",
                    f"{case.detail} {field}: renderer wrote no "
                    f"{expected_name} in {case.scope} scope",
                )
            )
            continue
        expression = with_block.get(field)
        resolved = _resolve_expression(expression, renderer_id, rendered)
        if resolved != expected:
            found.append(
                Violation(
                    "disconnected-restore-field",
                    f"{case.detail} {field} is {expression!r}, resolving to "
                    f"{resolved!r}; expected {expected!r} from "
                    f"steps.{renderer_id}.outputs / env",
                )
            )
    return found


def _resolve_expression(
    expression: object, renderer_id: str, rendered: Rendered
) -> str | None:
    """Resolve a supported expression against one renderer's decoded scopes."""
    match expression:
        case str() as text:
            return _resolve_text(text, renderer_id, rendered)
        case _:
            return None


def _resolve_text(text: str, renderer_id: str, rendered: Rendered) -> str | None:
    """Resolve one expression string, or return ``None`` when disconnected."""
    match = _STEP_OUTPUT.fullmatch(text) or _STEP_OUTPUT_BRACKET.fullmatch(text)
    if match is not None:
        return _output_value(match, renderer_id, rendered)
    match = _ENV.fullmatch(text)
    if match is not None:
        return rendered.environment.get(match.group("name"))
    return None


def _output_value(
    match: re.Match[str], renderer_id: str, rendered: Rendered
) -> str | None:
    """Return the referenced output when the step identifier is the renderer."""
    if match.group("step") != renderer_id:
        return None
    return rendered.outputs.get(match.group("name"))
