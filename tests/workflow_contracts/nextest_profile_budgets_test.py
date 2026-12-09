"""Hold each dedicated Nextest profile to its contracted per-test budget.

The default and coverage profiles keep the five-minute allowance. The Kani
profile owns the cold compile allowance, and the mutation-selection profile
owns the wider exclusion probe's two compiler runs, measured at 466.20 s on
the two-vCPU CI runner. Neither dedicated profile is selected by `make test`
or the coverage lanes, so this module pins each budget where it belongs.

Run via ``make test-workflow-contracts``.
"""

import tomllib

from workflow_loading import REPO_ROOT, require_list, require_mapping


def test_only_dedicated_profiles_have_extended_budgets() -> None:
    """Keep long allowances scoped to profiles a dedicated target selects.

    Ordinary and coverage profiles retain the five-minute default. The Kani
    profile owns the cold compile allowance, and the mutation-selection
    profile owns the wider exclusion probe, which measured 466.20 s on the
    two-vCPU CI runner. Neither profile is selected by `make test` or the
    coverage lanes.
    """
    config = tomllib.loads(
        (REPO_ROOT / ".config" / "nextest.toml").read_text(encoding="utf-8")
    )
    profiles = require_mapping(config["profile"], "nextest profile table")
    _assert_ordinary_profile(
        require_mapping(profiles["default"], "nextest default profile")
    )
    _assert_kani_profile(require_mapping(profiles["kani"], "nextest Kani profile"))
    _assert_mutation_selection_profile(
        require_mapping(
            profiles["mutation-selection"], "nextest mutation-selection profile"
        )
    )


def _assert_ordinary_profile(profile: dict[str, object]) -> None:
    """Assert the default profile keeps the five-period allowance."""
    timeout = profile["slow-timeout"]
    assert timeout == {"period": "60s", "terminate-after": 5}, (
        f"the default profile's slow-timeout changed: {timeout}"
    )
    overrides = require_list(profile.get("overrides", []), "default overrides")
    assert not any(
        "slow-timeout" in require_mapping(override, "nextest override")
        for override in overrides
    ), "the default profile must not inherit the Kani compile allowance"


def _extended_allowances(
    profile: dict[str, object], label: str
) -> list[tuple[object, object]]:
    """Return each override's filter and slow-timeout, in declaration order.

    A dictionary keyed by filter would hide a duplicate: Nextest applies the
    first matching override, so an earlier narrower allowance followed by the
    expected wider one would pass a mapping comparison while terminating the
    test early. Keeping every record in order makes a duplicate a failure.

    Returns
    -------
    list[tuple[object, object]]
        Every override that sets a slow-timeout, as a filter and its allowance.
    """
    allowances: list[tuple[object, object]] = []
    overrides = require_list(profile.get("overrides", []), f"{label} overrides")
    for override in overrides:
        table = require_mapping(override, "nextest override")
        if "slow-timeout" in table:
            allowances.append((table["filter"], table["slow-timeout"]))
    return allowances


def _assert_kani_profile(profile: dict[str, object]) -> None:
    """Assert the Kani profile's whole-run and per-test budgets."""
    whole_run = profile["global-timeout"]
    assert whole_run == "42m", f"the Kani whole-run budget changed: {whole_run}"
    timeout = profile["slow-timeout"]
    assert timeout == {"period": "60s", "terminate-after": 5}, (
        f"the Kani profile's base slow-timeout changed: {timeout}"
    )
    expected = [
        (
            "test(/^prewarm::prewarm_kani_mutation_target($|::)/)",
            {"period": "60s", "terminate-after": 15},
        ),
        (
            (
                "test(/^negative::"
                "compile_kani_tree_rejects_trees_that_do_not_compile($|::)/)"
            ),
            {"period": "60s", "terminate-after": 15},
        ),
        (
            (
                "test(/^compile_guard::"
                "every_patched_tree_compiles_under_denied_warnings($|::)/)"
            ),
            {"period": "60s", "terminate-after": 40},
        ),
    ]
    assert _extended_allowances(profile, "Kani") == expected, (
        "only the Kani prewarm, its negative control, and the patch sweep may "
        "carry extended allowances"
    )


def _assert_mutation_selection_profile(profile: dict[str, object]) -> None:
    """Assert the wider check's dedicated profile and its one allowance."""
    assert profile["inherits"] == "default", (
        "the mutation-selection profile must inherit the default profile, got "
        f"{profile['inherits']!r}"
    )
    assert "global-timeout" not in profile, (
        "the mutation-selection profile is not a whole-run lane"
    )
    timeout = profile["slow-timeout"]
    assert timeout == {"period": "60s", "terminate-after": 5}, (
        f"the mutation-selection profile's base slow-timeout changed: {timeout}"
    )
    expected = [
        (
            "test(/^the_wider_exclusion_guarantee_holds($|::)/)",
            {"period": "60s", "terminate-after": 16},
        )
    ]
    assert _extended_allowances(profile, "mutation-selection") == expected, (
        "only the wider exclusion probe may carry an extended allowance"
    )
