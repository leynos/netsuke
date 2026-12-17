"""Exercise installed Unix completion failures and bind native macOS installs.

These mutation checks use a private package prefix. Real shell execution in
``build-and-package.yml`` remains the installation evidence for each target.
Run through ``make test-workflow-contracts``.
"""

import os
import shutil
import subprocess  # ruff: ignore[suspicious-subprocess-import] - execute the checked-in verifier.
import typing as typ

import pytest
from composite_action_execution import write_stub
from workflow_loading import (
    PACKAGE_WORKFLOW_PATH,
    REPO_ROOT,
    job_steps,
    load_workflow,
    named_step,
    unique_step_index,
)

if typ.TYPE_CHECKING:
    from pathlib import Path

SCRIPT = REPO_ROOT / ".github/package-validation/verify-installed-shells.sh"
COMPLETIONS = (
    "bash-completion/completions/netsuke",
    "zsh/site-functions/_netsuke",
    "fish/vendor_completions.d/netsuke.fish",
)


def _payload(prefix: Path) -> None:
    """Write minimal functional completions under a package prefix."""
    bodies = (
        (
            # Bash passes the command, current word and previous word to -F.
            '_netsuke() { [[ "$1" == netsuke && "$2" == --he && "$3" == netsuke ]] '
            "|| return 1; COMPREPLY=(--help); }\ncomplete -F _netsuke netsuke\n"
        ),
        (
            "#compdef netsuke\n"
            '_netsuke() { _arguments "--help[Print help]"; }\n_netsuke "$@"\n'
        ),
        'complete -c netsuke -l help -d "Print help"\n',
    )
    for relative, body in zip(COMPLETIONS, bodies, strict=True):
        path = prefix / "share" / relative
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(body, encoding="utf-8")


def _child_environment(home: Path) -> dict[str, str]:
    """Return only the host ``PATH`` and a private ``HOME`` for a child shell."""
    # Inheriting the host environment would leak startup hooks such as
    # `BASH_ENV` into the shells under test, so every child starts here.
    return {"PATH": os.environ.get("PATH", os.defpath), "HOME": str(home)}


def _run(
    prefix: Path, *, discovery_data: Path | None = None
) -> subprocess.CompletedProcess[str]:
    """Run the production completion verifier against the installed prefix."""
    environment = _child_environment(prefix)
    if discovery_data is not None:
        environment["PATH"] = os.pathsep.join((
            str(prefix / "bin"),
            environment["PATH"],
        ))
        environment["NETSUKE_VERIFY_FISH_DISCOVERY"] = "1"
        environment["XDG_DATA_DIRS"] = str(discovery_data)
    return subprocess.run(  # ruff: ignore[subprocess-without-shell-equals-true] - checked-in script.
        ["/bin/sh", str(SCRIPT), "netsuke", str(prefix), "site-functions"],
        check=False,
        capture_output=True,
        text=True,
        timeout=30,
        env=environment,
    )


@pytest.mark.parametrize("missing", COMPLETIONS)
def test_missing_installed_completion_fails(tmp_path: Path, missing: str) -> None:
    """Reject deletion of every required shell payload before shell execution."""
    _payload(tmp_path)
    target = tmp_path / "share" / missing
    target.unlink()
    result = _run(tmp_path)
    assert result.returncode != 0, (
        f"removing {target} must fail package verification, got {result.stdout}"
    )
    assert str(target) in result.stderr, f"missing path absent from {result.stderr!r}"
    assert "package netsuke" in result.stderr, (
        "missing payload diagnostics must name the package and missing file, "
        f"got {result.stderr!r}"
    )


def test_fresh_shells_exercise_installed_completions(tmp_path: Path) -> None:
    """Execute all three installed completion implementations in clean shells."""
    missing = [shell for shell in ("bash", "zsh", "fish") if not shutil.which(shell)]
    if missing:
        pytest.skip(f"native completion execution requires {missing}")
    _payload(tmp_path)
    result = _run(tmp_path)
    assert result.returncode == 0, (
        "valid installed completions must load and offer --help, got "
        f"{result.stdout}{result.stderr}"
    )
    for shell in ("Bash", "Zsh", "Fish"):
        assert f"package netsuke {shell}" in result.stdout, (
            f"the verifier must exercise {shell}, got {result.stdout!r}"
        )
    for relative in COMPLETIONS:
        target = tmp_path / "share" / relative
        original = target.read_text(encoding="utf-8")
        target.write_text("# no completion registration\n", encoding="utf-8")
        broken = _run(tmp_path)
        assert broken.returncode != 0, (
            f"removing registration from {relative} must fail verification, "
            f"got {broken.stdout}{broken.stderr}"
        )
        target.write_text(original, encoding="utf-8")


