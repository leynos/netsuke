"""Verify the generated OrthoConfig guides independently of the generator.

The expectations here are written out by hand from the issue and the recorded
upstream revisions. Nothing in this module imports the generator's mapping, so
a change to that mapping cannot make these contracts pass vacuously.
"""

import pathlib
import re

import pytest

REPO_ROOT = pathlib.Path(__file__).resolve().parents[2]
GUIDE_DIRECTORY = REPO_ROOT / "docs" / "ortho-config"
GENERATED_FILES = (
    "users-guide.md",
    "v0-9-0-migration-guide.md",
    "v0-10-0-migration-guide.md",
    "v0-11-0-migration-guide.md",
    "v0-12-0-migration-guide.md",
)
V012 = "00d273c3bf3fa0b8009195c67be354df907c4a41"
V010 = "38812c563e3953a490e3efc202609f37e21a0517"
BLOB = "https://github.com/leynos/ortho-config/blob"
TREE = "https://github.com/leynos/ortho-config/tree"

FENCE_PATTERN = re.compile(r"^ {0,3}(?P<run>`{3,}|~{3,})")
LINK_PATTERN = re.compile(
    r"!?\[[^\]]*\]\(\s*(?P<target><[^>]*>|[^)\s]+)"
    r"(?:\s+(?:\"(?:[^\"\\]|\\.)*\"|'(?:[^'\\]|\\.)*'|\((?:[^)\\]|\\.)*\)))?\s*\)"
)
REFERENCE_PATTERN = re.compile(
    r"^ {0,3}\[[^\]]+\]:\s*(?P<target>\S+)"
    r"(?:\s+(?:\"(?:[^\"\\]|\\.)*\"|'(?:[^'\\]|\\.)*'|\((?:[^)\\]|\\.)*\)))?\s*$"
)
BACKTICK_RUN_PATTERN = re.compile(r"`+")
UPSTREAM_PATTERN = re.compile(
    r"^https://github\.com/leynos/ortho-config/(?P<kind>blob|tree)/"
    r"(?P<commit>[0-9a-f]{40})/(?P<path>.+)$"
)

EXPECTED_LOCAL_TARGETS = {
    "users-guide.md": {
        "../ortho-config-users-guide.md",
        "v0-9-0-migration-guide.md",
        "v0-10-0-migration-guide.md",
        "v0-10-0-migration-guide.md#infer-parser-faithful-string-defaults",
        "v0-11-0-migration-guide.md",
        "v0-11-0-migration-guide.md#6-collect-bridge-cache-metrics-from-the-cli",
        "v0-12-0-migration-guide.md",
        "v0-12-0-migration-guide.md#update-subcommand-bounds",
    },
    "v0-9-0-migration-guide.md": {
        "../ortho-config-v0-9-0-migration-guide.md",
        "users-guide.md",
    },
    "v0-10-0-migration-guide.md": {
        "../ortho-config-v0-10-0-migration-guide.md",
        "users-guide.md#agent-native-policy-checking",
        "users-guide.md#cargo-external-subcommand-entry-points",
        "users-guide.md#choose-the-file-discovery-source",
        "users-guide.md#control-which-configuration-files-become-layers",
        "users-guide.md#declare-behaviour-metadata-for-agents",
        "users-guide.md#export-identifier-artefacts-for-tooling",
        "users-guide.md#resolve-discovery-and-merging-without-process-state",
        "users-guide.md#switch-a-boolean-off-from-the-command-line",
        "users-guide.md#switch-between-named-profiles",
        "users-guide.md#use-the-generated-message-identifiers",
    },
    "v0-11-0-migration-guide.md": {
        "../ortho-config-v0-11-0-migration-guide.md",
        "users-guide.md#collect-bridge-cache-metrics",
        "users-guide.md#declare-how-a-command-renders-its-output",
        "users-guide.md#resolve-discovery-and-merging-without-process-state",
        "users-guide.md#run-test-subprocesses-under-a-deadline",
        "users-guide.md#use-one-environment-and-inject-the-working-directory",
        (
            "v0-12-0-migration-guide.md"
            "#4-review-windows-path-shapes-on-an-injected-working-directory"
        ),
    },
    "v0-12-0-migration-guide.md": {
        "../ortho-config-v0-12-0-migration-guide.md",
        "users-guide.md#build-the-first-layered-cli",
        "users-guide.md#choose-locales",
        "users-guide.md#declare-structured-output-and-exit-classes",
        "users-guide.md#derive-based-template",
        "users-guide.md#give-each-subcommand-its-own-settings",
        "users-guide.md#give-one-environment-field-its-own-value-parser",
        "users-guide.md#handle-every-load_first-outcome",
        "users-guide.md#inject-sources-into-a-subcommand",
        "users-guide.md#keep-profile-values-out-of-generated-documentation",
        "users-guide.md#merge-nested-environment-variables",
        "users-guide.md#recover-from-missing-required-values",
        "users-guide.md#remove-unicode-isolation-marks-from-localized-output",
        "users-guide.md#report-requirements-inside-nested-types",
        "users-guide.md#test-discovery-without-changing-the-process-environment",
        "users-guide.md#use-one-environment-and-inject-the-working-directory",
        "users-guide.md#validate-skill-manifests-against-commands",
    },
}

