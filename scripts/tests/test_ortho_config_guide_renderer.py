"""Verify the guide scanner against markdown-it-py on committed guides.

The renderer is an independent CommonMark implementation. For each pristine
import and each generated copy, the destinations it renders as anchors must
equal the destinations the guide scanner returns, so a container bug cannot
hide in the duplicated scanner logic.
"""

import pathlib
import re

import pytest
from markdown_it import MarkdownIt
from ortho_config_guide_markdown_test_support import link_targets

REPO_ROOT = pathlib.Path(__file__).resolve().parents[2]
RENDERED_GUIDES: tuple[str, ...] = (
    "docs/ortho-config/users-guide.md",
    "docs/ortho-config/v0-9-0-migration-guide.md",
    "docs/ortho-config/v0-10-0-migration-guide.md",
    "docs/ortho-config/v0-11-0-migration-guide.md",
    "docs/ortho-config/v0-12-0-migration-guide.md",
    "docs/ortho-config-users-guide.md",
    "docs/ortho-config-v0-9-0-migration-guide.md",
    "docs/ortho-config-v0-10-0-migration-guide.md",
    "docs/ortho-config-v0-11-0-migration-guide.md",
    "docs/ortho-config-v0-12-0-migration-guide.md",
)
_HREF_PATTERN = re.compile(r'<a href="([^"]*)"')


def _rendered_targets(text: str) -> set[str]:
    """Return the destinations markdown-it-py renders as anchors."""
    return set(_HREF_PATTERN.findall(MarkdownIt("commonmark").render(text)))


@pytest.mark.parametrize("path", RENDERED_GUIDES)
def test_link_scanner_matches_a_rendered_guide(path: str) -> None:
    """The scanner matches an independent renderer on a committed guide."""
    text = (REPO_ROOT / path).read_text(encoding="utf-8")
    assert set(link_targets(text)) == _rendered_targets(text), (
        "the scanner diverged from markdown-it-py"
    )