def test_zsh_setup_echo_cannot_signal_readiness(tmp_path: Path) -> None:
    """Reject the echoed setup command when the interactive child exits early."""
    if not shutil.which("bash") or not shutil.which("zsh"):
        pytest.skip("the startup probe requires Bash and Zsh")
    _payload(tmp_path)
    # Let the parent verify the installed function, then fail only inside ZLE.
    compinit = tmp_path / "share/zsh/site-functions/compinit"
    compinit.write_text(
        "if [[ -o interactive ]]; then exit 1; fi\n"
        "typeset -gA _comps\n_comps[netsuke]=_netsuke\nautoload -Uz _netsuke\n",
        encoding="utf-8",
    )
    result = _run(tmp_path)
    assert result.returncode != 0, "a dead interactive shell must fail the probe"
    assert "Zsh completion initialization failed" in result.stderr, (
        f"the echoed setup must not start a completion request: {result.stderr}"
    )


def test_macos_installs_and_exercises_its_built_package() -> None:
    """Install the produced package before provenance recording and upload."""
    steps = job_steps(load_workflow(PACKAGE_WORKFLOW_PATH), "build")
    name = "Install and exercise macOS package"
    step = named_step(steps, name)
    assert step["if"] == "inputs.platform == 'macos'", (
        "both native macOS lanes must install their package"
    )
    assert "continue-on-error" not in step, "install checks must fail the lane"
    assert step["env"] == {"PKG_PATH": "${{ steps.package_macos.outputs.pkg-path }}"}, (
        "the installer must consume the package built in this job"
    )
    indexes = [
        unique_step_index(steps, item)
        for item in (
            "Build macOS installer package",
            name,
            "Record producer provenance",
            "Upload macOS artefacts",
        )
    ]
    assert indexes == sorted(indexes), (
        "macOS installation and use must precede artefact handoff"
    )


@pytest.mark.parametrize("compressed", [False, True])
@pytest.mark.parametrize("prefix", ["usr", "usr/local"])
def test_missing_manual_page_fails_despite_ambient_lookup(
    tmp_path: Path, *, compressed: bool, prefix: str
) -> None:
    """Remove a Linux or macOS manual while an unrelated lookup still succeeds."""
    installed = tmp_path / prefix
    suffix = ".gz" if compressed else ""
    manual = installed / f"share/man/man1/netsuke.1{suffix}"
    manual.parent.mkdir(parents=True)
    manual.write_text("installed manual", encoding="utf-8")
    bin_dir = tmp_path / "bin"
    bin_dir.mkdir()
    man = bin_dir / "man"
    man.write_text(
        '#!/bin/sh\n[ "$1" = -w ] && [ "$2" = netsuke ] || exit 2\n'
        f"printf '%s\\n' '{manual}'\n",
        encoding="utf-8",
    )
    man.chmod(0o755)
    script = SCRIPT.with_name("verify-installed-manpage.sh")

    def run() -> subprocess.CompletedProcess[str]:
        """Resolve the manual through the same process boundary as installation."""
        return subprocess.run(  # ruff: ignore[subprocess-without-shell-equals-true] - checked-in verifier.
            ["/bin/sh", str(script), "netsuke", str(installed)],
            check=False,
            capture_output=True,
            text=True,
            timeout=30,
            env={"PATH": str(bin_dir)},
        )

    valid = run()
    assert valid.returncode == 0, (
        f"the installed manual must pass before mutation, got {valid.stderr}"
    )
    manual.unlink()
    broken = run()
    assert broken.returncode != 0, "removing the installed manual must fail"
    assert "package netsuke is missing manual page" in broken.stderr, (
        "the failure must name the package and missing manual affordance, got "
        f"{broken.stderr!r}"
    )


def _installed_bytes(prefix: Path) -> dict[Path, bytes]:
    """Capture the manual and all shell payloads for a restoration check."""
    files = ("man/man1/netsuke.1.gz", *COMPLETIONS)
    paths = (prefix / "share" / name for name in files)
    return {path: path.read_bytes() for path in paths}


@pytest.mark.parametrize("accept_broken", [False, True])
def test_removals_restore_each_payload(tmp_path: Path, *, accept_broken: bool) -> None:
    """Restore installed files even when a verifier accepts a broken package."""
    _payload(tmp_path)
    manual = tmp_path / "share/man/man1/netsuke.1.gz"
    manual.parent.mkdir(parents=True)
    manual.write_bytes(b"manual")
    original = _installed_bytes(tmp_path)
    probe = SCRIPT.with_name("verify-installed-removals.sh")
    for helper in (probe, SCRIPT, SCRIPT.with_name("verify-installed-manpage.sh")):
        shutil.copyfile(helper, tmp_path / helper.name)
    if accept_broken:
        (tmp_path / SCRIPT.name).write_text("exit 0\n", encoding="utf-8")
    result = subprocess.run(  # ruff: ignore[subprocess-without-shell-equals-true] - private installation.
        ["/bin/sh", str(tmp_path / probe.name), str(tmp_path), "site-functions"],
        env=_child_environment(tmp_path),
        capture_output=True,
        text=True,
        timeout=30,
        check=False,
    )
    assert _installed_bytes(tmp_path) == original, (
        "every removed payload must be restored byte for byte"
    )
    if accept_broken:
        assert result.returncode != 0, "an ineffective verifier must fail"
        assert "accepted removal" in result.stderr, (
            f"an ineffective verifier must fail the lane: {result}"
        )
    else:
        assert result.returncode == 0, f"installed mutations failed: {result}"
        for path in original:
            assert f"rejected removal of {path}" in result.stdout, (
                f"no removal evidence for {path}"
            )


