"""Test the reader-facing OrthoConfig guide generator and its guard.

The tests exercise the real five imports, synthetic documents that isolate one
rewrite rule at a time, and a temporary repository tree that proves stale or
modified output is rejected without touching the tracked imports.
"""

import pathlib
import re
import shutil

import ortho_config_guides as guides
import pytest
from ortho_config_guide_links import generate_copy, rewrite_links
from ortho_config_guide_manifest import GuideError, load_manifest

REPO_ROOT = pathlib.Path(__file__).resolve().parents[2]
GUIDE_DIRECTORY = REPO_ROOT / "docs" / "ortho-config"
PRISTINE_FILES = (
    "docs/ortho-config-users-guide.md",
    "docs/ortho-config-v0-9-0-migration-guide.md",
    "docs/ortho-config-v0-10-0-migration-guide.md",
    "docs/ortho-config-v0-11-0-migration-guide.md",
    "docs/ortho-config-v0-12-0-migration-guide.md",
)
GENERATED_PAIRS = tuple(
    (pristine, f"docs/ortho-config/{pristine.removeprefix('docs/ortho-config-')}")
    for pristine in PRISTINE_FILES
)
INLINE_LINK_PATTERN = re.compile(
    r"(?P<prefix>!?\[[^\]]*\]\()(?P<target>[^)\s]+)"
    r"(?P<suffix>(?:\s+\"[^\"]*\")?\))"
)
REFERENCE_PATTERN = re.compile(
    r"^(?P<prefix> {0,3}\[[^\]]+\]:\s*)(?P<target>\S+)(?P<suffix>\s*)$",
    re.MULTILINE,
)
GENERATED_NOTE_PATTERN = re.compile(
    r"(?m)^> \*\*Generated copy\.\*\*.*\n"
    r"^> `make ortho-config-guides`.*\n"
    r"^> \[`[^`]+`\]\(\.\./[^)]+\)\.\n\n"
)
FENCE_PATTERN = re.compile(r"^ {0,3}(?:`{3,}|~{3,})")
EXPECTED_GUIDES = {
    "docs/ortho-config-users-guide.md": {
        "generated": "docs/ortho-config/users-guide.md",
        "upstream_path": "docs/users-guide.md",
        "source_tag": "v0.12.0",
        "source_commit": "00d273c3bf3fa0b8009195c67be354df907c4a41",
        "pristine_sha256": (
            "cf9bfb6f8d1b51a6153cca43d1c3b11d1ce9078a62e1163e7d889772bd5e7eaf"
        ),
        "upstream_sha256": (
            "cf9bfb6f8d1b51a6153cca43d1c3b11d1ce9078a62e1163e7d889772bd5e7eaf"
        ),
    },
    "docs/ortho-config-v0-9-0-migration-guide.md": {
        "generated": "docs/ortho-config/v0-9-0-migration-guide.md",
        "upstream_path": "docs/v0-9-0-migration-guide.md",
        "source_tag": "v0.9.0",
        "source_commit": "9fba1ed061bbfaeecaa1fb0ea81881e55fbac474",
        "pristine_sha256": (
            "2f0b0f9cd54180c6242a2413f72aa8adf4995bc6ee96362cda19fad71f9d5360"
        ),
        "upstream_sha256": (
            "c174c424f91c055201d6a8ec644b0a3b2c7aa681ffbd052d9d6152d78eb2f49d"
        ),
    },
    "docs/ortho-config-v0-10-0-migration-guide.md": {
        "generated": "docs/ortho-config/v0-10-0-migration-guide.md",
        "upstream_path": "docs/v0-10-0-migration-guide.md",
        "source_tag": "v0.10.0",
        "source_commit": "38812c563e3953a490e3efc202609f37e21a0517",
        "pristine_sha256": (
            "b5331aa6cfcc07b3dcd188c620db98d0a1a1f13b0c8ef96d88913d701bca25bf"
        ),
        "upstream_sha256": (
            "b5331aa6cfcc07b3dcd188c620db98d0a1a1f13b0c8ef96d88913d701bca25bf"
        ),
    },
    "docs/ortho-config-v0-11-0-migration-guide.md": {
        "generated": "docs/ortho-config/v0-11-0-migration-guide.md",
        "upstream_path": "docs/v0-11-0-migration-guide.md",
        "source_tag": "v0.12.0",
        "source_commit": "00d273c3bf3fa0b8009195c67be354df907c4a41",
        "pristine_sha256": (
            "b19d19d05c644829585e5e78f7972d7d68487ff35501695890ea4fddad5f98da"
        ),
        "upstream_sha256": (
            "b19d19d05c644829585e5e78f7972d7d68487ff35501695890ea4fddad5f98da"
        ),
    },
    "docs/ortho-config-v0-12-0-migration-guide.md": {
        "generated": "docs/ortho-config/v0-12-0-migration-guide.md",
        "upstream_path": "docs/v0-12-0-migration-guide.md",
        "source_tag": "v0.12.0",
        "source_commit": "00d273c3bf3fa0b8009195c67be354df907c4a41",
        "pristine_sha256": (
            "1df1d8a62835f0208af65ea88121fb4c6a8a2c174bfe1e8a679077a9d77447e1"
        ),
        "upstream_sha256": (
            "1df1d8a62835f0208af65ea88121fb4c6a8a2c174bfe1e8a679077a9d77447e1"
        ),
    },
}


