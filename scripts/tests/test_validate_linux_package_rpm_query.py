"""Hold the Linux package validator's RPM argument-vector boundary.

RPM macro-expands both manifest input and pathname operands. These tests make
the validator stage one private, read-only copy and query it through a fixed
operand so neither the CLI's dist path nor arbitrary file contents can reach
the RPM argument vector.
"""

import io
import pathlib
import typing as typ

import pytest
from linux_package_validation_fixtures import (
    DEBIAN_FIELDS,
    RPM_LEAD_MAGIC,
    RPM_PACKAGE_BYTES,
    RPM_TAGS,
    FakePackageCommands,
    expected_rpm_argv,
    load_rpm_copy,
    load_validator,
    prepare_inputs,
    rpm_queries,
)

if typ.TYPE_CHECKING:
    import subprocess


class MutatingPackageCommands(FakePackageCommands):
    """Replace the source package after the first RPM query is answered."""

    def __init__(self, source: pathlib.Path, replacement: bytes) -> None:
        """Configure the source file and its post-query replacement bytes."""
        super().__init__()
        self.source = source
        self.replacement = replacement
        self.has_mutated = False

    def __call__(
        self, argv: list[str], **kwargs: object
    ) -> subprocess.CompletedProcess[bytes]:
        """Answer one query and rewrite the source after the first RPM one."""
        result = super().__call__(argv, **kwargs)
        if "--queryformat" in argv and not self.has_mutated:
            self.source.write_bytes(self.replacement)
            self.has_mutated = True
        return result


