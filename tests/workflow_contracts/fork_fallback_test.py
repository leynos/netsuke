"""The fork arm on the lanes that serve pull requests, and its absence elsewhere.

A pull request from a fork cannot obtain a Ubicloud runner. Without the arm the
lane never starts, and the branch ruleset waits on a required check that will
not report, which presents as a stuck pull request rather than as a placement
fault.

These read the checked-in workflows. The reading itself is exercised here too,
because this repository declares only correct workflows: parametrised over them
a reader that returned nothing would agree with the tree exactly as well as one
that read correctly.

Run via ``make test-workflow-contracts``.
"""

import pytest
from fork_fallback import (
    FORK_FALLBACK_RUNNER,
    HOSTED_GUARD,
    PUSH_HOSTED_GUARD,
    TOGGLE_TERM,
    Placement,
    fork_fallback_offences,
    owned_runner,
    read_placement,
)
from runner_placement_test import DIRECT_RUNNER_SOURCES, WORKFLOW_DIR
from workflow_loading import load_workflow, workflow_job

#: A declaration of the deployed shape, over an arbitrary owned label.
DEPLOYED = (
    f"${{{{ {HOSTED_GUARD} && '{FORK_FALLBACK_RUNNER}' "
    "|| 'ubicloud-standard-2-ubuntu-2404' }}"
)


def _checked_in_declarations() -> dict[str, object]:
    """Return each directly placed job's `runs-on` exactly as written.

    Typed as `object` rather than `str`: a job may declare a label sequence, a
    mapping, or nothing at all, and narrowing here would put the reader's
    fail-closed cases out of reach of the contract that uses them.

    Returns
    -------
    dict[str, object]
        Assignment key to the parsed ``runs-on`` value, unnormalised.
    """
    return {
        key: workflow_job(load_workflow(WORKFLOW_DIR / workflow), job).get("runs-on")
        for key, workflow, job in DIRECT_RUNNER_SOURCES
    }


def test_every_lane_declares_the_arm_it_should_and_no_other() -> None:
    """Both directions, over every directly placed job in the estate.

    A pull-request lane missing the arm is the fault this exists to prevent. A
    lane no fork reaches carrying one is the fault that follows from fixing the
    first by imitation, so it is an offence too.
    """
    offences = fork_fallback_offences(_checked_in_declarations())
    assert not offences, (
        f"these lanes declare the wrong placement: {offences}; a lane serving "
        f"pull requests must branch on {HOSTED_GUARD} to {FORK_FALLBACK_RUNNER}, "
        f"and every other lane must name its runner outright"
    )


def test_no_runs_on_declaration_carries_a_line_break() -> None:
    """A folded scalar can keep its break, and GitHub evaluates it anyway.

    A continuation indented deeper than its `runs-on:` key is a more-indented
    line inside a folded block, so YAML keeps the newline rather than folding
    it to a space, and the expression arrives with a break inside it. The lane
    still runs, so a green run is not evidence that the declaration is well
    formed. This is the only place that reads it.
    """
    broken = [
        key
        for key, declaration in _checked_in_declarations().items()
        if isinstance(declaration, str) and "\n" in declaration
    ]
    assert not broken, (
        f"a runs-on must parse to one line: {broken}; keep a folded scalar's "
        f"continuation at the same indent as its first line"
    )