def _require_mdtablefix() -> None:
    """Skip a pipeline test when the pinned formatter is unavailable."""
    if shutil.which(guides.MDFIX) is None:
        pytest.skip(f"{guides.MDFIX} is required to verify generated copies")


def _copy_repository_inputs(root: pathlib.Path) -> None:
    """Copy the manifest and the five imports into a temporary repository."""
    for relative in PRISTINE_FILES:
        destination = root / relative
        destination.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(REPO_ROOT / relative, destination)
    manifest_dir = root / "docs" / "ortho-config"
    manifest_dir.mkdir(parents=True, exist_ok=True)
    shutil.copy2(GUIDE_DIRECTORY / "provenance.json", manifest_dir / "provenance.json")


def _normalized_words(text: str) -> list[str]:
    """Return words with link destinations abstracted and whitespace collapsed."""
    text = INLINE_LINK_PATTERN.sub(
        lambda match: f"{match.group('prefix')}DEST{match.group('suffix')}", text
    )
    text = REFERENCE_PATTERN.sub(
        lambda match: f"{match.group('prefix')}DEST{match.group('suffix')}", text
    )
    return text.split()


def _fenced_blocks(text: str) -> list[str]:
    """Return fenced code blocks including their delimiters."""
    blocks: list[str] = []
    current: list[str] | None = None
    for line in text.splitlines():
        if FENCE_PATTERN.match(line) is not None:
            if current is None:
                current = [line]
            else:
                current.append(line)
                blocks.append("\n".join(current))
                current = None
        elif current is not None:
            current.append(line)
    return blocks


@pytest.mark.parametrize(("pristine", "expected"), EXPECTED_GUIDES.items())
def test_manifest_records_the_import_provenance(
    pristine: str, expected: dict[str, str]
) -> None:
    """The manifest agrees with the digests recorded by the import plans."""
    manifest = load_manifest(REPO_ROOT)
    guide = next(
        item for item in manifest.guides if item.pristine == pathlib.Path(pristine)
    )
    assert guide.generated == pathlib.Path(expected["generated"]), (
        f"{pristine}: generated path drifted"
    )
    assert guide.upstream_path == expected["upstream_path"], (
        f"{pristine}: upstream path drifted"
    )
    assert guide.source_tag == expected["source_tag"], f"{pristine}: source tag drifted"
    assert guide.source_commit == expected["source_commit"], (
        f"{pristine}: source commit drifted"
    )
    assert guide.pristine_sha256 == expected["pristine_sha256"], (
        f"{pristine}: pristine digest drifted"
    )
    assert guide.upstream_sha256 == expected["upstream_sha256"], (
        f"{pristine}: upstream digest drifted"
    )


def test_committed_copies_are_current() -> None:
    """Regenerating in memory reproduces every committed copy."""
    _require_mdtablefix()
    guides.check(load_manifest(REPO_ROOT))


