"""Load definitions and execute the resolver for the toolchain data-flow tests.

The core data-flow tests and the negative-control suite share this loading and
execution seam. It is a support module, not a test module, so pytest does not
collect the helpers or discover the tests twice.

Run via ``make test-workflow-contracts``.
"""

import os
import typing as typ

import yaml
from toolchain_contract_types import Rendered, RenderOptions, RenderRequest
from toolchain_renderers import (
    RendererCommandError,
    renderer_scripts,
    run_bash,
    stage_workspace,
)
from workflow_loading import REPO_ROOT, WORKFLOW_DIR, load_workflow

if typ.TYPE_CHECKING:
    import pathlib

ACTION_DIR = REPO_ROOT / ".github" / "actions"
WORKFLOW_SUFFIXES = {".yml", ".yaml"}
ACTIONS = ("resolve-toolchain", "linux-gate-cache", "windows-gate-cache")

CHANNEL_A = "nightly-2030-01-02"
CHANNEL_B = "nightly-2031-03-04"

#: Destination scope each renderer writes to.
SCOPES = {
    "linux": "output",
    "coverage": "env",
    "netsukefile": "env",
    "windows-gate": "output",
    "windows-lint": "output",
    "windows-smoke": "output",
}


def workflow_names(directory: pathlib.Path) -> tuple[str, ...]:
    """Return the workflow file names in ``directory``."""
    return tuple(
        sorted(
            path.name
            for path in directory.iterdir()
            if path.suffix in WORKFLOW_SUFFIXES
        )
    )


WORKFLOWS = workflow_names(WORKFLOW_DIR)


def load_definitions(workflow_dir: pathlib.Path | None = None) -> dict[str, object]:
    """Load every workflow and composite action the checks read."""
    directory = workflow_dir or WORKFLOW_DIR
    definitions: dict[str, object] = {
        name: load_workflow(directory / name) for name in workflow_names(directory)
    }
    for name in ACTIONS:
        text = (ACTION_DIR / name / "action.yml").read_text(encoding="utf-8")
        definitions[name] = yaml.safe_load(text)
    return definitions


def resolver_script(definitions: dict[str, object]) -> str:
    """Return the resolver action's shell body."""
    action = typ.cast("dict[str, object]", definitions["resolve-toolchain"])
    runs = typ.cast("dict[str, object]", action["runs"])
    steps = typ.cast("list[dict[str, object]]", runs["steps"])
    return next(str(step["run"]) for step in steps if "run" in step)


def run_resolver(
    root: pathlib.Path, definitions: dict[str, object], channel: str
) -> str:
    """Run the resolver against ``channel`` and return its exported value."""
    stage_workspace(root)
    (root / "rust-toolchain.toml").write_text(
        f'[toolchain]\nchannel = "{channel}"\n', encoding="utf-8"
    )
    (root / "scripts").mkdir(parents=True, exist_ok=True)
    reader = (REPO_ROOT / "scripts" / "read-toolchain-channel.sh").read_text(
        encoding="utf-8"
    )
    (root / "scripts" / "read-toolchain-channel.sh").write_text(
        reader, encoding="utf-8"
    )
    github_env = root / "github-env"
    github_env.write_text("", encoding="utf-8")
    completed = run_bash(
        resolver_script(definitions),
        root,
        {
            "PATH": os.environ.get("PATH", ""),
            "HOME": str(root),
            "GITHUB_ENV": str(github_env),
        },
        check=False,
    )
    exported: dict[str, str] = {}
    for line in github_env.read_text(encoding="utf-8").splitlines():
        name, separator, value = line.partition("=")
        if separator:
            exported[name] = value
    if completed.returncode != 0:
        raise RendererCommandError(
            completed.returncode, completed.stdout, completed.stderr
        )
    return exported["NETSUKE_RUST_TOOLCHAIN"]


def reparse(text: str) -> object:
    """Parse a mutated workflow or action fixture afresh."""
    return yaml.safe_load(text)


def render_request(
    definitions: dict[str, object],
    channel: str,
    *,
    scripts: dict[str, str] | None = None,
    options: RenderOptions | None = None,
) -> RenderRequest:
    """Build a render request, including the Windows composite definition."""
    options = options or RenderOptions()
    windows_action = (
        options.windows_action
        if options.windows_action is not None
        else definitions["windows-gate-cache"]
    )
    return RenderRequest(
        channel=channel,
        scripts=scripts if scripts is not None else renderer_scripts(definitions),
        windows_action=windows_action,
        options=options,
    )


def rendered_value(rendered: dict[str, Rendered], renderer: str, name: str) -> str:
    """Return one renderer value from its declared destination scope."""
    return rendered[renderer].value(name, SCOPES[renderer])