class ArchiveStartup(typ.NamedTuple):
    """Describe one shell invocation and the script it should load."""

    shell: str
    options: list[str]
    command: str
    relative: str
    body: str
    check: str


@pytest.mark.parametrize(
    "startup",
    [
        ArchiveStartup(
            "bash",
            ["--noprofile", "--norc", "-c"],
            'source "$HOME/netsuke/completions/bash/netsuke"',
            "bash/netsuke",
            "complete -W build netsuke",
            "complete -p netsuke",
        ),
        ArchiveStartup(
            "zsh",
            ["-f", "-c"],
            'fpath=("$HOME/netsuke/completions/zsh" $fpath)',
            "zsh/_netsuke",
            "#compdef netsuke\n_arguments '--help[Help]'",
            "autoload -Uz compinit && compinit && [[ ${_comps[netsuke]} == _netsuke ]]",
        ),
        ArchiveStartup(
            "fish",
            ["--no-config", "-c"],
            'source "$HOME/netsuke/completions/fish/netsuke.fish"',
            "fish/netsuke.fish",
            "complete -c netsuke -l help",
            "complete -c netsuke | string match -q '*netsuke*'",
        ),
        ArchiveStartup(
            "pwsh",
            ["-NoProfile", "-NonInteractive", "-Command"],
            '. "$HOME/netsuke/completions/powershell/_netsuke.ps1"',
            "powershell/_netsuke.ps1",
            "$loaded = 1",
            "if ($loaded -ne 1) { exit 1 }",
        ),
    ],
)
def test_archive_startup_outside_extraction_directory(
    tmp_path: Path,
    startup: ArchiveStartup,
) -> None:
    """Load the archived script from a shell started outside its directory."""
    shell, options, command, relative, body, check = startup
    guide = (REPO_ROOT / "docs/users-guide.md").read_text(encoding="utf-8")
    assert f"`{command}`" in guide, f"the guide must document {command}"
    if os.name == "nt" or not shutil.which(shell):
        pytest.skip(f"requires a Unix home directory and {shell}")
    script = tmp_path / "netsuke/completions" / relative
    script.parent.mkdir(parents=True)
    script.write_text(body + "\n", encoding="utf-8")
    work = tmp_path / "work"
    work.mkdir()
    result = subprocess.run(  # ruff: ignore[subprocess-without-shell-equals-true] - fixed commands only.
        [shell, *options, f"{command}; {check}"],
        cwd=work,
        env=_child_environment(tmp_path),
        capture_output=True,
        text=True,
        timeout=180,
        check=False,
    )
    assert result.returncode == 0, f"{shell} failed to load {relative}: {result}"


def test_manual_lookup_outside_the_payload_fails(tmp_path: Path) -> None:
    """Reject an ambient manual even when the packaged page also exists."""
    manual = tmp_path / "share/man/man1/netsuke.1"
    manual.parent.mkdir(parents=True)
    manual.write_bytes(b"packaged")
    other = tmp_path / "ambient.1"
    other.write_bytes(b"ambient")
    man = tmp_path / "man"
    man.write_text(f"#!/bin/sh\necho '{other}'\n", encoding="utf-8")
    man.chmod(0o755)
    result = subprocess.run(  # ruff: ignore[subprocess-without-shell-equals-true] - checked-in verifier.
        [
            "/bin/sh",
            str(SCRIPT.with_name("verify-installed-manpage.sh")),
            "netsuke",
            str(tmp_path),
        ],
        env={"PATH": str(tmp_path)},
        capture_output=True,
        text=True,
        check=False,
        timeout=30,
    )
    assert result.returncode != 0, "an unrelated manual must fail verification"
    assert "resolved outside its payload" in result.stderr, result.stderr
    assert str(other) in result.stderr, "the rejected lookup must name the other manual"


def test_fish_discovery_requires_a_searchable_vendor_path(tmp_path: Path) -> None:
    """Distinguish a working explicit import from automatic vendor discovery."""
    if not all(shutil.which(name) for name in ("bash", "zsh", "fish")):
        pytest.skip("completion discovery requires Bash, Zsh and Fish")
    _payload(tmp_path)
    # Fish only autoloads vendor completions for commands it can find on PATH.
    command = tmp_path / "bin/netsuke"
    command.parent.mkdir()
    write_stub(command, "#!/bin/sh\nexit 1\n")
    explicit = _run(tmp_path)
    assert explicit.returncode == 0, f"explicit import failed: {explicit}"
    for visible in (False, True):
        data = tmp_path / ("share" if visible else "empty")
        result = _run(tmp_path, discovery_data=data)
        assert (result.returncode == 0) == visible, result
        if not visible:
            assert "Fish completion did not complete" in result.stderr, result
