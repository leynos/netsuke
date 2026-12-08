"""Unit and property coverage for the timeout readings.

The ordering contract compares four numbers, and its assertions over the
repository's own files are satisfied by several plausibly wrong readings:
every `terminate-after` here is 5, 15, or 40 and every period is 60 s, so a
reading that confused the two would still order the tiers correctly. The
tests below drive the readings with synthetic configurations and
synthetic workflows instead, where a wrong reading has nowhere to hide.

Error paths are covered as well. A reading that guessed at a malformed
configuration would put the ordering assertions against a budget nextest
never applies, and they would pass.
"""

import fractions
import typing as typ

import pytest
from hypothesis import given
from hypothesis import strategies as st
from nextest_budgets import (
    global_timeout,
    grace_period,
    largest_test_allowance,
    termination_allowance,
)
from nextest_durations import (
    NextestConfigurationError,
    UnboundedTestError,
)
from timeout_budgets import (
    NEXTEST_CONFIG,
    NEXTEST_DEFAULT_GRACE_PERIOD_SECONDS,
    TERMINATION_SAFETY_MARGIN_SECONDS,
)

#: The units nextest accepts, with their length in seconds.
UNITS: typ.Final[dict[str, fractions.Fraction]] = {
    "ms": fractions.Fraction(1, 1_000),
    "s": fractions.Fraction(1),
    "m": fractions.Fraction(60),
    "h": fractions.Fraction(3_600),
}

COVERAGE_STEP: typ.Final[str] = (
    "leynos/shared-actions/.github/actions/generate-coverage@abc123"
)

whole_numbers = st.integers(min_value=1, max_value=10_000)
units = st.sampled_from(sorted(UNITS))
multipliers = st.integers(min_value=1, max_value=20)


def document(*tables: str, profile: str = "default") -> str:
    """Return a nextest document declaring those slow-timeouts.

    The reading parses the file, so a configuration it is driven with
    has to be shaped the way nextest reads one: the first table is the
    profile's own and the rest are its overrides. A bare key at the root
    of the document is not configuration to nextest and is not read as
    any here either.

    Parameters
    ----------
    *tables : str
        The ``slow-timeout`` assignments, profile's own first.
    profile : str
        The profile to declare them under.

    Returns
    -------
    str
        A configuration document.
    """
    lines = [f"[profile.{profile}]"]
    if tables:
        lines.append(tables[0])
    for override in tables[1:]:
        lines += ["", f"[[profile.{profile}.overrides]]", override]
    return "\n".join(lines) + "\n"


def test_the_repository_s_own_per_test_budgets_are_the_documented_ones() -> None:
    """Keep every nextest profile at its documented per-test limit.

    The long mutation compile allowance is confined to the profile that runs
    the dedicated Kani gate, and the wider exclusion probe's longer allowance
    to the profile that runs the dedicated mutation-selection target; neither
    enlarges local or coverage suites.
    """
    configured = NEXTEST_CONFIG.read_text(encoding="utf-8")
    ordinary_budget = largest_test_allowance(configured, profile="default")
    assert ordinary_budget == pytest.approx(300.0), (
        f"the default profile's per-test budget changed: {ordinary_budget}"
    )
    coverage_budget = largest_test_allowance(configured, profile="ci")
    assert coverage_budget == pytest.approx(300.0), (
        f"the CI coverage per-test budget changed: {coverage_budget}"
    )
    kani_budget = largest_test_allowance(configured, profile="kani")
    assert kani_budget == pytest.approx(2400.0), (
        f"the Kani mutation per-test budget changed: {kani_budget}"
    )
    mutation_selection_budget = largest_test_allowance(
        configured, profile="mutation-selection"
    )
    assert mutation_selection_budget == pytest.approx(960.0), (
        "the wider exclusion probe's per-test budget changed: "
        f"{mutation_selection_budget}"
    )

    base_only = document('slow-timeout = { period = "60s", terminate-after = 5 }')
    assert largest_test_allowance(base_only) == pytest.approx(300.0), (
        "five warning periods of sixty seconds is a 300s budget"
    )


@given(
    budgets=st.lists(
        st.tuples(whole_numbers, units, multipliers), min_size=1, max_size=8
    )
)
def test_the_largest_budget_is_the_largest_product(
    budgets: list[tuple[int, str, int]],
) -> None:
    """Every `slow-timeout` counts, and each counts as a product.

    A reading that took the first entry, or the largest period without
    its multiplier, agrees with the handwritten cases whenever they
    coincide. Over generated configurations they stop coinciding.
    """
    config = document(
        *(
            f'slow-timeout = {{ period = "{value}{unit}", terminate-after = {times} }}'
            for value, unit, times in budgets
        )
    )
    expected = max(value * UNITS[unit] * times for value, unit, times in budgets)
    # Exact, not approximate: every term here is exact, and a tolerance
    # would accept a reading that had lost a millisecond's thousandth
    # to a float on the way through.
    assert largest_test_allowance(config) == expected, (
        "the largest budget is the largest period times its own multiplier"
    )


@pytest.mark.parametrize(
    "table",
    [
        pytest.param('slow-timeout = "90s"', id="a-bare-duration"),
        pytest.param(
            'slow-timeout = { period = "90s" }', id="a-table-without-terminate-after"
        ),
        pytest.param(
            'slow-timeout = { period = "90s", grace-period = "5s" }',
            id="a-table-with-only-a-grace-period",
        ),
    ],
)
def test_a_slow_timeout_that_never_terminates_is_refused(table: str) -> None:
    """`terminate-after` is optional, and without it nothing is bounded.

    nextest marks the test slow, warns once per period, and lets it run
    on. Reading such a configuration as a period-long budget would put a
    number on the tier that is missing, and every comparison above it
    would then pass against a tier that does not exist. Every table in
    this repository's own configuration sets it explicitly, so nothing
    here relies on the looser reading.
    """
    with pytest.raises(UnboundedTestError, match=r"terminate-after"):
        largest_test_allowance(document(table))


