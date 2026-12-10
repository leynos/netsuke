"""Test code spans across line endings and Markdown block boundaries.

A span may cross line endings within one block, but it must not pair across a
heading, list item, block quote, thematic break, setext underline, HTML block,
or a boundary nested inside a container. The tables cover known and unknown
destinations so a masked link is caught both as a missed rewrite and as a
missed diagnostic.
"""

import pathlib

import pytest
from ortho_config_guide_links import rewrite_links
from ortho_config_guide_manifest import load_manifest
from ortho_config_guide_model import GuideError

REPO_ROOT = pathlib.Path(__file__).resolve().parents[2]

UNCHANGED_CASES: tuple[tuple[str, str], ...] = (
    (
        "multiline-known",
        "Example `code begins\n[dev](developers-guide.md)\ncode ends` after.\n",
    ),
    (
        "multiline-unknown",
        "Example `code begins\n[x](mystery.md)\ncode ends` after.\n",
    ),
    (
        "non-interrupting-marker",
        "Unclosed `literal\n2. [dev](developers-guide.md) `literal\n",
    ),
    (
        "quote-wrapped",
        "> code begins `literal\n> [dev](developers-guide.md)\n> code ends` after.\n",
    ),
    (
        "list-wrapped",
        "- code begins `literal\n  [dev](developers-guide.md)\n  code ends` after.\n",
    ),
    (
        "lazy-quote-known",
        "> Example `code begins\n[dev](developers-guide.md)\ncode ends` after.\n",
    ),
    (
        "lazy-quote-unknown",
        "> Example `code begins\n[x](mystery.md)\ncode ends` after.\n",
    ),
    (
        "partial-lazy-known",
        "> > Example `code begins\n> [dev](developers-guide.md)\n> code ends` after.\n",
    ),
    (
        "partial-lazy-unknown",
        "> > Example `code begins\n> [x](mystery.md)\n> code ends` after.\n",
    ),
    ("quoted-fence-known", "> ~~~\n> [dev](developers-guide.md)\n> ~~~\n"),
    ("quoted-fence-unknown", "> ~~~\n> [x](mystery.md)\n> ~~~\n"),
    (
        "nested-quoted-fence",
        "> > ~~~\n> > [dev](developers-guide.md)\n> > ~~~\n",
    ),
    (
        "literal-marker-fence-known",
        "~~~\n> [dev](developers-guide.md)\n~~~\n",
    ),
    ("literal-marker-fence-unknown", "~~~\n> [x](mystery.md)\n~~~\n"),
    (
        "extra-marker-fence-known",
        "> ~~~\n> > [dev](developers-guide.md)\n> ~~~\n",
    ),
    ("extra-marker-fence-unknown", "> ~~~\n> > [x](mystery.md)\n> ~~~\n"),
    ("list-fence-known", "- ~~~\n  [dev](developers-guide.md)\n  ~~~\n"),
    ("list-fence-unknown", "- ~~~\n  [x](mystery.md)\n  ~~~\n"),
    (
        "quoted-list-fence",
        "> - ~~~\n>   [dev](developers-guide.md)\n>   ~~~\n",
    ),
    (
        "deferred-list-fence-known",
        "- item\n\n    ~~~\n    [dev](developers-guide.md)\n    ~~~\n",
    ),
    (
        "deferred-list-fence-unknown",
        "- item\n\n    ~~~\n    [x](mystery.md)\n    ~~~\n",
    ),
    (
        "outer-list-fence-known",
        "- outer\n  - inner\n    text\n\n  ~~~\n  [dev](developers-guide.md)\n  ~~~\n",
    ),
    (
        "outer-list-fence-unknown",
        "- outer\n  - inner\n    text\n\n  ~~~\n  [x](mystery.md)\n  ~~~\n",
    ),
    (
        "shallower-ordered-marker-known",
        "> - item\n2. prose\n>   ~~~\n>   code\n> [dev](developers-guide.md)\n> ~~~\n",
    ),
    (
        "shallower-ordered-marker-unknown",
        "> - item\n2. prose\n>   ~~~\n>   code\n> [x](mystery.md)\n> ~~~\n",
    ),
    (
        "space-only-blank-known",
        "> - item\n  \n  ~~~\n  code\n[dev](developers-guide.md)\n~~~\n",
    ),
    (
        "space-only-blank-unknown",
        "> - item\n  \n  ~~~\n  code\n[x](mystery.md)\n~~~\n",
    ),
    (
        "quoted-list-ended-known",
        "> - item\n\n  ~~~\n  code\n[dev](developers-guide.md)\n~~~\n",
    ),
    (
        "quoted-list-ended-unknown",
        "> - item\n\n  ~~~\n  code\n[x](mystery.md)\n~~~\n",
    ),
    (
        "outer-heading-nested-list-known",
        (
            "- outer\n  - middle\n    - inner\n    # heading\n\n      ~~~\n"
            "      code\n    [dev](developers-guide.md)\n      ~~~\n"
        ),
    ),
    (
        "outer-heading-nested-list-unknown",
        (
            "- outer\n  - middle\n    - inner\n    # heading\n\n      ~~~\n"
            "      code\n    [x](mystery.md)\n      ~~~\n"
        ),
    ),
    (
        "lazy-nested-list-fence-known",
        (
            "- outer\n  - inner\nlazy continuation\n\n    ~~~\n"
            "    [dev](developers-guide.md)\n    ~~~\n"
        ),
    ),
    (
        "lazy-nested-list-fence-unknown",
        (
            "- outer\n  - inner\nlazy continuation\n\n    ~~~\n"
            "    [x](mystery.md)\n    ~~~\n"
        ),
    ),
    (
        "left-two-items-fence-known",
        "- outer\n  - inner\n    text\n\n~~~\n[dev](developers-guide.md)\n~~~\n",
    ),
    (
        "left-two-items-fence-unknown",
        "- outer\n  - inner\n    text\n\n~~~\n[x](mystery.md)\n~~~\n",
    ),
    (
        "nested-list-fence-known",
        "- outer\n  - inner\n    ~~~\n    [dev](developers-guide.md)\n    ~~~\n",
    ),
    (
        "nested-list-fence-unknown",
        "- outer\n  - inner\n    ~~~\n    [x](mystery.md)\n    ~~~\n",
    ),
    (
        "nested-quote-fence-known",
        "> - outer\n>   > ~~~\n>   > [dev](developers-guide.md)\n>   > ~~~\n",
    ),
    (
        "nested-quote-fence-unknown",
        "> - outer\n>   > ~~~\n>   > [x](mystery.md)\n>   > ~~~\n",
    ),
)

