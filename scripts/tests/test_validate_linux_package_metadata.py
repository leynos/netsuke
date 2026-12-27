"""Specify built Linux package metadata checks at the release boundary."""

import hashlib
import itertools
import typing as typ

import pytest
from linux_package_validation_fixtures import (
    LICENCE_CONTENTS,
    VALID_METADATA,
    FakePackageCommands,
    load_validator,
    prepare_inputs,
    rpm_queries,
)

if typ.TYPE_CHECKING:
    import pathlib


@pytest.mark.parametrize(
    "copyright_member_name",
    [
        pytest.param("./usr/share/doc/netsuke/copyright", id="canonical"),
        pytest.param("usr//share/doc/./netsuke/copyright", id="equivalent-spelling"),
    ],
)
def test_main_accepts_matching_headers_and_packaged_debian_copyright(
    tmp_path: pathlib.Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    copyright_member_name: str,
) -> None:
    """Accept independent sources and normalized Debian copyright paths."""
    _, manifest, _, arguments = prepare_inputs(tmp_path, monkeypatch)
    runner = FakePackageCommands(copyright_member_name=copyright_member_name)

    status = load_validator().main(arguments, runner=runner, launcher=runner.launch)

    captured = capsys.readouterr()
    assert status == 0, "matching package metadata should pass"
    assert captured.out == "ok: Debian and RPM package metadata match Cargo.toml\n", (
        "successful package validation should print its status"
    )
    assert not captured.err, "matching package metadata should not report errors"
    debian_fields = [call.argv[-1] for call in runner.calls if "--field" in call.argv]
    assert debian_fields == ["Maintainer", "Homepage", "Description"], (
        "Debian header queries should cover the three available fields"
    )
    queries = rpm_queries(runner)
    assert [call.argv[call.argv.index("--queryformat") + 1] for call in queries] == [
        "%{PACKAGER}",
        "%{URL}",
        "%{LICENSE}",
        "%{SUMMARY}",
        "%{DESCRIPTION}",
    ], "RPM metadata should use one query per required tag"

    manifest_contents = manifest.read_text(encoding="utf-8")
    manifest.write_text(
        manifest_contents.replace(
            VALID_METADATA["homepage"], "https://changed.example.test"
        ),
        encoding="utf-8",
    )
    status = load_validator().main(arguments, runner=runner, launcher=runner.launch)
    captured = capsys.readouterr()
    assert status == 1, "changed manifest metadata should fail validation"
    assert (
        "field Homepage does not match: expected 'https://changed.example.test'; "
        "actual 'https://cargo.example.test/linux-package-fixture'"
    ) in captured.err, "package metadata should be compared with the manifest"


