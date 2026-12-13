"""Cross-check the production rewriter against the rendered destinations.

Each fixture pairs a Markdown snippet with the anchor destinations
markdown-it-py renders before rewriting and the destinations it must render
after the production rewrite. A link inside code or a comment must stay hidden,
a mapped local link must become its sibling name, and an unmapped relative link
must raise rather than survive.
"""

import pathlib
import re

import pytest
from markdown_it import MarkdownIt
from ortho_config_guide_links import rewrite_links
from ortho_config_guide_manifest import load_manifest
from ortho_config_guide_model import GuideError

REPO_ROOT = pathlib.Path(__file__).resolve().parents[2]

_HREF = re.compile(r'<a href="([^"]*)"')
# A fixture whose relative link has no mapping must raise a GuideError.
RAISES = "raises"
_DEV_URL = (
    "https://github.com/leynos/ortho-config/blob/"
    "00d273c3bf3fa0b8009195c67be354df907c4a41/docs/developers-guide.md"
)
FIXTURES = (
    (
        "[dev](./ortho-config-users-guide.md)\n",
        ("./ortho-config-users-guide.md",),
        ("users-guide.md",),
    ),
    ("[dev](developers-guide.md)\n", ("developers-guide.md",), (_DEV_URL,)),
    ("[x](mystery.md)\n", ("mystery.md",), RAISES),
    ("```\n[dev](developers-guide.md)\n```\n", (), ()),
    ("    [dev](developers-guide.md)\n", (), ()),
    ("<!--\n[dev](developers-guide.md)\n-->\n", (), ()),
    ("* * *\n  ~~~\n[x](mystery.md)\n", (), ()),
    ("- <!--\n  [x](mystery.md)\n", (), ()),
)


def _rendered(text: str) -> set[str]:
    """Return the destinations markdown-it-py renders as anchors."""
    return set(_HREF.findall(MarkdownIt("commonmark").render(text)))


@pytest.mark.parametrize(("text", "before", "after"), FIXTURES)
def test_rewriter_matches_the_renderer(
    text: str, before: tuple[str, ...], after: str | tuple[str, ...]
) -> None:
    """The rewrite yields exactly the mapped destinations, or raises."""
    assert _rendered(text) == set(before), "fixture drift from markdown-it-py"
    manifest = load_manifest(REPO_ROOT)
    if after == RAISES:
        with pytest.raises(GuideError):
            rewrite_links(text, manifest.guides[0], manifest)
        return
    rewritten, _changed = rewrite_links(text, manifest.guides[0], manifest)
    assert _rendered(rewritten) == set(after), "the rewrite changed the destinations"