REWRITTEN_CASES: tuple[tuple[str, str, int], ...] = (
    (
        "heading-start",
        "Unclosed `literal\n# [dev](developers-guide.md) `literal\n",
        1,
    ),
    (
        "quote-start",
        "Unclosed `literal\n> [dev](developers-guide.md) `literal\n",
        1,
    ),
    (
        "list-start",
        "Unclosed `literal\n- [dev](developers-guide.md) `literal\n",
        1,
    ),
    (
        "nested-heading",
        "> Unclosed `literal\n> # [dev](developers-guide.md) `literal\n",
        1,
    ),
    (
        "second-ordered-item",
        "1. Unclosed `literal\n2. [dev](developers-guide.md) `literal\n",
        1,
    ),
    (
        "fence-then-prose",
        "~~~\n> [x](mystery.md)\n~~~\n[dev](developers-guide.md)\n",
        3,
    ),
    (
        "extra-marker-fence-then-prose",
        "> ~~~\n> > [x](mystery.md)\n> ~~~\n[dev](developers-guide.md)\n",
        3,
    ),
    (
        "list-fence-then-prose",
        "- ~~~\n  [x](mystery.md)\n  ~~~\n[dev](developers-guide.md)\n",
        3,
    ),
    (
        "unclosed-list-fence-then-prose",
        "- item\n\n  ~~~\n  [x](mystery.md)\n[dev](developers-guide.md)\n",
        4,
    ),
    (
        "non-interrupting-marker-link",
        "paragraph\n2. ~~~\n   [dev](developers-guide.md)\n   ~~~\n",
        2,
    ),
    (
        "outer-list-fence-then-prose",
        (
            "- outer\n  - inner\n    text\n\n  ~~~\n  [x](mystery.md)\n"
            "  ~~~\n[dev](developers-guide.md)\n"
        ),
        7,
    ),
    (
        "unclosed-outer-fence-then-prose",
        (
            "- outer\n  - inner\n    text\n\n  ~~~\n  [x](mystery.md)\n"
            "[dev](developers-guide.md)\n"
        ),
        6,
    ),
    (
        "lazy-list-then-prose",
        (
            "> - item\nlazy continuation\n>\n>   ~~~\n>   code\n"
            "[dev](developers-guide.md)\n"
        ),
        5,
    ),
    (
        "nested-quote-fence-then-prose",
        (
            "> - outer\n>   > ~~~\n>   > [x](mystery.md)\n>   > ~~~\n"
            "> [dev](developers-guide.md)\n"
        ),
        4,
    ),
    (
        "lazy-nested-list-fence-then-outer-prose",
        (
            "- outer\n  - inner\nlazy continuation\n\n    ~~~\n"
            "    [x](mystery.md)\n    ~~~\n  [dev](developers-guide.md)\n"
        ),
        7,
    ),
    (
        "nested-list-fence-then-outer-prose",
        "- outer\n  - inner\n    ~~~\n    code\n  [dev](developers-guide.md)\n",
        4,
    ),
    (
        "quoted-outer-list-known",
        (
            "> - outer\n>   > quote\n>   >\n>   ~~~\n>   code\n"
            "> [dev](developers-guide.md)\n"
        ),
        5,
    ),
    (
        "nested-quote-outer-list-known",
        "- outer\n  > quote\n  >\n  ~~~\n  code\n[dev](developers-guide.md)\n",
        5,
    ),
    (
        "lazy-quoted-prose",
        (
            "> - item\nlazy continuation\n>\n>   ~~~\n>   code\n"
            "> [dev](developers-guide.md)\n"
        ),
        5,
    ),
    (
        "unquoted-line-ends-fence",
        "> ~~~\n[dev](developers-guide.md)\n",
        1,
    ),
    (
        "deeper-quote-marker",
        "> Unclosed `literal\n> > [dev](developers-guide.md) `literal\n",
        1,
    ),
)