def test_a_grace_period_is_not_read_as_a_per_test_budget() -> None:
    """The two keys sit in the same inline table.

    A matcher reading `period` as a substring would take a grace period
    for a per-test budget whenever the former were the larger.
    """
    config = document(
        'slow-timeout = { period = "30s", terminate-after = 1, grace-period = "30m" }'
    )
    assert largest_test_allowance(config) == pytest.approx(30.0), (
        "the per-test reading took a grace period for a slow-timeout"
    )


@pytest.mark.parametrize(
    "config",
    [
        "",
        "[profile.default]\nfail-fast = false\n",
        'slow-timeout = { period = "30s", terminate-after = 1 }\n',
        '# slow-timeout = { period = "30s", terminate-after = 1 }\n',
    ],
    ids=[
        "empty",
        "no-slow-timeout",
        "outside-any-profile",
        "commented-out",
    ],
)
def test_a_configuration_with_no_readable_budget_is_refused(config: str) -> None:
    """Returning zero would make every whole-run budget look comfortable.

    The last two cases are what parsing buys. A key at the root of the
    document is not in any profile, and a commented-out one is not
    configuration at all; a text match counted both.
    """
    with pytest.raises(NextestConfigurationError):
        largest_test_allowance(config)


@pytest.mark.parametrize(
    ("config", "expected"),
    [
        pytest.param("", None, id="absent"),
        pytest.param('global-timeout = "45m"', None, id="outside-any-profile"),
        pytest.param(
            '[profile.ci]\nglobal-timeout = "600s"\n',
            600.0,
            id="in-the-profile-ci-selects",
        ),
        pytest.param(
            '[profile.default]\nglobal-timeout = "600s"\n',
            None,
            id="in-another-profile",
        ),
        pytest.param(
            '[profile.ci]\n# global-timeout = "45m"\n',
            None,
            id="commented-out-is-not-set",
        ),
    ],
)
def test_the_whole_run_budget_is_read_or_reported_absent(
    config: str, expected: float | None
) -> None:
    """Tier two is absent here, so both branches need proving.

    The contract skips its ordering assertion when the budget is absent.
    If the reading returned a number for a commented-out line, that skip
    would turn into a comparison against a budget nextest never applies.
    """
    result = global_timeout(config)
    if expected is None:
        assert result is None, f"{config!r} sets no global-timeout"
    else:
        assert result == pytest.approx(expected), f"{config!r} sets {expected}s"


@given(periods=st.lists(st.tuples(whole_numbers, units), min_size=1, max_size=6))
def test_the_termination_allowance_tracks_the_largest_grace_period(
    periods: list[tuple[int, str]],
) -> None:
    """The allowance is the largest grace period plus the fixed margin."""
    config = document(
        *(
            f'slow-timeout = {{ period = "1s", terminate-after = 1, '
            f'grace-period = "{value}{unit}" }}'
            for value, unit in periods
        )
    )
    largest = max(value * UNITS[unit] for value, unit in periods)
    assert grace_period(config) == largest, (
        "the largest configured grace period governs"
    )
    assert (
        termination_allowance(config) == largest + TERMINATION_SAFETY_MARGIN_SECONDS
    ), "the allowance is the grace period plus the margin, not the larger"


@given(
    periods=st.lists(st.tuples(whole_numbers, units), min_size=1, max_size=6),
    profile=st.sampled_from(["default", "ci"]),
)
def test_an_unconfigured_grace_period_falls_back_to_nextest_s_default(
    periods: list[tuple[int, str]], profile: str
) -> None:
    """Assuming zero would understate what nextest needs to stop a run."""
    config = document(
        *(
            f'slow-timeout = {{ period = "{value}{unit}", terminate-after = 1 }}'
            for value, unit in periods
        ),
        profile=profile,
    )
    assert grace_period(config) == NEXTEST_DEFAULT_GRACE_PERIOD_SECONDS, (
        "an absent grace period must fall back to nextest's default"
    )


@pytest.mark.parametrize(
    "multiplier",
    [
        pytest.param("0", id="zero"),
        pytest.param("-1", id="negative"),
        pytest.param("1.5", id="fractional"),
        pytest.param('"1"', id="a-quoted-number"),
        pytest.param("true", id="a-boolean"),
    ],
)
def test_a_terminate_after_nextest_refuses_is_refused(multiplier: str) -> None:
    """Nextest types it as a non-zero positive integer.

    Zero is the dangerous one: read as a number it makes the per-test
    allowance vanish, so every comparison above it passes against a
    budget of nothing. A boolean is the subtle one, because `True` is an
    `int` in Python and would otherwise read as a multiplier of one.
    """
    config = document(
        f'slow-timeout = {{ period = "60s", terminate-after = {multiplier} }}'
    )
    with pytest.raises(NextestConfigurationError, match=r"terminate-after"):
        largest_test_allowance(config)


def test_a_global_timeout_that_is_not_a_duration_is_refused() -> None:
    """The option is a duration string, so a bare number is invalid.

    Reading it as absent would skip the whole-run ordering assertion
    entirely, which is worse than reporting the wrong budget: the tier
    would look unset while the file plainly tries to set it.
    """
    with pytest.raises(NextestConfigurationError, match=r"global-timeout"):
        global_timeout("[profile.ci]\nglobal-timeout = 600\n")