EXPECTED_UPSTREAM_URLS = {
    "users-guide.md": {
        f"{BLOB}/{V012}/CHANGELOG.md",
        f"{BLOB}/{V012}/README.md#install-the-documentation-generator",
        f"{BLOB}/{V012}/docs/adrs/adr-0004-cargo-external-subcommand-entry-point.md",
        (
            f"{BLOB}/{V012}/docs/adrs/"
            "adr-0029-windows-path-shapes-in-injected-working-directories.md"
        ),
        f"{BLOB}/{V012}/docs/cargo-orthohelp-api-guide.md",
        f"{BLOB}/{V012}/docs/cargo-orthohelp-api-guide.md#structured-output-rule",
        f"{BLOB}/{V012}/docs/cargo-orthohelp-design.md",
        f"{BLOB}/{V012}/docs/developers-guide.md#development-build-standard",
        (
            f"{BLOB}/{V012}/docs/developers-guide.md"
            "#the-manual-requirement-schema-contract"
        ),
        f"{BLOB}/{V012}/ortho_l10n/README.md",
        f"{TREE}/{V012}/examples/hello_world",
    },
    "v0-9-0-migration-guide.md": {f"{BLOB}/{V012}/CHANGELOG.md"},
    "v0-10-0-migration-guide.md": {f"{BLOB}/{V010}/ortho_l10n/README.md"},
    "v0-11-0-migration-guide.md": {
        f"{BLOB}/{V012}/docs/adrs/adr-0016-dual-renderer-metadata-surface.md",
        f"{BLOB}/{V012}/docs/developers-guide.md",
    },
    "v0-12-0-migration-guide.md": {
        (
            f"{BLOB}/{V012}/docs/adrs/"
            "adr-0029-windows-path-shapes-in-injected-working-directories.md"
        ),
        f"{BLOB}/{V012}/docs/cargo-orthohelp-api-guide.md",
    },
}


def _is_escaped(line: str, position: int) -> bool:
    """Return whether the character at ``position`` is backslash-escaped."""
    backslashes = 0
    cursor = position - 1
    while cursor >= 0 and line[cursor] == "\\":
        backslashes += 1
        cursor -= 1
    return backslashes % 2 == 1


def _code_span_ranges(line: str) -> list[tuple[int, int]]:
    """Return complete code-span ranges using equal-length backtick runs."""
    runs = [
        (match.start(), match.end(), match.end() - match.start())
        for match in BACKTICK_RUN_PATTERN.finditer(line)
    ]
    ranges: list[tuple[int, int]] = []
    index = 0
    while index < len(runs):
        start, _end, length = runs[index]
        if _is_escaped(line, start):
            index += 1
            continue
        closer = next(
            (
                position
                for position in range(index + 1, len(runs))
                if runs[position][2] == length
            ),
            None,
        )
        if closer is None:
            index += 1
            continue
        ranges.append((start, runs[closer][1]))
        index = closer + 1
    return ranges


def _mask_inline(line: str) -> str:
    """Blank inline code spans while preserving character positions."""
    characters = list(line)
    for start, end in _code_span_ranges(line):
        for index in range(start, end):
            characters[index] = " "
    return "".join(characters)