def test_generation_is_deterministic() -> None:
    """Generating the same imports twice produces identical content."""
    manifest = load_manifest(REPO_ROOT)
    first = [generate_copy(guide, manifest) for guide in manifest.guides]
    second = [generate_copy(guide, manifest) for guide in manifest.guides]
    assert first == second, "generation must not depend on ambient state"


def test_generation_does_not_modify_pristine_imports() -> None:
    """Generating copies reads the imports without rewriting them."""
    manifest = load_manifest(REPO_ROOT)
    before = {
        guide.pristine: guides.file_sha256(REPO_ROOT / guide.pristine)
        for guide in manifest.guides
    }
    for guide in manifest.guides:
        generate_copy(guide, manifest)
    after = {
        guide.pristine: guides.file_sha256(REPO_ROOT / guide.pristine)
        for guide in manifest.guides
    }
    assert before == after, "generation changed a pristine import"


def test_write_and_check_round_trip_in_a_temporary_tree(
    tmp_path: pathlib.Path,
) -> None:
    """Writing formatted copies twice leaves a tree that passes the check."""
    _require_mdtablefix()
    _copy_repository_inputs(tmp_path)
    manifest = load_manifest(tmp_path)
    first = guides.write_guides(manifest)
    first_bytes = {path: path.read_bytes() for path in first}
    guides.write_guides(manifest)
    second_bytes = {path: path.read_bytes() for path in first}
    assert first_bytes == second_bytes, "rewriting changed the generated copies"
    guides.check(manifest)


def test_stale_generated_copy_is_rejected(tmp_path: pathlib.Path) -> None:
    """A modified generated copy fails the check with a line number."""
    _require_mdtablefix()
    _copy_repository_inputs(tmp_path)
    manifest = load_manifest(tmp_path)
    guides.write_guides(manifest)
    stale = tmp_path / "docs" / "ortho-config" / "users-guide.md"
    stale.write_text(f"{stale.read_text(encoding='utf-8')}stale\n", encoding="utf-8")
    with pytest.raises(GuideError, match="differs at line"):
        guides.check(manifest)


def test_missing_generated_copy_is_rejected(tmp_path: pathlib.Path) -> None:
    """A missing generated copy fails the check with its path."""
    _require_mdtablefix()
    _copy_repository_inputs(tmp_path)
    manifest = load_manifest(tmp_path)
    guides.write_guides(manifest)
    missing = tmp_path / "docs" / "ortho-config" / "v0-9-0-migration-guide.md"
    missing.unlink()
    with pytest.raises(GuideError, match="missing"):
        guides.check(manifest)


def test_modified_pristine_import_is_rejected(tmp_path: pathlib.Path) -> None:
    """Changing an import byte fails the digest guard."""
    _require_mdtablefix()
    _copy_repository_inputs(tmp_path)
    manifest = load_manifest(tmp_path)
    guides.write_guides(manifest)
    pristine = tmp_path / "docs" / "ortho-config-users-guide.md"
    pristine.write_text(
        f"{pristine.read_text(encoding='utf-8')}edited\n", encoding="utf-8"
    )
    with pytest.raises(GuideError, match="SHA-256"):
        guides.check(manifest)


def test_unknown_relative_destination_is_rejected() -> None:
    """An unrecognized relative link names the source file and target."""
    manifest = load_manifest(REPO_ROOT)
    guide = manifest.guides[0]
    with pytest.raises(GuideError, match=r"mystery\.md"):
        rewrite_links("[x](mystery.md)\n", guide, manifest)


