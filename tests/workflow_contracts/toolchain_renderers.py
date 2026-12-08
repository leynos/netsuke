"""Execute the real cache-key renderers against a temporary workspace.

The workflows render cache keys from shell bodies, not from a declaration, so
the only way to prove a prefix follows ``rust-toolchain.toml`` is to run the
body twice with different channels. These helpers stage a workspace holding
exactly the files the renderers hash, execute a body read from the workflow or
composite action, and decode the ``GITHUB_OUTPUT`` or ``GITHUB_ENV`` writes.

Run via ``make test-workflow-contracts``.
"""

import dataclasses
import os
import subprocess  # ruff: ignore[suspicious-subprocess-import] - the renderer bodies are the subject.
import typing as typ

from toolchain_data_flow import action_steps, first_job, job_steps, named_step

if typ.TYPE_CHECKING:
    import collections.abc as cabc
    import pathlib


class RendererError(RuntimeError):
    """A renderer body could not be found or did not succeed."""

    def __init__(self, detail: str) -> None:
        """Record the failure detail."""
        self.detail = detail
        super().__init__(detail)


class RendererMissingError(RendererError):
    """A named renderer step or body is absent."""

    def __init__(self, detail: str) -> None:
        """Record which renderer is missing."""
        super().__init__(f"missing renderer body: {detail}")


class RendererCommandError(RendererError):
    """A renderer body exited non-zero; keep its output for the report."""

    def __init__(self, returncode: int, stdout: str, stderr: str) -> None:
        """Record the exit status and captured streams."""
        self.returncode = returncode
        self.stdout = stdout
        self.stderr = stderr
        super().__init__(
            f"renderer command failed with {returncode}\n"
            f"stdout:\n{stdout}\nstderr:\n{stderr}"
        )


@dataclasses.dataclass(frozen=True, slots=True)
class RenderOptions:
    """Optional inputs shared by the renderer execution helpers.

    Attributes
    ----------
    script
        A renderer body to run instead of the one in ``scripts``. The
        mutation controls use this to execute a rewritten body.
    overrides
        File contents replacing the staged workspace defaults, so a case can
        change one hashed source without touching the rest.
    extra
        Additional environment entries, used to prove an unread value does
        not move a key.
    """

    script: str | None = None
    overrides: dict[str, str] | None = None
    extra: dict[str, str] | None = None


#: Minimal contents for every file a renderer hashes. The values are irrelevant
#: to the channel check; only their bytes matter to the source hash.
STAGED_FILES: typ.Final[dict[str, str]] = {
    "Cargo.lock": "version = 4\n",
    "rust-toolchain.toml": '[toolchain]\nchannel = "nightly-2030-01-02"\n',
    "dylint.toml": "[workspace]\n",
    ".github/workflows/ci.yml": "name: CI\n",
    ".github/workflows/ci-windows.yml": "name: Windows\n",
    ".github/workflows/netsukefile-test.yml": "name: Netsukefile\n",
    ".github/actions/linux-gate-cache/action.yml": "name: linux\n",
    ".github/actions/windows-gate-cache/action.yml": "name: windows\n",
}


def stage_workspace(
    root: pathlib.Path, overrides: dict[str, str] | None = None
) -> None:
    """Write the renderer-hashed files beneath ``root``."""
    contents = {**STAGED_FILES, **(overrides or {})}
    for relative, text in contents.items():
        path = root / relative
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text, encoding="utf-8")


def _parse_assignments(path: pathlib.Path) -> dict[str, str]:
    """Decode a ``NAME=value`` file, ignoring blank or malformed lines."""
    decoded: dict[str, str] = {}
    for line in path.read_text(encoding="utf-8").splitlines():
        name, separator, value = line.partition("=")
        if separator:
            decoded[name] = value
    return decoded


def run_bash(
    script: str,
    root: pathlib.Path,
    environment: dict[str, str],
    *,
    check: bool = True,
) -> subprocess.CompletedProcess[str]:
    """Run one shell body and surface captured output when it fails.

    Parameters
    ----------
    script
        The shell body to run.
    root
        Working directory for the body.
    environment
        The complete child environment.
    check
        Raise on a non-zero status when true; return the process when false.

    Returns
    -------
    subprocess.CompletedProcess[str]
        The completed process, with captured stdout and stderr.

    Raises
    ------
    RendererCommandError
        If the body exits non-zero while ``check`` is true.
    """
    try:
        return subprocess.run(  # ruff: ignore[subprocess-without-shell-equals-true] - a fixed argument list, never a shell string.
            ["bash", "-c", script],  # ruff: ignore[start-process-with-partial-path] - resolved from the fixed PATH.
            cwd=root,
            env=environment,
            check=check,
            capture_output=True,
            text=True,
        )
    except subprocess.CalledProcessError as error:
        raise RendererCommandError(
            error.returncode, error.stdout or "", error.stderr or ""
        ) from error