def _closes_fence(line: str, opening: str) -> bool:
    """Return whether a line closes a block opened by ``opening``."""
    match = FENCE_PATTERN.match(line)
    if match is None:
        return False
    run = match.group("run")
    if run[0] != opening[0] or len(run) < len(opening):
        return False
    return not line[match.end("run") :].strip()


def _link_targets(text: str) -> list[str]:
    """Return inline and reference destinations outside fenced code."""
    targets: list[str] = []
    fence_run: str | None = None
    for line in text.splitlines():
        if fence_run is not None:
            if _closes_fence(line, fence_run):
                fence_run = None
            continue
        match = FENCE_PATTERN.match(line)
        if match is not None:
            fence_run = match.group("run")
            continue
        masked = _mask_inline(line)
        targets.extend(
            line[match.start("target") : match.end("target")]
            for match in LINK_PATTERN.finditer(masked)
        )
        reference = REFERENCE_PATTERN.match(masked)
        if reference is not None:
            targets.append(line[reference.start("target") : reference.end("target")])
    return [target.strip("<>") for target in targets]


def _slug(heading: str) -> str:
    """Convert a heading to its GitHub anchor spelling."""
    heading = re.sub(r"\[([^\]]*)\]\([^)]*\)", r"\1", heading)
    heading = re.sub(r"`([^`]*)`", r"\1", heading)
    heading = heading.lower()
    heading = re.sub(r"[^\w\s-]", "", heading)
    return re.sub(r"\s", "-", heading.strip())


def _anchors(text: str) -> set[str]:
    """Return the GitHub anchors declared outside fenced code."""
    counts: dict[str, int] = {}
    anchors: set[str] = set()
    fence_run: str | None = None
    for line in text.splitlines():
        if fence_run is not None:
            if _closes_fence(line, fence_run):
                fence_run = None
            continue
        fence = FENCE_PATTERN.match(line)
        if fence is not None:
            fence_run = fence.group("run")
            continue
        match = re.match(r"^(#{1,6})\s+(.*?)\s*$", line)
        if match is None:
            continue
        slug = _slug(match.group(2))
        seen = counts.get(slug, 0)
        anchors.add(slug if seen == 0 else f"{slug}-{seen}")
        counts[slug] = seen + 1
    return anchors


def _relative_targets(text: str) -> set[str]:
    """Return the non-absolute, non-anchor destinations in a document."""
    return {
        target
        for target in _link_targets(text)
        if not re.match(r"^[A-Za-z][A-Za-z0-9+.-]*:", target)
        and not target.startswith("#")
    }


def _upstream_targets(text: str) -> set[str]:
    """Return the pinned OrthoConfig URL destinations in a document."""
    return {
        target
        for target in _link_targets(text)
        if target.startswith(f"{BLOB}/") or target.startswith(f"{TREE}/")
    }


@pytest.mark.parametrize("name", GENERATED_FILES)
def test_every_relative_link_resolves(name: str) -> None:
    """Each relative destination exists and its fragment names a heading."""
    source = GUIDE_DIRECTORY / name
    for target in _relative_targets(source.read_text(encoding="utf-8")):
        path, _, fragment = target.partition("#")
        destination = (source.parent / path).resolve()
        assert destination.exists(), f"{name}: missing target {path}"
        if fragment:
            anchors = _anchors(destination.read_text(encoding="utf-8"))
            assert fragment in anchors, f"{name}: missing anchor {target}"


def test_link_scanner_treats_escaped_backtick_as_literal() -> None:
    """An escaped backtick does not hide a following link."""
    text = r"Literal \` mark, [guide](./users-guide.md), then `code`." + "\n"
    assert _link_targets(text) == ["./users-guide.md"], (
        "the escaped backtick masked the following link"
    )


def test_link_scanner_honours_a_span_with_an_escaped_closer() -> None:
    """A link inside a span whose closer follows a backslash is hidden."""
    text = "Example `[guide](./users-guide.md)\\` end.\n"
    assert _link_targets(text) == [], "a code-span link was scanned"


