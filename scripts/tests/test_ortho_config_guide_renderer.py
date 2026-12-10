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