@pytest.mark.parametrize(
    ("declaration", "expected"),
    [
        pytest.param(
            DEPLOYED,
            Placement(
                HOSTED_GUARD, FORK_FALLBACK_RUNNER, "ubicloud-standard-2-ubuntu-2404"
            ),
            id="the-deployed-shape",
        ),
        pytest.param(
            f"${{{{ ({TOGGLE_TERM} || {HOSTED_GUARD[1:]} && 'x' || 'y' }}}}",
            Placement(HOSTED_GUARD, "x", "y"),
            id="the-toggle-ahead-of-the-hosted-guard",
        ),
        pytest.param(
            f"${{{{ ({TOGGLE_TERM} || {PUSH_HOSTED_GUARD[1:]} && 'x' || 'y' }}}}",
            Placement(PUSH_HOSTED_GUARD, "x", "y"),
            id="the-toggle-ahead-of-the-push-guard",
        ),
        pytest.param(
            f"${{{{ {TOGGLE_TERM} && 'x' || 'y' }}}}",
            Placement(TOGGLE_TERM, "x", "y"),
            id="the-toggle-alone",
        ),
        pytest.param(
            f"${{{{ ({HOSTED_GUARD[1:-1]} || {TOGGLE_TERM}) && 'x' || 'y' }}}}",
            None,
            id="the-toggle-last-in-the-guard",
        ),
        pytest.param(
            "${{ (vars.UBICLOUD_RUNNERS == 'on' || "
            f"{HOSTED_GUARD[1:]} && 'x' || 'y' }}}}",
            None,
            id="the-toggle-compared-with-on",
        ),
        pytest.param(
            f"${{{{ ({TOGGLE_TERM} || a.b) && 'x' || 'y' }}}}",
            None,
            id="the-toggle-ahead-of-an-unknown-guard",
        ),
        pytest.param(
            "${{   a.b   &&   'x'   ||   'y'   }}",
            Placement("a.b", "x", "y"),
            id="generous-internal-spacing",
        ),
        pytest.param("ubuntu-latest", None, id="a-literal-label"),
        pytest.param("${{ matrix.os }}", None, id="a-matrix-reference"),
        pytest.param("${{ inputs.runner }}", None, id="a-caller-supplied-runner"),
        pytest.param("${{ a.b && 'x' }}", None, id="a-single-armed-expression"),
        pytest.param("${{ !a.b && 'x' || 'y' }}", None, id="a-negated-guard"),
        pytest.param("${{ a.b == 'c' && 'x' || 'y' }}", None, id="a-compared-guard"),
        pytest.param("${{ a.b && x || 'y' }}", None, id="an-unquoted-arm"),
        # An arm that is an expression rather than a literal. A reader that
        # searched for the first literal instead of matching the whole arm
        # would read this as `a` and report a placement that does not exist.
        pytest.param("${{ a.b && 'a' + 'c' || 'y' }}", None, id="a-concatenated-arm"),
        # GitHub escapes a quote inside a literal by doubling it. That is a
        # valid arm this reader deliberately does not read, because the value
        # it names is not a runner label, and refusing it is what keeps the
        # contract from reporting `it''s` as a runner.
        pytest.param(
            "${{ a.b && 'it''s' || 'y' }}", None, id="an-escaped-quote-inside-an-arm"
        ),
        pytest.param("${{ a.b\n&& 'x' || 'y' }}", None, id="a-line-break-inside-it"),
        pytest.param(["a", "b"], None, id="a-label-sequence"),
        pytest.param(None, None, id="no-declaration-at-all"),
    ],
)
def test_the_reader_accepts_one_shape_and_refuses_the_rest(
    declaration: object, expected: Placement | None
) -> None:
    """Anything but the prescribed spelling must read as no placement.

    The estate writes one spelling. A negated guard or a comparison says the
    same thing with the arms the other way round, and reading either as the
    prescribed form would let two spellings of one placement drift apart while
    both satisfied the contract.

    The line-break case is the one that matters most: it must read as no
    placement here, so the assertion written for it reports it rather than this
    reader quietly parsing through it.
    """
    assert read_placement(declaration) == expected, (
        f"{declaration!r} must read as {expected!r}; the estate writes one "
        f"spelling and anything else is refused where it is found"
    )