def test_link_scanner_ignores_code_spans_with_inner_backticks() -> None:
    """A multi-backtick code span hides the link inside it."""
    text = "``[guide](./users-guide.md) ` literal``\n"
    assert _link_targets(text) == [], "a link inside a code span was scanned"


def test_anchor_collector_ignores_fenced_code() -> None:
    """Headings inside fenced code are not anchors."""
    text = "# Real\n\n```\n# Fake\n```\n\n## Also real\n"
    assert _anchors(text) == {"real", "also-real"}, (
        "a fenced heading was counted as an anchor"
    )


@pytest.mark.parametrize("name", GENERATED_FILES)
def test_every_same_page_anchor_resolves(name: str) -> None:
    """Anchor-only links resolve to a heading in the same document."""
    text = (GUIDE_DIRECTORY / name).read_text(encoding="utf-8")
    anchors = _anchors(text)
    for target in _link_targets(text):
        if target.startswith("#"):
            assert target[1:] in anchors, f"{name}: missing anchor {target}"


@pytest.mark.parametrize("name", GENERATED_FILES)
def test_expected_local_targets(name: str) -> None:
    """The local destination set matches the handwritten expectation."""
    targets = _relative_targets((GUIDE_DIRECTORY / name).read_text(encoding="utf-8"))
    assert targets == EXPECTED_LOCAL_TARGETS[name], (
        f"{name}: local destination set changed"
    )


@pytest.mark.parametrize("name", GENERATED_FILES)
def test_expected_upstream_urls(name: str) -> None:
    """Upstream-only destinations use the pinned immutable revisions."""
    targets = _upstream_targets((GUIDE_DIRECTORY / name).read_text(encoding="utf-8"))
    assert targets == EXPECTED_UPSTREAM_URLS[name], (
        f"{name}: upstream destination set changed"
    )
    for target in targets:
        match = UPSTREAM_PATTERN.match(target)
        assert match is not None, f"{name}: malformed upstream URL {target}"
        assert match.group("commit") in {V010, V012}, (
            f"{name}: mutable or unknown revision in {target}"
        )


@pytest.mark.parametrize("name", GENERATED_FILES)
def test_generated_copy_links_to_its_pristine_import(name: str) -> None:
    """Every generated copy sends a reader back to the untouched import."""
    text = (GUIDE_DIRECTORY / name).read_text(encoding="utf-8")
    pristine = f"../ortho-config-{name}"
    assert f"({pristine})" in text, f"{name}: pristine import link is missing"
    assert "Generated copy" in text, f"{name}: generated marker is missing"


@pytest.mark.parametrize("name", GENERATED_FILES)
def test_generated_copies_do_not_use_prefixed_guide_names(name: str) -> None:
    """No generated link points at the Netsuke-prefixed filename locally."""
    text = (GUIDE_DIRECTORY / name).read_text(encoding="utf-8")
    assert "](ortho-config-" not in text, (
        f"{name}: a local link still uses the imported filename"
    )


def test_pristine_imports_keep_their_original_relative_links() -> None:
    """The imports were not edited to make the generated copies work."""
    users_guide = (REPO_ROOT / "docs" / "ortho-config-users-guide.md").read_text(
        encoding="utf-8"
    )
    assert "(v0-12-0-migration-guide.md)" in users_guide, (
        "the users guide import was rewritten"
    )
    v0_9 = (REPO_ROOT / "docs" / "ortho-config-v0-9-0-migration-guide.md").read_text(
        encoding="utf-8"
    )
    assert "(ortho-config-users-guide.md)" in v0_9, (
        "the v0.9 import's recorded adaptation changed"
    )


def test_contents_index_routes_to_generated_copies() -> None:
    """The documentation index names every generated copy."""
    contents = (REPO_ROOT / "docs" / "contents.md").read_text(encoding="utf-8")
    for name in GENERATED_FILES:
        link = f"(ortho-config/{name})"
        assert link in contents, f"contents.md does not route to {link}"


def test_developers_guide_routes_to_the_generated_migration_guide() -> None:
    """The current developers' guide link targets the generated copy."""
    guide = (REPO_ROOT / "docs" / "developers-guide.md").read_text(encoding="utf-8")
    assert "(ortho-config/v0-10-0-migration-guide.md)" in guide, (
        "developers-guide.md still links to the pristine import"
    )
