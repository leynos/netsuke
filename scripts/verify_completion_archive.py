#!/usr/bin/env -S uv run --script
# /// script
# requires-python = ">=3.14"
# dependencies = ["cyclopts>=4.25.3,<5", "cuprum>=0.1.0,<0.2.0"]
# ///
"""Exercise the final archive and cargo-binstall's selection of its binary.

Only build-and-package calls this adapter. It serves the candidate archive on
loopback because an unpublished version has no public release URL. The real
manifest and cargo-binstall metadata still select the binary, with compilation
and quick-install disabled so neither can hide a broken archive.
"""

import asyncio
import contextlib
import functools
import http.server
import itertools
import shutil
import tarfile
import tempfile
import threading
import typing as typ
from pathlib import Path

from cuprum import ExecutionContext, Program, ProgramCatalogue, sh
from cuprum.catalogue import ProjectSettings
from package_completions import COMPLETIONS
from release_binstall_sidecar import verify_sidecar
from release_consumer_archive_policy import MAX_MEMBER_BYTES, MAX_TOTAL_BYTES
from release_digest_files import digest_of_file

from cyclopts import App

if typ.TYPE_CHECKING:
    import collections.abc as cabc

app = App()
ELVISH_IMPORT = "eval (slurp < $E:HOME/netsuke/completions/elvish/netsuke.elv)"


def _validate_members(
    archive: Path, members: list[tarfile.TarInfo], required: set[str]
) -> None:
    """Check the complete archive inventory before writing any member.

    Raises
    ------
    ValueError
        If member names, types, or byte counts violate the package contract.
    """
    names = [entry.name for entry in members]
    if set(names) != required or len(names) != len(required):
        detail = (
            f"{archive.name}: missing {required - set(names)}, "
            f"unexpected {set(names) - required}"
        )
        raise ValueError(detail)
    _validate_payload_sizes(archive, members)


def _validate_payload_sizes(archive: Path, members: list[tarfile.TarInfo]) -> None:
    """Bound extraction to non-empty regular files within the smoke budgets.

    Raises
    ------
    ValueError
        If the package exceeds a limit or contains a non-file member.
    """
    if sum(entry.size for entry in members) > MAX_TOTAL_BYTES:
        detail = f"{archive.name}: archive exceeds the payload byte budget"
        raise ValueError(detail)
    for entry in members:
        if not entry.isfile() or not 0 < entry.size <= MAX_MEMBER_BYTES:
            detail = f"{archive.name}: invalid payload {entry.name}"
            raise ValueError(detail)


def unpack_archive(archive: Path, destination: Path, binary_name: str) -> Path:
    """Verify the sidecar and extract the six exact, non-empty regular members.

    Returns
    -------
    Path
        The extracted executable, with its executable permissions restored.
    """
    digest = verify_sidecar(archive, archive.with_name(f"{archive.name}.sha256"))
    required = {binary_name, *COMPLETIONS}
    with tarfile.open(archive, "r:gz") as package:
        members = list(itertools.islice(package, len(required) + 1))
        _validate_members(archive, members, required)
        package.extractall(destination, members=members, filter="data")
    binary = destination / binary_name
    binary.chmod(0o755)
    print(f"PASS: {archive.name} SHA-256 {digest}")
    return binary


async def _run_command(arguments: list[str], workdir: Path) -> None:
    """Run an allowlisted tool under a five-minute deadline with streamed output.

    Raises
    ------
    RuntimeError
        If the selected tool exits unsuccessfully.
    """
    program = Program(arguments[0])
    catalogue = ProgramCatalogue(
        projects=(
            ProjectSettings(
                name="archive-install-check",
                programs=(program,),
                documentation_locations=(),
                noise_rules=(),
            ),
        )
    )
    command = sh.make(program, catalogue=catalogue)(*arguments[1:])
    async with asyncio.timeout(300):
        result = await command.run(
            capture=False, echo=True, context=ExecutionContext(cwd=workdir)
        )
    if result.exit_code:
        detail = (
            f"Archive installation check failed with {result.exit_code}: {arguments[0]}"
        )
        raise RuntimeError(detail)


def run_command(arguments: list[str], workdir: Path) -> None:
    """Run one bounded tool synchronously, propagating its failure."""
    asyncio.run(_run_command(arguments, workdir))