def test_inline_and_reference_links_preserve_fragments() -> None:
    """Both link styles are rewritten and their fragments survive."""
    manifest = load_manifest(REPO_ROOT)
    guide = manifest.guides[0]
    commit = guide.link_commit
    text = (
        "See [local](users-guide.md#target) and "
        "[upstream](adrs/adr-0004-cargo-external-subcommand-entry-point.md#why).\n"
        "\n"
        "[reference]: ortho-config-users-guide.md#other\n"
    )
    rewritten, changed = rewrite_links(text, guide, manifest)
    expected_url = (
        "https://github.com/leynos/ortho-config/blob/"
        f"{commit}/docs/adrs/adr-0004-cargo-external-subcommand-entry-point.md#why"
    )
    assert "users-guide.md#target" in rewritten, "local fragment was lost"
    assert expected_url in rewritten, "upstream fragment was lost"
    assert "[reference]: users-guide.md#other" in rewritten, (
        "reference definition was not rewritten"
    )
    assert len(changed) == 2, "both prose lines should be marked as changed"


def test_code_fences_and_inline_code_are_preserved() -> None:
    """Link-like text inside code never triggers a rewrite or an error."""
    manifest = load_manifest(REPO_ROOT)
    guide = manifest.guides[0]
    text = (
        "# Title\n"
        "\n"
        "```\n"
        "[fenced](mystery.md)\n"
        "```\n"
        "\n"
        "Inline `[code](mystery.md)` stays.\n"
    )
    rewritten, changed = rewrite_links(text, guide, manifest)
    assert rewritten == text, "code content was rewritten"
    assert not changed, "code lines were marked as changed"


def test_longer_fence_is_not_closed_by_a_shorter_run() -> None:
    """A four-backtick block keeps a three-backtick line as code."""
    manifest = load_manifest(REPO_ROOT)
    guide = manifest.guides[0]
    text = (
        "# Title\n"
        "\n"
        "````\n"
        "```\n"
        "[inside](mystery.md)\n"
        "```\n"
        "````\n"
        "\n"
        "[outside](ortho-config-users-guide.md#install-orthoconfig)\n"
    )
    rewritten, changed = rewrite_links(text, guide, manifest)
    assert "[inside](mystery.md)" in rewritten, (
        "the shorter run closed the longer fence"
    )
    assert "users-guide.md#install-orthoconfig" in rewritten, (
        "prose after the longer fence was skipped"
    )
    assert changed == {8}, "only the prose line should change"


def test_unrelated_links_are_preserved() -> None:
    """Absolute, anchor-only, and scheme links are left alone."""
    manifest = load_manifest(REPO_ROOT)
    guide = manifest.guides[0]
    text = (
        "# Title\n"
        "\n"
        "[web](https://example.com/page) [anchor](#install) "
        "[mail](mailto:dev@example.com)\n"
    )
    rewritten, changed = rewrite_links(text, guide, manifest)
    assert rewritten == text, "unrelated links were rewritten"
    assert not changed, "unrelated links were marked as changed"


def test_generated_copy_inserts_a_provenance_note() -> None:
    """The generated copy identifies the pristine import below its title."""
    manifest = load_manifest(REPO_ROOT)
    guide = manifest.guides[0]
    generated = generate_copy(guide, manifest)
    lines = generated.splitlines()
    assert lines[0].startswith("# "), "the title must stay first"
    note = "\n".join(lines[1:10])
    assert "Generated copy" in note, "the generated note is missing"
    assert "make ortho-config-guides" in note, "the regeneration command is missing"
    assert f"../{guide.pristine.name}" in note, "the pristine link is missing"


@pytest.mark.parametrize(("pristine", "generated"), GENERATED_PAIRS)
def test_generated_copy_preserves_prose_and_code(pristine: str, generated: str) -> None:
    """Only link destinations and wrapping differ from the pristine import."""
    imported = (REPO_ROOT / pristine).read_text(encoding="utf-8")
    copied = GENERATED_NOTE_PATTERN.sub(
        "", (REPO_ROOT / generated).read_text(encoding="utf-8")
    )
    assert _normalized_words(copied) == _normalized_words(imported), (
        f"{generated}: prose changed beyond link destinations"
    )
    assert _fenced_blocks(copied) == _fenced_blocks(imported), (
        f"{generated}: fenced code changed"
    )


def test_check_pristine_mode_accepts_the_repository() -> None:
    """The digest-only mode passes on the tracked imports."""
    status = guides.main(["--check-pristine", "--root", str(REPO_ROOT)])
    assert status == 0, "the pristine digest check should pass"
