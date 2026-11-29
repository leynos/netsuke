"""Hold the manual-dispatch trigger contract for the release dry run.

`release-dry-run.yml` offers a manual rehearsal trigger alongside its
pull-request events. The trigger must select a candidate without widening the
workflow's interface: exactly one optional string input, defaulting to `auto`,
which the caller forwards to `release.yml`. The release-path contract calls
this check; it lives in its own module so the caller checks and the publish-path
orchestration stay inside the module size limit.

Run via ``make test-workflow-contracts``.
"""

DISPATCH_INPUT = "candidate-ref"

#: The candidate input's type and default, which identify the one input a
#: manual rehearsal may offer.
_REQUIRED_INPUT_FIELDS = {"type": "string", "default": "auto"}


def _check_input_fields(candidate: dict[str, object], violations: list[str]) -> None:
    """Require the candidate input's type, default and optionality."""
    for field, expected in _REQUIRED_INPUT_FIELDS.items():
        if candidate.get(field) != expected:
            violations.append(
                f"caller.workflow-dispatch-inputs.{DISPATCH_INPUT}: {field} must "
                f"be {expected!r}"
            )
    if candidate.get("required") is True:
        violations.append(
            f"caller.workflow-dispatch-inputs.{DISPATCH_INPUT}: must be optional"
        )


def check_dispatch_trigger(
    triggers: dict[str, object], violations: list[str]
) -> None:
    """Require a manual dispatch offering exactly one optional string input.

    The input is what lets a maintainer benchmark a chosen candidate. Anything
    else on the trigger would widen the rehearsal's interface, and a boolean or
    choice input could not name a tag or branch.
    """
    dispatch = triggers.get("workflow_dispatch")
    if not isinstance(dispatch, dict):
        violations.append(
            "caller.workflow-dispatch: release-dry-run must declare a "
            "workflow_dispatch trigger"
        )
        return
    inputs = dispatch.get("inputs")
    if not isinstance(inputs, dict) or set(inputs) != {DISPATCH_INPUT}:
        violations.append(
            "caller.workflow-dispatch-inputs: the dispatch trigger must "
            f"declare only {DISPATCH_INPUT!r}"
        )
        return
    candidate = inputs[DISPATCH_INPUT]
    if not isinstance(candidate, dict):
        violations.append(
            f"caller.workflow-dispatch-inputs.{DISPATCH_INPUT}: must be a mapping"
        )
        return
    _check_input_fields(candidate, violations)