"""Sweep the context-reference scanners over generated spellings.

GitHub accepts several spellings of one context path, and the write-authority
and placement contracts depend on recognising all of them. A parametrized table
names the shapes; these properties add generated casing and interpolation so a
scanner that only handled the table's exact text is caught.

Two vocabularies are exercised separately. ``expression_carries_payload_read``
asks whether an expression reaches the pull request payload; that is the
narrower question the placement contract asks. ``reads_event_payload`` asks
whether a write guard reaches *any* event-payload property, because such a
guard must be authorized by the gate's outputs rather than by event data.
"""

from context_references import (
    expression_carries_payload_read,
    reads_event_payload,
)
from hypothesis import given, settings
from hypothesis import strategies as st

#: Expressions that reach the pull request payload.
PAYLOAD_SPELLINGS = (
    "github.event.pull_request.head.sha",
    "github['event']['pull_request'].head.sha",
    "github.event['pull_request'] ['head'] ['sha']",
    "github.event.PULL_REQUEST.head.sha",
    "github.event.pull_request.head[format('{0}', 'sha')]",
    "github.event.*.head.sha",
    "github.*.pull_request.head.sha",
    "fromJSON(github.event).pull_request.head.sha",
    "github['a''b'] == '' && github.event.pull_request.head.sha != ''",
    "contains(toJSON(github.event), 'release')",
)

#: Expressions that read no event payload at all.
PAYLOAD_FREE_REFERENCES = (
    "github.event_name == 'pull_request'",
    "github.sha == 'abc'",
    "steps.pull_request.outputs.ready",
    "matrix.github.event.pull_request.head.sha",
    "gh pr view --json headRefOid",
)

#: References that read an event property but not the pull request payload.
EVENT_PAYLOAD_ONLY = (
    "github.event.action == 'opened'",
    "github.event.action > steps.pull_request.outputs.head",
)

#: A scanner input: the expression as written, or one ``${{ }}`` wrapper.
_WRAPPERS = ("{}", "${{{{ {} }}}}")


@st.composite
def _as_expression(draw: st.DrawFn, spellings: st.SearchStrategy[str]) -> str:
    """Draw one spelling with generated casing and an optional wrapper.

    Returns
    -------
    str
        The spelling as an Actions expression.
    """
    spelling = draw(spellings)
    flaps = draw(
        st.lists(st.booleans(), min_size=len(spelling), max_size=len(spelling))
    )
    cased = "".join(
        character.upper() if flap and character.isalpha() else character
        for character, flap in zip(spelling, flaps, strict=True)
    )
    return draw(st.sampled_from(_WRAPPERS)).format(cased)


@settings(max_examples=200, deadline=None)
@given(written=_as_expression(st.sampled_from(PAYLOAD_SPELLINGS)))
def test_every_payload_spelling_is_detected(written: str) -> None:
    """Every generated spelling of the payload read is refused."""
    assert reads_event_payload(written), (
        f"the event-payload reader missed a payload spelling: {written!r}"
    )
    assert expression_carries_payload_read(written), (
        f"the expression reader missed a payload spelling: {written!r}"
    )


@settings(max_examples=100, deadline=None)
@given(written=_as_expression(st.sampled_from(PAYLOAD_FREE_REFERENCES)))
def test_payload_free_references_are_not_refused(written: str) -> None:
    """An ordinary reference is not reported as either kind of payload read."""
    assert not expression_carries_payload_read(written), (
        f"the expression reader refused an unrelated reference: {written!r}"
    )
    assert not reads_event_payload(written), (
        f"the event-payload reader refused an unrelated reference: {written!r}"
    )


@settings(max_examples=100, deadline=None)
@given(written=_as_expression(st.sampled_from(EVENT_PAYLOAD_ONLY)))
def test_an_event_read_is_not_a_pull_request_payload_read(written: str) -> None:
    """The guard rule and the placement rule answer different questions."""
    assert reads_event_payload(written), (
        f"the guard rule missed an event-payload read: {written!r}"
    )
    assert not expression_carries_payload_read(written), (
        "the placement rule refused an event read that names no pull request: "
        f"{written!r}"
    )
