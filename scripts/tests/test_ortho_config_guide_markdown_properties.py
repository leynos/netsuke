"""Property tests for the guide Markdown masking helpers.

The rewriter captures offsets into a line and replaces destinations by
position, so masking must never change a line's length or the line count.
The properties also pin idempotence for comment masking and the guarantee
that link-like text inside a comment is never reported as a destination.
"""

import hypothesis
import pytest
from hypothesis import strategies as st
from ortho_config_guide_code_span_masking import mask_comments_lines
from ortho_config_guide_code_spans import mask_code_spans
from ortho_config_guide_markdown_test_support import link_targets

LINE_CHARACTERS = st.sampled_from("abc `~<>[]()-_#*")
LINES = st.lists(st.text(alphabet=LINE_CHARACTERS, max_size=24), max_size=8)
TARGETS = st.from_regex(r"[a-z][a-z0-9/.-]*", fullmatch=True)


@hypothesis.given(LINES)
def test_comment_masking_preserves_line_lengths(lines: list[str]) -> None:
    """Masking a comment never moves a captured destination offset."""
    masked = mask_comments_lines(lines)
    assert len(masked) == len(lines), "comment masking changed the line count"
    assert [len(line) for line in masked] == [len(line) for line in lines], (
        "comment masking changed a line length"
    )


@hypothesis.given(LINES)
def test_comment_masking_is_idempotent(lines: list[str]) -> None:
    """Masking an already masked document changes nothing further."""
    once = mask_comments_lines(lines)
    assert mask_comments_lines(once) == once, "comment masking was not idempotent"


@hypothesis.given(LINES)
def test_code_span_masking_preserves_line_lengths(lines: list[str]) -> None:
    """Code-span masking keeps every captured offset valid."""
    masked = mask_code_spans(lines)
    assert [len(line) for line in masked] == [len(line) for line in lines], (
        "code-span masking changed a line length"
    )


@hypothesis.given(TARGETS)
def test_link_inside_a_comment_is_not_a_destination(target: str) -> None:
    """A link-like destination between comment delimiters is never scanned."""
    text = f"<!--\n[x]({target})\n-->\n"
    assert link_targets(text) == [], "a link inside a comment was reported"


@pytest.mark.parametrize(
    "text",
    [
        "```\n[dev](developers-guide.md)\n```\n",
        "\n    [dev](developers-guide.md)\n",
    ],
)
def test_fenced_and_indented_links_are_not_destinations(text: str) -> None:
    """Code hides a link whether it is fenced or indented."""
    assert link_targets(text) == [], "a link inside code was reported"