@contextlib.contextmanager
def archive_server(archive: Path) -> cabc.Iterator[str]:
    """Serve the candidate directory only on loopback and join the owned thread.

    Yields
    ------
    str
        The loopback URL at the kernel-assigned port.
    """
    with tempfile.TemporaryDirectory(prefix="netsuke-archive-server-") as temporary:
        directory = Path(temporary)
        shutil.copyfile(archive, directory / archive.name)
        sidecar = archive.with_name(f"{archive.name}.sha256")
        shutil.copyfile(sidecar, directory / sidecar.name)
        handler = functools.partial(
            http.server.SimpleHTTPRequestHandler, directory=str(directory)
        )
        with http.server.ThreadingHTTPServer(("127.0.0.1", 0), handler) as server:
            worker = threading.Thread(target=server.serve_forever, daemon=True)
            worker.start()
            try:
                yield f"http://127.0.0.1:{server.server_port}"
            finally:
                server.shutdown()
                worker.join(timeout=5)


def install_binstall(archive: Path, root: Path, target: str, manifest: Path) -> Path:
    """Install the exact candidate through cargo-binstall and return its binary.

    The archive URL is the sole metadata override. The manifest's binary layout
    and format remain effective, so a change breaking normal installs fails here.

    Returns
    -------
    Path
        The executable selected and installed by cargo-binstall.

    Raises
    ------
    RuntimeError
        If Cargo is unavailable or the installation fails.
    """
    cargo = shutil.which("cargo")
    if cargo is None:
        detail = "cargo is required to exercise cargo-binstall"
        raise RuntimeError(detail)
    with archive_server(archive) as url:
        run_command(
            [
                cargo,
                "binstall",
                "netsuke-build",
                "--manifest-path",
                str(manifest),
                "--targets",
                target,
                "--pkg-url",
                f"{url}/{archive.name}",
                "--strategies",
                "crate-meta-data",
                "--no-confirm",
                "--disable-telemetry",
                "--no-discover-github-token",
                "--install-path",
                str(root),
                "--allow-insecure-http",
                "--no-track",
            ],
            manifest.parent,
        )
    return root / ("netsuke.exe" if "windows" in target else "netsuke")


def exercise_elvish(directory: Path, guide: Path) -> None:
    """Load the documented Elvish archive route and require a build completion.

    Raises
    ------
    ValueError
        If the guide no longer documents the exercised import.
    RuntimeError
        If a required tool is absent or the completion probe fails.
    """
    if f"`{ELVISH_IMPORT}`" not in guide.read_text(encoding="utf-8"):
        detail = "The Elvish archive check must match the users' guide import"
        raise ValueError(detail)
    elvish = shutil.which("elvish")
    if elvish is None:
        detail = "elvish is required for archive completion validation"
        raise RuntimeError(detail)
    recorder = shutil.which("script")
    if recorder is None:
        detail = "script is required to exercise the interactive Elvish editor"
        raise RuntimeError(detail)
    program = (
        ELVISH_IMPORT
        + """
var candidates = [($edit:completion:arg-completer[netsuke] netsuke bu)]
if (not (has-value [(each {|c| put $c[stem] } $candidates)] build)) {
    fail 'archive Elvish completion does not offer build'
}
"""
    )
    # Elvish exposes edit: only with an attached terminal. The fixed command
    # contains no interpolated paths or input. Its RC exits before any prompt.
    home = directory / "probe-home"
    shutil.copytree(directory / "completions", home / "netsuke/completions")
    probe = home / "archive-probe.elv"
    probe.write_text(
        "try {\nset E:HOME = (pwd)\n"
        + program
        + "\nexit 0\n} catch e {\nput $e\nexit 1\n}\n",
        encoding="utf-8",
    )
    run_command(
        [recorder, "-q", "-e", "-c", "elvish --rc archive-probe.elv", "/dev/null"],
        home,
    )


@app.default
def main(
    *,
    archive: Path,
    target: str,
    manifest: Path,
    native: bool = False,
) -> None:
    """Verify the built archive, binstall installation, and selected native routes."""
    archive = archive.resolve(strict=True)
    manifest = manifest.resolve(strict=True)
    binary_name = "netsuke.exe" if "windows" in target else "netsuke"
    with tempfile.TemporaryDirectory(prefix="netsuke-archive-install-") as temporary:
        root = Path(temporary)
        standalone = unpack_archive(archive, root / "standalone", binary_name)
        installed = install_binstall(archive, root / "binstall", target, manifest)
        if digest_of_file(installed) != digest_of_file(standalone):
            detail = f"{archive.name}: cargo-binstall installed different binary bytes"
            raise ValueError(detail)
        if native:
            for binary in (standalone, installed):
                run_command([str(binary), "--version"], root)
        if target == "x86_64-unknown-linux-gnu":
            exercise_elvish(standalone.parent, manifest.parent / "docs/users-guide.md")
    print(f"PASS: {archive.name} standalone payload and cargo-binstall installation")


if __name__ == "__main__":
    app()
