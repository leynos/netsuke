"""Test the reader-facing OrthoConfig guide generator and its guard.

The tests exercise the real five imports and a temporary repository tree that
proves stale or modified output is rejected without touching the tracked
imports. Link rewriting and fence handling are covered separately in
``test_ortho_config_guide_rewrites``.
"""

import json
import pathlib
import shutil
import sys
import typing as typ

import ortho_config_guides as guides
import pytest

if typ.TYPE_CHECKING:
    import collections.abc as cabc
from ortho_config_guide_links import generate_copy
from ortho_config_guide_manifest import load_manifest
from ortho_config_guide_model import GuideError

REPO_ROOT = pathlib.Path(__file__).resolve().parents[2]
GUIDE_DIRECTORY = REPO_ROOT / "docs" / "ortho-config"
PRISTINE_FILES = (
    "docs/ortho-config-users-guide.md",
    "docs/ortho-config-v0-9-0-migration-guide.md",
    "docs/ortho-config-v0-10-0-migration-guide.md",
    "docs/ortho-config-v0-11-0-migration-guide.md",
    "docs/ortho-config-v0-12-0-migration-guide.md",
)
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


def _stale_copy(root: pathlib.Path) -> None:
    """Append a line to the generated users guide."""
    stale = root / "docs" / "ortho-config" / "users-guide.md"
    stale.write_text(f"{stale.read_text(encoding='utf-8')}stale\n", encoding="utf-8")


def _missing_copy(root: pathlib.Path) -> None:
    """Remove the generated v0.9 migration guide."""
    (root / "docs" / "ortho-config" / "v0-9-0-migration-guide.md").unlink()


def _modified_import(root: pathlib.Path) -> None:
    """Append a line to the pristine users guide."""
    pristine = root / "docs" / "ortho-config-users-guide.md"
    pristine.write_text(
        f"{pristine.read_text(encoding='utf-8')}edited\n", encoding="utf-8"
    )


def _invalid_utf8_copy(root: pathlib.Path) -> None:
    """Replace the generated users guide with invalid UTF-8."""
    (root / "docs" / "ortho-config" / "users-guide.md").write_bytes(b"\xff")


def _crlf_copy(root: pathlib.Path) -> None:
    """Rewrite the generated users guide with CRLF line endings."""
    path = root / "docs" / "ortho-config" / "users-guide.md"
    path.write_bytes(path.read_bytes().replace(b"\n", b"\r\n"))


@pytest.mark.parametrize(
    ("mutate", "match"),
    [
        (_stale_copy, "differs at line"),
        (_missing_copy, "missing"),
        (_modified_import, "SHA-256"),
        (_invalid_utf8_copy, "differs at line"),
        (_crlf_copy, "byte content differs"),
    ],
)
def test_damaged_guide_tree_is_rejected(
    tmp_path: pathlib.Path,
    mutate: cabc.Callable[[pathlib.Path], None],
    match: str,
) -> None:
    """A stale, missing, modified, or unreadable tree fails the check."""
    _require_mdtablefix()
    _copy_repository_inputs(tmp_path)
    manifest = load_manifest(tmp_path)
    guides.write_guides(manifest)
    mutate(tmp_path)
    with pytest.raises(GuideError, match=match):
        guides.check(manifest)


def test_manifest_invalid_utf8_is_reported(tmp_path: pathlib.Path) -> None:
    """A manifest that is not valid UTF-8 produces a guide diagnostic."""
    _copy_repository_inputs(tmp_path)
    manifest_path = tmp_path / "docs" / "ortho-config" / "provenance.json"
    manifest_path.write_bytes(b"\xff")
    with pytest.raises(GuideError, match="cannot read"):
        load_manifest(tmp_path)


def test_generated_parent_traversal_is_rejected(tmp_path: pathlib.Path) -> None:
    """A generated path that traverses upwards is rejected at load time."""
    _copy_repository_inputs(tmp_path)
    manifest_path = tmp_path / "docs" / "ortho-config" / "provenance.json"
    data = json.loads(manifest_path.read_text(encoding="utf-8"))
    data["guides"][0]["generated"] = "docs/ortho-config/../../README.md"
    manifest_path.write_text(json.dumps(data), encoding="utf-8")
    with pytest.raises(GuideError, match="repository-relative"):
        load_manifest(tmp_path)


@pytest.mark.parametrize(
    "bad_path",
    [r"\docs\guide.md", r"D:guide.md", r"C:\repo\guide.md"],
)
def test_windows_anchored_paths_are_rejected(
    tmp_path: pathlib.Path, bad_path: str
) -> None:
    """A Windows-anchored path is not repository-relative."""
    _copy_repository_inputs(tmp_path)
    manifest_path = tmp_path / "docs" / "ortho-config" / "provenance.json"
    data = json.loads(manifest_path.read_text(encoding="utf-8"))
    data["guides"][0]["pristine"] = bad_path
    manifest_path.write_text(json.dumps(data), encoding="utf-8")
    with pytest.raises(GuideError, match="repository-relative"):
        load_manifest(tmp_path)