def test_main_queries_a_private_read_only_rpm_copy_through_a_fixed_operand(
    tmp_path: pathlib.Path,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    """Query one private, read-only copy through a fixed relative operand."""
    dist, _, _, arguments = prepare_inputs(tmp_path, monkeypatch)
    runner = FakePackageCommands()

    status = load_validator().main(arguments, runner=runner, launcher=runner.launch)

    assert status == 0, "a staged copy of the fake RPM should validate"
    queries = rpm_queries(runner)
    assert [call.argv[4] for call in queries] == [
        "%{PACKAGER}",
        "%{URL}",
        "%{LICENSE}",
        "%{SUMMARY}",
        "%{DESCRIPTION}",
    ], "all five RPM tags should be queried"
    private_directories = {call.cwd for call in queries}
    assert len(private_directories) == 1, "one staging directory serves every query"
    private_directory = private_directories.pop()
    assert private_directory is not None, "RPM queries must run in a private cwd"
    assert private_directory != dist, "the query directory must not be the dist path"
    assert dist not in private_directory.parents, (
        "the staging directory must live outside the dist tree"
    )
    rpm_tool = str(pathlib.Path("/usr/bin/rpm").absolute())
    for call, tag in zip(queries, RPM_TAGS, strict=True):
        assert list(call.argv) == expected_rpm_argv(rpm_tool, tag), (
            "RPM must receive the hardened argv and the fixed operand"
        )
        assert call.cwd_mode == 0o700, "the staging directory must be private"
        assert call.operand_path is not None, "the operand must be recorded"
        assert call.operand_path.name == "package.rpm", (
            "the staged copy must use a macro-free pathname"
        )
        assert call.operand_mode == 0o400, "the staged copy must be read-only"
        assert call.operand_bytes == RPM_PACKAGE_BYTES, (
            "the copy must carry the original package bytes"
        )
    assert not private_directory.exists(), "the staging directory must be removed"


def test_main_queries_one_unchanged_copy_while_the_source_changes(
    tmp_path: pathlib.Path,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    """Keep every query on the first staged bytes when the source is rewritten."""
    dist, _, _, arguments = prepare_inputs(tmp_path, monkeypatch)
    source = dist / "netsuke.rpm"
    replacement = RPM_LEAD_MAGIC + b"rewritten after the first query"
    runner = MutatingPackageCommands(source, replacement)

    status = load_validator().main(arguments, runner=runner, launcher=runner.launch)

    assert status == 0, "the staged copy should keep matching after a source write"
    assert runner.has_mutated, "the fake should rewrite the source mid-validation"
    assert source.read_bytes() == replacement, "the source should hold the new bytes"
    queries = rpm_queries(runner)
    assert [call.operand_bytes for call in queries] == [RPM_PACKAGE_BYTES] * 5, (
        "every query must read the unchanged private copy"
    )
    assert len({call.operand_path for call in queries}) == 1, (
        "every query must use the same staged operand"
    )
    assert queries[0].operand_path != source, (
        "the operand must be the staged copy, not the mutable source"
    )


def test_main_keeps_macro_syntax_and_option_like_names_out_of_rpm_arguments(
    tmp_path: pathlib.Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    """Never pass the dist path, basename or macro syntax to RPM."""
    rpm_name = "-%(touch${IFS}canary)%{NAME}.rpm"
    dist, _, _, arguments = prepare_inputs(
        tmp_path, monkeypatch, dist_name="dist%{DIST}", rpm_name=rpm_name
    )
    runner = FakePackageCommands(rpm_tags={**RPM_TAGS, "PACKAGER": "wrong"})

    status = load_validator().main(arguments, runner=runner, launcher=runner.launch)

    captured = capsys.readouterr()
    assert status == 1, "the differing RPM field should fail validation"
    queries = rpm_queries(runner)
    assert len(queries) == 5, "every RPM tag should still be queried"
    for call in queries:
        rendered = " ".join(call.argv)
        assert call.argv[-1] == "./package.rpm", (
            "RPM must receive the fixed operand after the option terminator"
        )
        assert str(dist) not in rendered, "the dist path must never reach RPM"
        assert rpm_name not in rendered, "the package basename must never reach RPM"
        assert "canary" not in rendered, "macro syntax must never reach RPM"
        assert "-%(touch" not in rendered, (
            "an option-like macro name must not reach RPM"
        )
    assert f"error: {rpm_name}: field PACKAGER does not match" in captured.err, (
        "diagnostics must retain the original package basename"
    )


def test_main_classifies_manifest_like_rpm_content_before_querying_it(
    tmp_path: pathlib.Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    """Reject a textual manifest before any RPM query while Debian runs on."""
    dist, _, _, arguments = prepare_inputs(tmp_path, monkeypatch)
    (dist / "netsuke.rpm").write_bytes(b"%(touch${IFS}canary)\nname: probe\n")
    runner = FakePackageCommands(debian_fields={**DEBIAN_FIELDS, "Maintainer": "wrong"})

    status = load_validator().main(arguments, runner=runner, launcher=runner.launch)

    captured = capsys.readouterr()
    assert status == 1, "manifest-like RPM content should fail validation"
    assert rpm_queries(runner) == [], "no RPM query may receive manifest content"
    rpm_errors = [line for line in captured.err.splitlines() if "netsuke.rpm" in line]
    assert rpm_errors == [
        (
            "error: netsuke.rpm: expected a binary RPM package, "
            "not manifest or foreign content"
        )
    ], "manifest content must produce exactly one classified RPM diagnostic"
    assert "netsuke.deb: field Maintainer does not match" in captured.err, (
        "Debian diagnostics must survive a rejected RPM copy"
    )
    assert any("--fsys-tarfile" in call.argv for call in runner.calls), (
        "the Debian copyright check must still run"
    )
    assert any("--field" in call.argv for call in runner.calls), (
        "the Debian header checks must still run"
    )


def test_staged_rpm_copy_is_removed_after_rejecting_a_manifest(
    tmp_path: pathlib.Path,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    """Clean up the private directory when the lead check rejects its copy."""
    module = load_rpm_copy()
    source = tmp_path / "manifest.rpm"
    source.write_bytes(b"%(touch${IFS}canary)\n")
    created: list[pathlib.Path] = []
    real_directory = module.tempfile.TemporaryDirectory

    def recording_directory(*args: object, **kwargs: object) -> object:
        """Record the private directory before the validator removes it."""
        directory = real_directory(*args, **kwargs)
        created.append(pathlib.Path(directory.name))
        return directory

    monkeypatch.setattr(module.tempfile, "TemporaryDirectory", recording_directory)

    with (
        pytest.raises(module.PackageValidationError),
        module.staged_rpm_copy(source),
    ):
        pytest.fail("manifest content must be rejected before it is used")

    assert len(created) == 1, "one staging directory should be created"
    assert all(not directory.exists() for directory in created), (
        "a rejected staging directory must be removed"
    )


class _FailingCloseSink(io.BytesIO):
    """Simulate a buffered copy sink whose final flush fails on close."""

    @typ.override
    def close(self) -> None:
        """Close normally, then report the buffered flush failure."""
        super().close()
        message = "simulated flush failure"
        raise OSError(message)


def test_write_read_only_copy_classifies_close_time_failures(
    tmp_path: pathlib.Path,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    """Classify a buffered write failure at close as a copy failure."""
    module = load_rpm_copy()
    monkeypatch.setattr(
        module,
        "_create_private_copy",
        lambda destination, package_name: _FailingCloseSink(),
    )

    with pytest.raises(module.PackageValidationError) as excinfo:
        module._write_read_only_copy(
            io.BytesIO(b"package bytes"), tmp_path / "package.rpm", "netsuke.rpm"
        )

    assert excinfo.value.issue is module.PackageValidationIssue.PACKAGE_COPY, (
        "a close-time write failure must keep the copy classification"
    )
    assert "netsuke.rpm: unable to copy package into private staging" in str(
        excinfo.value
    ), "the diagnostic must retain the package basename"