# Outcomes calibrated with markdown-it-py 4.2.0 using its CommonMark preset on
# 2026-12-10. A destination is listed only when the renderer produced an anchor,
# never when the same text rendered as inline or fenced code.
CALIBRATED_CASES: tuple[tuple[str, str, tuple[str, ...]], ...] = (
    (
        "fence-info-backtick",
        "```a`b\n[dev](developers-guide.md)\n```\n",
        ("developers-guide.md",),
    ),
    (
        "indented-code",
        "\n    [x](mystery.md)\n",
        (),
    ),
    (
        "indented-paragraph-continuation",
        "paragraph\n    [dev](developers-guide.md)\n",
        ("developers-guide.md",),
    ),
    (
        "multiline-comment",
        "<!--\n[x](mystery.md)\n-->\n",
        (),
    ),
    (
        "angle-destination",
        "[dev](<developers-guide.md>)\n",
        ("developers-guide.md",),
    ),
    (
        "same-line-comment",
        "[dev](developers-guide.md) <!-- [x](mystery.md) -->\n",
        ("developers-guide.md",),
    ),
    (
        "quoted-indented-code",
        "paragraph\n>     [x](mystery.md)\n",
        (),
    ),
    (
        "fence-inside-comment",
        "<!--\n```\n[x](mystery.md)\n-->\n[dev](developers-guide.md)\n",
        ("developers-guide.md",),
    ),
    (
        "comment-opener-in-fence",
        "~~~\n<!--\n~~~\n[dev](developers-guide.md)\n",
        ("developers-guide.md",),
    ),
    (
        "comment-in-code-span",
        "`<!--`\n[dev](developers-guide.md)\n",
        ("developers-guide.md",),
    ),
    (
        "inline-comment-closer",
        "prefix <!--\n[x](mystery.md)\n--> [dev](developers-guide.md)\n",
        ("developers-guide.md",),
    ),
    (
        "block-comment-closer",
        "<!--\n[x](mystery.md)\n--> [dev](developers-guide.md)\n",
        (),
    ),
    (
        "quoted-inline-comment-closer",
        "> prefix <!--\n> [x](mystery.md)\n> --> [dev](developers-guide.md)\n",
        ("developers-guide.md",),
    ),
    (
        "list-padding-code",
        "-     [x](mystery.md)\n",
        (),
    ),
    (
        "list-padding-prose",
        "-    [dev](developers-guide.md)\n",
        ("developers-guide.md",),
    ),
    (
        "second-comment-on-closer",
        (
            "prefix <!--\n[x](mystery.md)\n"
            "--> <!-- [hidden](mystery.md) --> [dev](developers-guide.md)\n"
        ),
        ("developers-guide.md",),
    ),
    (
        "list-code-continuation",
        "-     first\n      [x](mystery.md)\n",
        (),
    ),
    (
        "list-code-then-prose",
        "-     first\n      [x](mystery.md)\n\nprose [dev](developers-guide.md)\n",
        ("developers-guide.md",),
    ),
    (
        "unclosed-block-comment",
        "<!--\n[x](mystery.md)\n",
        (),
    ),
    (
        "unclosed-inline-comment",
        "prefix <!--\n[dev](developers-guide.md)\n",
        ("developers-guide.md",),
    ),
    (
        "closed-inline-then-opener",
        "prefix <!-- first\n--> prefix <!-- [dev](developers-guide.md)\n",
        ("developers-guide.md",),
    ),
    (
        "later-escaped-opener",
        "prefix <!-- ok --> \\<!-- [dev](developers-guide.md) -->\n",
        ("developers-guide.md",),
    ),
    (
        "list-tab-fence",
        "- ~~~\n\t[x](mystery.md)\n\t~~~\n",
        (),
    ),
    (
        "code-span-opener-in-suffix",
        "prefix <!-- [x](mystery.md) --> `<!--`\n",
        (),
    ),
    (
        "second-inline-closer-later",
        "prefix <!-- first\n--> prefix <!-- [dev](developers-guide.md)\n-->\n",
        (),
    ),
    (
        "second-inline-closer-absent",
        "prefix <!-- first\n--> prefix <!-- [dev](developers-guide.md)\n",
        ("developers-guide.md",),
    ),
    (
        "unclosed-list-comment",
        "- <!--\n[dev](developers-guide.md)\n",
        ("developers-guide.md",),
    ),
    (
        "closer-after-blank",
        "prefix <!--\n\n[dev](developers-guide.md)\n-->\n",
        ("developers-guide.md",),
    ),
    (
        "ordered-leading-zero",
        "paragraph\n01. ~~~\n    [x](mystery.md)\n",
        (),
    ),
    (
        "closer-on-heading",
        "text <!-- open\n# [guide](developers-guide.md) -->\n",
        ("developers-guide.md",),
    ),
    (
        "quote-exit-new-comment",
        "> <!--\n<!--\n[x](mystery.md)\n-->\n",
        (),
    ),
    (
        "thematic-break-then-fence",
        "* * *\n  ~~~\n[x](mystery.md)\n",
        (),
    ),
    (
        "escaped-comment-opener",
        "prefix \\<!-- [dev](developers-guide.md) -->\n",
        ("developers-guide.md",),
    ),
    (
        "comment-then-blank",
        "<!--\n\n[x](mystery.md)\n-->\n",
        (),
    ),
    (
        "balanced-parenthesis-destination",
        "[guide](release(v2).md)\n",
        ("release(v2).md",),
    ),
    (
        "list-comment-exit",
        "- <!--\n[dev](developers-guide.md)\n",
        ("developers-guide.md",),
    ),
    (
        "list-comment-indented",
        "- <!--\n  [x](mystery.md)\n",
        (),
    ),
    (
        "indented-comment-opener",
        "    <!--\n[dev](developers-guide.md)\n",
        ("developers-guide.md",),
    ),
    (
        "quoted-list-comment",
        "> - <!--\n>   [x](mystery.md)\n",
        (),
    ),
    (
        "ordered-item-comment",
        "123. item\n     <!--\n     [dev](developers-guide.md)\n",
        (),
    ),
    (
        "quote-comment-exit",
        "> <!--\nprefix <!-- [dev](developers-guide.md)\n",
        ("developers-guide.md",),
    ),
    (
        "outer-heading-nested-list-known",
        (
            "- outer\n  - middle\n    - inner\n    # heading\n\n      ~~~\n"
            "      code\n    [dev](developers-guide.md)\n      ~~~\n"
        ),
        (),
    ),
    (
        "outer-heading-nested-list",
        (
            "- outer\n  - middle\n    - inner\n    # heading\n\n      ~~~\n"
            "      code\n    [x](mystery.md)\n      ~~~\n"
        ),
        (),
    ),
    (
        "lazy-nested-list-fence",
        (
            "- outer\n  - inner\nlazy continuation\n\n    ~~~\n"
            "    [x](mystery.md)\n    ~~~\n  [dev](developers-guide.md)\n"
        ),
        ("developers-guide.md",),
    ),
    (
        "left-two-items-fence",
        "- outer\n  - inner\n    text\n\n~~~\n[x](mystery.md)\n~~~\n",
        (),
    ),
    (
        "nested-list-fence",
        "- outer\n  - inner\n    ~~~\n    [dev](developers-guide.md)\n    ~~~\n",
        (),
    ),
    (
        "nested-list-fence-then-outer-prose",
        "- outer\n  - inner\n    ~~~\n    code\n  [dev](developers-guide.md)\n",
        ("developers-guide.md",),
    ),
    (
        "nested-quote-fence",
        (
            "> - outer\n>   > ~~~\n>   > [x](mystery.md)\n>   > ~~~\n"
            "> [dev](developers-guide.md)\n"
        ),
        ("developers-guide.md",),
    ),
    (
        "lazy-quoted-prose",
        (
            "> - item\nlazy continuation\n>\n>   ~~~\n>   code\n"
            "> [dev](developers-guide.md)\n"
        ),
        ("developers-guide.md",),
    ),
    (
        "shallower-ordered-marker",
        "> - item\n2. prose\n>   ~~~\n>   code\n> [x](mystery.md)\n> ~~~\n",
        (),
    ),
    (
        "space-only-blank-ends-quote",
        "> - item\n  \n  ~~~\n  code\n[x](mystery.md)\n~~~\n",
        (),
    ),
    (
        "unmarked-blank-ends-quote",
        "> - item\n\n  ~~~\n  code\n[x](mystery.md)\n~~~\n",
        (),
    ),
    (
        "nested-outer-fence",
        (
            "- outer\n  - inner\n    text\n\n  ~~~\n  [x](mystery.md)\n"
            "[dev](developers-guide.md)\n"
        ),
        ("developers-guide.md",),
    ),
    (
        "quoted-list-fence",
        "> - ~~~\n>   [dev](developers-guide.md)\n>   ~~~\n",
        (),
    ),
    (
        "deferred-list-fence",
        "- item\n\n    ~~~\n    [x](mystery.md)\n    ~~~\n",
        (),
    ),
    (
        "lazy-unquoted-link",
        (
            "> - item\nlazy continuation\n>\n>   ~~~\n>   code\n"
            "[dev](developers-guide.md)\n"
        ),
        ("developers-guide.md",),
    ),
)


@pytest.mark.parametrize(
    ("text", "expected"),
    [
        pytest.param(text, expected, id=case)
        for case, text, expected in CALIBRATED_CASES
    ],
)
def test_link_scanner_matches_calibrated_parser(
    text: str, expected: tuple[str, ...]
) -> None:
    """Container transitions match the independent renderer's anchors."""
    assert tuple(link_targets(text)) == expected, (
        "the scanner diverged from the calibrated parser"
    )