def _run(
    script: str,
    root: pathlib.Path,
    environment: dict[str, str],
    extra: dict[str, str] | None = None,
) -> dict[str, str]:
    """Run one renderer body and decode the file it appends to."""
    output = root / "github-output"
    output.write_text("", encoding="utf-8")
    env_file = root / "github-env"
    env_file.write_text("", encoding="utf-8")
    env = {
        "PATH": os.environ.get("PATH", ""),
        "HOME": str(root),
        "GITHUB_OUTPUT": str(output),
        "GITHUB_ENV": str(env_file),
        **environment,
        **(extra or {}),
    }
    run_bash(script, root, env)
    return {**_parse_assignments(env_file), **_parse_assignments(output)}


def _render(
    root: pathlib.Path,
    channel: str,
    options: RenderOptions | None,
    environment: dict[str, str],
) -> dict[str, str]:
    """Run one renderer body with the channel and lane environment."""
    options = options or RenderOptions()
    if options.script is None:
        raise RendererMissingError("render")
    return _run(
        options.script,
        root,
        {"NETSUKE_RUST_TOOLCHAIN": channel, **environment},
        options.extra,
    )


def _render_linux_like(
    root: pathlib.Path,
    channel: str,
    options: RenderOptions | None,
    image: str,
) -> dict[str, str]:
    """Run a Linux renderer for one runner image."""
    return _render(
        root,
        channel,
        options,
        {
            "RUNNER_OS": "Linux",
            "RUNNER_ARCH": "X64",
            "RUNNER_ENVIRONMENT": "github-hosted",
            "NETSUKE_RUNNER_IMAGE": image,
            "IS_TRUNK_PUSH": "true",
        },
    )


def render_linux(
    root: pathlib.Path,
    channel: str,
    options: RenderOptions | None = None,
) -> dict[str, str]:
    """Render the Linux gate's cache keys for ``channel``."""
    return _render_linux_like(root, channel, options, "ubuntu2404")


def render_coverage(
    root: pathlib.Path,
    channel: str,
    options: RenderOptions | None = None,
) -> dict[str, str]:
    """Render the coverage lane's Cargo download-store key."""
    return _render_linux_like(root, channel, options, "ubuntu2404")


def render_netsukefile(
    root: pathlib.Path,
    channel: str,
    options: RenderOptions | None = None,
) -> dict[str, str]:
    """Render the Netsukefile compatibility lane's cache keys."""
    return _render_linux_like(root, channel, options, "ubuntu2204")


def render_windows(
    root: pathlib.Path,
    channel: str,
    profile: str,
    options: RenderOptions | None = None,
) -> dict[str, str]:
    """Render one Windows cache profile's keys for ``channel``."""
    return _render(
        root,
        channel,
        options,
        {
            "RUNNER_OS": "Windows",
            "RUNNER_ARCH": "X64",
            "RUNNER_ENVIRONMENT": "github-hosted",
            "PROFILE": profile,
            "IS_TRUNK_PUSH": "true",
            "GITHUB_SHA": "a" * 40,
        },
    )


def renderer_scripts(definitions: cabc.Mapping[str, object]) -> dict[str, str]:
    """Extract every renderer body from its loaded definition."""
    linux = named_step(
        action_steps(definitions["linux-gate-cache"]), "Render cache keys"
    )
    windows = named_step(
        action_steps(definitions["windows-gate-cache"]), "Render cache keys"
    )
    coverage_document = definitions["coverage-main.yml"]
    coverage = named_step(
        job_steps(coverage_document, first_job(coverage_document)) or [],
        "Render cache key",
    )
    netsukefile_document = definitions["netsukefile-test.yml"]
    netsukefile = named_step(
        job_steps(netsukefile_document, first_job(netsukefile_document)) or [],
        "Render cache keys",
    )
    return {
        "linux": str(linux.get("run", "")) if linux else "",
        "windows-gate": str(windows.get("run", "")) if windows else "",
        "windows-lint": str(windows.get("run", "")) if windows else "",
        "windows-smoke": str(windows.get("run", "")) if windows else "",
        "coverage": str(coverage.get("run", "")) if coverage else "",
        "netsukefile": str(netsukefile.get("run", "")) if netsukefile else "",
    }


def render_all(
    root: pathlib.Path,
    channel: str,
    scripts: cabc.Mapping[str, str],
    options: RenderOptions | None = None,
) -> dict[str, dict[str, str]]:
    """Render every cache family for one channel and workspace."""
    options = options or RenderOptions()
    stage_workspace(
        root,
        {
            "rust-toolchain.toml": f'[toolchain]\nchannel = "{channel}"\n',
            **(options.overrides or {}),
        },
    )

    def body(name: str) -> RenderOptions:
        """Return the options for one renderer body and the shared extras."""
        return RenderOptions(script=scripts[name], extra=options.extra)

    return {
        "linux": render_linux(root, channel, body("linux")),
        "coverage": render_coverage(root, channel, body("coverage")),
        "netsukefile": render_netsukefile(root, channel, body("netsukefile")),
        "windows-gate": render_windows(root, channel, "gate", body("windows-gate")),
        "windows-lint": render_windows(root, channel, "lint", body("windows-lint")),
        "windows-smoke": render_windows(root, channel, "smoke", body("windows-smoke")),
    }
