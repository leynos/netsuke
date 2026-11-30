"""Exercise the expected-run-head policy over generated inputs.

The decision is a matrix of event, enforcement mode, candidate revision, and
head shape, and the head shape is an open input space. A parametrized table
names the interesting rows; these properties sweep the rest and compare the
verdict with the documented rule rather than restating the implementation.

The properties use ``deadline=None`` because the rule is pure and fast, and a
wall-clock deadline would make the gate sensitive to host load rather than to
the policy.
"""

import re
import string

from _release_admission import run_head
from hypothesis import given, settings
from hypothesis import strategies as st

#: The one accepted head shape, spelled independently of the implementation.
HEAD_SHAPE = re.compile(r"[0-9a-f]{40}")

#: A full lowercase object ID, and a candidate revision of the same shape.
FULL_OBJECT_ID = st.text(alphabet="0123456789abcdef", min_size=40, max_size=40)

EVENTS = st.sampled_from((
    "pull_request",
    "pull_request_target",
    "push",
    "",
    "PULL_REQUEST",
))
ENFORCEMENTS = st.sampled_from(("true", "false", "", "TRUE", " false "))

#: A 40-character value guaranteed to contain an upper-case hex letter.
_UPPER_CASE_HEADS = st.builds(
    lambda head, position: f"{head[:position]}A{head[position + 1 :]}",
    st.text(alphabet=string.digits, min_size=40, max_size=40),
    st.integers(min_value=0, max_value=39),
)

#: Values that cannot be the workflow's ``head.sha`` interpolation.
MALFORMED_HEADS = st.one_of(
    _UPPER_CASE_HEADS,
    st.text(alphabet="0123456789abcdef", min_size=0, max_size=39),
    st.text(alphabet="0123456789abcdef", min_size=41, max_size=80),
    st.builds(lambda head: f" {head}", FULL_OBJECT_ID),
    st.builds(lambda head: f"{head}\n", FULL_OBJECT_ID),
)


@settings(max_examples=200, deadline=None)
@given(value=st.text(max_size=80))
def test_the_head_predicate_matches_the_documented_shape(value: str) -> None:
    """Only a full lowercase object ID is accepted as a pull request head."""
    assert run_head.is_pull_request_head(value) is (
        HEAD_SHAPE.fullmatch(value) is not None
    ), f"predicate disagreed with the documented shape for {value!r}"


@settings(max_examples=300, deadline=None)
@given(
    event=EVENTS,
    enforcement=ENFORCEMENTS,
    revision=FULL_OBJECT_ID,
    head=st.one_of(st.just(""), FULL_OBJECT_ID, MALFORMED_HEADS),
)
def test_the_expected_head_rule_holds(
    event: str, enforcement: str, revision: str, head: str
) -> None:
    """The selector follows the documented rule for every generated input."""
    expected = run_head.expected_run_head(
        event_name=event,
        enforcement=enforcement,
        revision=revision,
        pull_request_head=head,
    )
    is_valid = HEAD_SHAPE.fullmatch(head) is not None
    if head and not is_valid:
        assert expected is None, (
            "a nonempty malformed head must be refused on every run, got "
            f"{expected!r} for {head!r}"
        )
    elif event == "pull_request" and enforcement == "false":
        assert expected == (head if is_valid else None), (
            "a non-enforcing pull request must expect its own head, got "
            f"{expected!r} for {head!r}"
        )
    else:
        assert expected == revision, (
            "every other run must expect the candidate revision, got "
            f"{expected!r} for event {event!r} and enforcement {enforcement!r}"
        )


@settings(max_examples=100, deadline=None)
@given(head=MALFORMED_HEADS)
def test_a_malformed_head_is_never_a_head(head: str) -> None:
    """The malformed generator really produces values outside the shape."""
    assert not run_head.is_pull_request_head(head), (
        f"the malformed-head strategy produced an accepted value: {head!r}"
    )