@pytest.mark.parametrize(
    ("declaration", "expected"),
    [
        pytest.param(DEPLOYED, "ubicloud-standard-2-ubuntu-2404", id="the-owned-arm"),
        pytest.param("windows-latest", "windows-latest", id="a-literal-label"),
        pytest.param(
            "${{ inputs.runner }}",
            "${{ inputs.runner }}",
            id="a-caller-supplied-runner-is-left-alone",
        ),
    ],
)
def test_the_owned_arm_is_what_every_sizing_rule_reads(
    declaration: object, expected: str
) -> None:
    """The vCPU table and the assignment table both ask this question.

    A fork's run is a GitHub-hosted fallback whose shape those rules
    deliberately do not govern, so normalising here keeps one reading of the
    declaration rather than one per caller. A value that is not a placement
    must pass through untouched, or every literal lane would be renamed.
    """
    assert owned_runner(declaration) == expected, (
        f"{declaration!r} must normalise to {expected!r}; every sizing rule "
        f"reads this, and a value that is not a placement passes through"
    )


def test_a_lane_no_fork_reaches_may_carry_the_toggle_alone() -> None:
    """A toggle-only lane is not an offence outside the fork-fallback keys.

    The toggle is the one placement expression allowed on a lane with no fork
    arm; any other guard there is a branch nothing takes, so it still offends.
    """
    toggle_alone = f"${{{{ {TOGGLE_TERM} && 'ubuntu-latest' || 'ubicloud-x' }}}}"
    other = "${{ a.b && 'ubuntu-latest' || 'ubicloud-x' }}"
    assert not fork_fallback_offences({"coverage-pr-submit.job": toggle_alone}), (
        "a lane with no fork arm may branch on the toggle alone"
    )
    assert fork_fallback_offences({"coverage-pr-submit.job": other}) == [
        "coverage-pr-submit.job"
    ], "any other guard on a lane no fork reaches is an offence"


def test_a_fork_lane_with_the_toggle_ahead_of_its_guard_is_well_formed() -> None:
    """Reading through the toggle must leave the fork and Dependabot terms judged.

    The toggled declaration passes where the guard is the exact hosted one, and
    still offends when the fork term is replaced, so the toggle cannot launder
    a wrong guard.
    """
    right = f"${{{{ ({TOGGLE_TERM} || {HOSTED_GUARD[1:]} && 'ubuntu-latest' || 'u' }}}}"
    wrong = f"${{{{ ({TOGGLE_TERM} || a.b) && 'ubuntu-latest' || 'u' }}}}"
    assert read_placement(right) == Placement(HOSTED_GUARD, "ubuntu-latest", "u"), (
        "the exact hosted guard behind the toggle must still be read"
    )
    assert read_placement(wrong) is None, "the toggle must not launder a wrong guard"


def test_a_malformed_toggled_guard_on_a_fork_lane_is_an_offence() -> None:
    """The offence rule must reject a toggle that precedes a wrong guard.

    `ci.build-test` is a fork lane: it needs the exact hosted guard. A toggle
    ahead of an unknown guard, or ahead of nothing, must not satisfy it.
    """
    good = (
        f"${{{{ ({TOGGLE_TERM} || {HOSTED_GUARD[1:]} "
        f"&& '{FORK_FALLBACK_RUNNER}' || 'ubicloud-standard-2' }}}}"
    )
    wrong = f"${{{{ ({TOGGLE_TERM} || a.b) && 'ubuntu-latest' || 'u' }}}}"
    alone = f"${{{{ {TOGGLE_TERM} && 'ubuntu-latest' || 'u' }}}}"
    assert fork_fallback_offences({"ci.build-test": wrong}) == ["ci.build-test"], (
        "a toggle ahead of an unknown guard must offend"
    )
    assert fork_fallback_offences({"ci.build-test": alone}) == ["ci.build-test"], (
        "the toggle alone lacks the fork and Dependabot terms and must offend"
    )
    assert not fork_fallback_offences({"ci.build-test": good}), (
        "the toggle ahead of the exact hosted guard must not offend"
    )