def test_nested_generated_path_is_rejected(tmp_path: pathlib.Path) -> None:
    """A nested generated destination would break sibling-relative links."""
    _copy_repository_inputs(tmp_path)
    manifest_path = tmp_path / "docs" / "ortho-config" / "provenance.json"
    data = json.loads(manifest_path.read_text(encoding="utf-8"))
    data["guides"][0]["generated"] = "docs/ortho-config/history/users-guide.md"
    manifest_path.write_text(json.dumps(data), encoding="utf-8")
    with pytest.raises(GuideError, match="direct child"):
        load_manifest(tmp_path)


@pytest.mark.parametrize("field", ["link_commit", "source_commit", "pristine_sha256"])
def test_trailing_newline_in_a_commit_or_digest_is_rejected(
    tmp_path: pathlib.Path, field: str
) -> None:
    """A trailing newline cannot extend a commit or digest value."""
    _copy_repository_inputs(tmp_path)
    manifest_path = tmp_path / "docs" / "ortho-config" / "provenance.json"
    data = json.loads(manifest_path.read_text(encoding="utf-8"))
    data["guides"][0][field] = f"{data['guides'][0][field]}\n"
    manifest_path.write_text(json.dumps(data), encoding="utf-8")
    with pytest.raises(GuideError, match="must be"):
        load_manifest(tmp_path)


def test_duplicate_generated_destination_is_rejected(tmp_path: pathlib.Path) -> None:
    """Two guides may not stage the same generated file."""
    _copy_repository_inputs(tmp_path)
    manifest_path = tmp_path / "docs" / "ortho-config" / "provenance.json"
    data = json.loads(manifest_path.read_text(encoding="utf-8"))
    data["guides"][1]["generated"] = data["guides"][0]["generated"]
    manifest_path.write_text(json.dumps(data), encoding="utf-8")
    with pytest.raises(GuideError, match="share generated"):
        load_manifest(tmp_path)


@pytest.mark.skipif(sys.platform == "win32", reason="needs a directory symlink")
def test_generated_directory_symlink_outside_repository_is_rejected(
    tmp_path: pathlib.Path,
) -> None:
    """A generated directory that resolves outside the checkout is refused."""
    outside = tmp_path / "outside"
    outside.mkdir()
    root = tmp_path / "repo"
    _copy_repository_inputs(root)
    manifest_dir = root / "docs" / "ortho-config"
    shutil.move(manifest_dir / "provenance.json", outside / "provenance.json")
    shutil.rmtree(manifest_dir)
    manifest_dir.symlink_to(outside, target_is_directory=True)
    manifest = load_manifest(root)
    with pytest.raises(GuideError, match="outside the repository"):
        guides.write_guides(manifest)


@pytest.mark.skipif(sys.platform == "win32", reason="needs a POSIX shell script")
def test_formatter_override_is_used(tmp_path: pathlib.Path) -> None:
    """The formatter executable supplied by the caller is the one invoked."""
    fake = tmp_path / "fake-mdtablefix"
    fake.write_text(
        '#!/bin/sh\nprintf invoked > "$(dirname "$0")/marker"\n',
        encoding="utf-8",
    )
    fake.chmod(0o755)
    target = tmp_path / "sample.md"
    target.write_text("# Title\n", encoding="utf-8")
    guides.format_paths([target], str(fake))
    marker = tmp_path / "marker"
    assert marker.read_text(encoding="utf-8") == "invoked", (
        "the caller's formatter was not invoked"
    )


def test_formatted_generation_is_deterministic(tmp_path: pathlib.Path) -> None:
    """Two formatted generations in separate roots are byte-identical."""
    _require_mdtablefix()
    outputs = []
    for index in range(2):
        root = tmp_path / f"root{index}"
        _copy_repository_inputs(root)
        manifest = load_manifest(root)
        guides.write_guides(manifest)
        generated = root / "docs" / "ortho-config"
        outputs.append({
            path.name: path.read_bytes() for path in sorted(generated.glob("*.md"))
        })
    assert outputs[0] == outputs[1], "formatted generation drifted between roots"


def test_changed_destination_changes_generated_output(
    tmp_path: pathlib.Path,
) -> None:
    """The determinism comparison is not vacuous: a link change alters output."""
    _copy_repository_inputs(tmp_path)
    manifest = load_manifest(tmp_path)
    before = generate_copy(manifest.guides[0], manifest)
    pristine = tmp_path / "docs" / "ortho-config-users-guide.md"
    text = pristine.read_text(encoding="utf-8").replace(
        "[v0.12.0 migration guide](v0-12-0-migration-guide.md)",
        "[v0.12.0 migration guide](v0-9-0-migration-guide.md)",
    )
    pristine.write_text(text, encoding="utf-8")
    after = generate_copy(manifest.guides[0], manifest)
    assert before != after, "a changed destination did not change the output"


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


def test_check_pristine_mode_accepts_the_repository() -> None:
    """The digest-only mode passes on the tracked imports."""
    status = guides.main(["--check-pristine", "--root", str(REPO_ROOT)])
    assert status == 0, "the pristine digest check should pass"