UNKNOWN_CASES: tuple[tuple[str, str], ...] = (
    ("heading-start", "Unclosed `literal\n# [x](mystery.md) `literal\n"),
    ("quote-start", "Unclosed `literal\n> [x](mystery.md) `literal\n"),
    ("list-start", "Unclosed `literal\n- [x](mystery.md) `literal\n"),
    ("nested-heading", "> Unclosed `literal\n> # [x](mystery.md) `literal\n"),
    (
        "second-ordered-item",
        "1. Unclosed `literal\n2. [x](mystery.md) `literal\n",
    ),
    (
        "quoted-outer-list-unknown",
        "> - outer\n>   > quote\n>   >\n>   ~~~\n>   code\n> [x](mystery.md)\n",
    ),
    (
        "lazy-nested-list-outer-prose-unknown",
        (
            "- outer\n  - inner\nlazy continuation\n\n    ~~~\n"
            "    [x](mystery.md)\n    ~~~\n  [x](mystery.md)\n"
        ),
    ),
    (
        "nested-list-outer-prose-unknown",
        "- outer\n  - inner\n    ~~~\n    code\n  [x](mystery.md)\n",
    ),
    (
        "nested-quote-outer-list-unknown",
        "- outer\n  > quote\n  >\n  ~~~\n  code\n[x](mystery.md)\n",
    ),
    (
        "lazy-list",
        "> - item\nlazy continuation\n>\n>   ~~~\n>   code\n[x](mystery.md)\n",
    ),
)


def _rewrite(text: str) -> tuple[str, frozenset[int]]:
    """Rewrite ``text`` using the first manifest guide."""
    manifest = load_manifest(REPO_ROOT)
    return rewrite_links(text, manifest.guides[0], manifest)


def _assert_unchanged(text: str) -> None:
    """Assert the rewriter leaves ``text`` untouched."""
    rewritten, changed = _rewrite(text)
    assert rewritten == text, "the text was rewritten"
    assert not changed, "a line was marked as changed"


def _assert_rewritten(text: str, changed: int) -> None:
    """Assert the expected link is sent upstream and only ``changed`` changes."""
    rewritten, changes = _rewrite(text)
    assert "https://github.com/leynos/ortho-config/blob/" in rewritten, (
        "the expected link was not rewritten"
    )
    assert changes == {changed}, "the wrong lines changed"


@pytest.mark.parametrize(
    "text",
    [pytest.param(text, id=case) for case, text in UNCHANGED_CASES],
)
def test_fenced_text_is_unchanged(text: str) -> None:
    """Link-like text inside code stays untouched."""
    _assert_unchanged(text)


@pytest.mark.parametrize(
    ("text", "changed"),
    [pytest.param(text, changed, id=case) for case, text, changed in REWRITTEN_CASES],
)
def test_block_boundary_link_is_rewritten(text: str, changed: int) -> None:
    """A link outside code is sent to its immutable upstream destination."""
    _assert_rewritten(text, changed)


@pytest.mark.parametrize(
    "text",
    [pytest.param(text, id=case) for case, text in UNKNOWN_CASES],
)
def test_block_boundary_unknown_destination_is_diagnosed(text: str) -> None:
    """An unknown destination outside code is diagnosed."""
    with pytest.raises(GuideError, match=r"mystery\.md"):
        _rewrite(text)