def test_main_reports_every_empty_or_differing_package_field(
    tmp_path: pathlib.Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    """Report each empty or mismatching Debian and RPM metadata field."""
    _, _, _, arguments = prepare_inputs(tmp_path, monkeypatch)
    runner = FakePackageCommands(
        debian_fields={
            "Maintainer": "",
            "Homepage": "wrong",
            "Description": "wrong",
        },
        rpm_tags={
            "PACKAGER": "wrong",
            "URL": "",
            "LICENSE": "MIT",
            "SUMMARY": "wrong",
            "DESCRIPTION": "",
        },
    )

    status = load_validator().main(arguments, runner=runner, launcher=runner.launch)

    captured = capsys.readouterr()
    assert status == 1, "mismatching package metadata should fail"
    metadata = VALID_METADATA
    expected_fields = [
        ("netsuke.deb", "Maintainer", "is empty", metadata["maintainer"], ""),
        ("netsuke.deb", "Homepage", "does not match", metadata["homepage"], "wrong"),
        (
            "netsuke.deb",
            "Description",
            "does not match",
            metadata["description"],
            "wrong",
        ),
        ("netsuke.rpm", "PACKAGER", "does not match", metadata["maintainer"], "wrong"),
        ("netsuke.rpm", "URL", "is empty", metadata["homepage"], ""),
        (
            "netsuke.rpm",
            "LICENSE",
            "does not match",
            metadata["license"],
            "MIT",
        ),
        ("netsuke.rpm", "SUMMARY", "does not match", metadata["description"], "wrong"),
        ("netsuke.rpm", "DESCRIPTION", "is empty", metadata["description"], ""),
    ]
    diagnostic_format = "error: {}: field {} {}: expected {!r}; actual {!r}"
    actual_diagnostics = list(
        itertools.starmap(diagnostic_format.format, expected_fields)
    )
    assert captured.err.splitlines() == actual_diagnostics, (
        "diagnostics should name each empty or mismatching field and its values"
    )


@pytest.mark.parametrize(
    "copyright_contents",
    [
        pytest.param(None, id="missing-copyright"),
        pytest.param(b"different licence", id="different-copyright"),
    ],
)
def test_main_rejects_missing_or_differing_debian_copyright(
    tmp_path: pathlib.Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    copyright_contents: bytes | None,
) -> None:
    """Reject an absent or differing Debian copyright member."""
    _, _, _, arguments = prepare_inputs(tmp_path, monkeypatch)
    runner = FakePackageCommands(copyright_contents=copyright_contents)

    status = load_validator().main(arguments, runner=runner, launcher=runner.launch)

    captured = capsys.readouterr()
    assert status == 1, "invalid Debian copyright contents should fail"
    outcome = "is missing" if copyright_contents is None else "does not match"
    expected_fingerprint = (
        f"sha256:{hashlib.sha256(LICENCE_CONTENTS).hexdigest()} "
        f"({len(LICENCE_CONTENTS)} bytes)"
    )
    actual_value = (
        "missing"
        if copyright_contents is None
        else (
            f"sha256:{hashlib.sha256(copyright_contents).hexdigest()} "
            f"({len(copyright_contents)} bytes)"
        )
    )
    expected_error = (
        "error: netsuke.deb: field Debian copyright "
        f"{outcome}: expected {expected_fingerprint}; actual {actual_value}\n"
    )
    assert captured.err == expected_error, (
        "copyright diagnostics should report the complete expected and actual values"
    )


@pytest.mark.parametrize(
    "case",
    [
        pytest.param((".deb", 0), id="missing-deb"),
        pytest.param((".rpm", 0), id="missing-rpm"),
        pytest.param((".deb", 1), id="duplicate-deb"),
        pytest.param((".rpm", 1), id="duplicate-rpm"),
    ],
)
def test_main_requires_one_direct_package_of_each_format(
    tmp_path: pathlib.Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    case: tuple[str, int],
) -> None:
    """Reject a missing or duplicate direct package for either format."""
    suffix, extra_count = case
    dist, _, _, arguments = prepare_inputs(tmp_path, monkeypatch)
    original = dist / f"netsuke{suffix}"
    if extra_count == 0:
        original.unlink()
    else:
        for number in range(extra_count):
            (dist / f"copy-{number}{suffix}").write_bytes(b"extra package")

    status = load_validator().main(arguments, runner=FakePackageCommands())

    captured = capsys.readouterr()
    assert status == 1, "ambiguous package formats should fail"
    found_count = extra_count if extra_count == 0 else extra_count + 1
    expected_error = (
        f"error: {dist}: expected exactly one direct {suffix} package, "
        f"found {found_count}\n"
    )
    assert captured.err == expected_error, (
        "package-count diagnostics should name the format and matching-file count"
    )


def test_main_rejects_a_symlink_as_the_only_package_file(
    tmp_path: pathlib.Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    """Reject a package symlink even when it is the sole suffix match."""
    dist, _, _, arguments = prepare_inputs(tmp_path, monkeypatch)
    (dist / "netsuke.deb").unlink()
    (dist / "source.blob").write_bytes(b"not the package")
    (dist / "netsuke.deb").symlink_to("source.blob")

    status = load_validator().main(arguments, runner=FakePackageCommands())

    captured = capsys.readouterr()
    assert status == 1, "a package symlink should fail validation"
    assert (
        "netsuke.deb: expected a regular, non-symlink package file" in captured.err
    ), "symlink diagnostics should name the regular-file requirement"


@pytest.mark.parametrize("tool", ["dpkg-deb", "rpm"])
def test_main_reports_each_missing_package_inspection_tool(
    tmp_path: pathlib.Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    tool: str,
) -> None:
    """Fail clearly when either package inspection executable is unavailable."""
    dist, manifest, licence_file, _ = prepare_inputs(tmp_path, monkeypatch)
    module = load_validator()
    monkeypatch.setattr(
        module.shutil, "which", lambda name: None if name == tool else name
    )

    status = module.main(
        [
            "--dist",
            str(dist),
            "--manifest",
            str(manifest),
            "--package-name",
            "netsuke",
            "--license-file",
            str(licence_file),
        ],
        runner=FakePackageCommands(),
    )

    captured = capsys.readouterr()
    assert status == 1, "missing package tooling should fail"
    assert f"tool {tool!r} was not found on PATH" in captured.err, (
        "missing-tool diagnostics should name the required executable"
    )
