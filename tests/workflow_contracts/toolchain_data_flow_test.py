"""Prove the workflow toolchain plumbing follows rust-toolchain.toml.

Every check here evaluates data flow rather than comparing a workflow literal
with the file's current channel. The fixture matrix runs the resolver with two
different channels, renders every cache family for each, and requires the
selected input and each key prefix to follow the channel that was supplied.
The negative controls mutate copies of the real definitions and require the
named violation, so a checker that stopped detecting the defect cannot pass.

Run via ``make test-workflow-contracts``.
"""

import os
import subprocess  # ruff: ignore[suspicious-subprocess-import] - the resolver body is the subject.
import typing as typ

import pytest
import yaml
from release_mutation_support import replace_once
from toolchain_data_flow import (
    Violation,
    check_rendered,
    check_renderer_wiring,
    check_restore_wiring,
    check_toolchain_jobs,
    check_windows_cache_inputs,
    violations,
)
from toolchain_renderers import (
    RenderOptions,
    render_all,
    renderer_scripts,
    stage_workspace,
)
from workflow_loading import REPO_ROOT, WORKFLOW_DIR, load_workflow

if typ.TYPE_CHECKING:
    import pathlib

ACTION_DIR = REPO_ROOT / ".github" / "actions"
WORKFLOWS = (
    "ci.yml",
    "ci-default-features.yml",
    "ci-windows.yml",
    "ci-macos.yml",
    "coverage-main.yml",
    "netsukefile-test.yml",
    "release.yml",
    "build-and-package.yml",
)
ACTIONS = ("resolve-toolchain", "linux-gate-cache", "windows-gate-cache")

CHANNEL_A = "nightly-2030-01-02"
CHANNEL_B = "nightly-2031-03-04"

#: Source-to-key pairs that must change with Cargo.lock while the prefix does
#: not: the source hash is in the key, and the lane-plus-channel prefix is not.
SOURCE_KEY_PAIRS = (
    ("linux", "registry-prefix", "registry"),
    ("coverage", "CARGO_CACHE_PREFIX", "CARGO_CACHE_KEY"),
    ("netsukefile", "CARGO_CACHE_PREFIX", "CARGO_CACHE_KEY"),
    ("windows-gate", "registry-prefix", "registry"),
    ("windows-lint", "registry-prefix", "registry"),
)


def load_definitions() -> dict[str, object]:
    """Load every workflow and composite action the checks read."""
    definitions: dict[str, object] = {
        name: load_workflow(WORKFLOW_DIR / name) for name in WORKFLOWS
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
    subprocess.run(  # ruff: ignore[subprocess-without-shell-equals-true] - a fixed argument list, never a shell string.
        ["bash", "-c", resolver_script(definitions)],  # ruff: ignore[start-process-with-partial-path] - resolved from the fixed PATH.
        cwd=root,
        env={
            "PATH": os.environ.get("PATH", ""),
            "HOME": str(root),
            "GITHUB_ENV": str(github_env),
        },
        check=True,
        capture_output=True,
        text=True,
    )
    exported = {}
    for line in github_env.read_text(encoding="utf-8").splitlines():
        name, separator, value = line.partition("=")
        if separator:
            exported[name] = value
    return exported["NETSUKE_RUST_TOOLCHAIN"]


@pytest.mark.parametrize("channel", [CHANNEL_A, CHANNEL_B])
def test_every_input_follows_the_resolved_channel(
    tmp_path: pathlib.Path, channel: str
) -> None:
    """Both channels flow into every input, not merely today's pin."""
    definitions = load_definitions()
    assert run_resolver(tmp_path, definitions, channel) == channel, (
        "the resolver must export the channel the file declares"
    )
    rendered = render_all(tmp_path, channel, renderer_scripts(definitions))
    found = violations(definitions, rendered, channel)
    assert not found, f"the toolchain data flow must follow {channel}: {found}"


def test_prefixes_stay_stable_while_source_hashes_move(
    tmp_path: pathlib.Path,
) -> None:
    """The prefix is lane plus channel; the key also hashes the sources."""
    definitions = load_definitions()
    scripts = renderer_scripts(definitions)
    first = render_all(
        tmp_path, CHANNEL_A, scripts, RenderOptions(extra={"GITHUB_RUN_ID": "1"})
    )
    second = render_all(
        tmp_path, CHANNEL_A, scripts, RenderOptions(extra={"GITHUB_RUN_ID": "2"})
    )
    assert first == second, (
        "an environment variable no renderer reads must not change a key"
    )
    changed = render_all(
        tmp_path,
        CHANNEL_A,
        scripts,
        RenderOptions(overrides={"Cargo.lock": "version = 5\n"}),
    )
    for renderer, prefix_name, key_name in SOURCE_KEY_PAIRS:
        assert first[renderer][prefix_name] == changed[renderer][prefix_name], (
            f"{renderer} {prefix_name} must not depend on the sources"
        )
        assert first[renderer][key_name] != changed[renderer][key_name], (
            f"{renderer} {key_name} must change with Cargo.lock"
        )
    assert first["linux"]["registry"] == first["coverage"]["CARGO_CACHE_KEY"], (
        "the Linux gate and coverage must render the same Cargo key"
    )
    assert (
        first["linux"]["registry-prefix"] == first["coverage"]["CARGO_CACHE_PREFIX"]
    ), "the Linux gate and coverage must render the same Cargo prefix"


def _reparse(text: str) -> object:
    """Parse a mutated workflow or action fixture afresh."""
    return yaml.safe_load(text)


def test_a_setup_toolchain_literal_is_named() -> None:
    """A literal in the CI Setup Rust input fails even when it matches today."""
    text = (WORKFLOW_DIR / "ci.yml").read_text(encoding="utf-8")
    pattern = (
        r"toolchain: \$\{\{ env\.NETSUKE_RUST_TOOLCHAIN \}\}\n"
        r"          # Preserve warnings-as-errors through toolchain setup\."
    )
    mutation = replace_once(
        text,
        pattern,
        "toolchain: nightly-2030-01-02\n"
        "          # Preserve warnings-as-errors through toolchain setup.",
    )
    definitions = load_definitions()
    definitions["ci.yml"] = _reparse(mutation)
    found = check_toolchain_jobs(definitions, CHANNEL_A)
    assert any(v.name == "literal-toolchain-input" for v in found), (
        f"the literal setup input must be named: {found}"
    )


def test_a_windows_cache_literal_is_named() -> None:
    """A literal in the Windows test job's cache input is a named violation."""
    text = (WORKFLOW_DIR / "ci-windows.yml").read_text(encoding="utf-8")
    pattern = (
        r"toolchain: \$\{\{ env\.NETSUKE_RUST_TOOLCHAIN \}\}\n"
        r"          mode: restore\n          profile: gate"
    )
    mutation = replace_once(
        text,
        pattern,
        "toolchain: nightly-2030-01-02\n"
        "          mode: restore\n          profile: gate",
    )
    definitions = load_definitions()
    definitions["ci-windows.yml"] = _reparse(mutation)
    found = check_windows_cache_inputs(definitions, CHANNEL_A)
    assert any(v.name == "cache-input-literal" for v in found), (
        f"the literal cache input must be named: {found}"
    )


def test_a_release_smoke_cache_literal_is_named() -> None:
    """A literal in the Windows smoke lane's cache input is a named violation."""
    text = (WORKFLOW_DIR / "release.yml").read_text(encoding="utf-8")
    pattern = (
        r"toolchain: \$\{\{ env\.NETSUKE_RUST_TOOLCHAIN \}\}\n"
        r"          mode: restore\n          profile: smoke"
    )
    mutation = replace_once(
        text,
        pattern,
        "toolchain: nightly-2030-01-02\n"
        "          mode: restore\n          profile: smoke",
    )
    definitions = load_definitions()
    definitions["release.yml"] = _reparse(mutation)
    found = check_windows_cache_inputs(definitions, CHANNEL_A)
    assert any(v.name == "cache-input-literal" for v in found), (
        f"the literal smoke cache input must be named: {found}"
    )


def test_a_disconnected_restore_field_is_named() -> None:
    """A restore field naming the wrong output is a named violation."""
    definitions = load_definitions()
    linux_text = (ACTION_DIR / "linux-gate-cache" / "action.yml").read_text(
        encoding="utf-8"
    )
    mutation = replace_once(
        linux_text,
        r"restore-keys: \$\{\{ steps\.keys\.outputs\['registry-prefix'\] \}\}",
        "restore-keys: ${{ steps.keys.outputs.registry }}",
    )
    definitions["linux-gate-cache"] = _reparse(mutation)
    found = check_restore_wiring(definitions)
    assert any(v.name == "disconnected-restore-field" for v in found), (
        f"the disconnected restore field must be named: {found}"
    )


def _hardcoded_scripts(definitions: dict[str, object], renderer: str) -> dict[str, str]:
    """Return renderer bodies with one prefix channel hardcoded to today's pin."""
    scripts = dict(renderer_scripts(definitions))
    # Hardcode the prefix only: the key still follows, which is exactly the
    # partial defect a literal-comparison contract would miss.
    scripts[renderer] = replace_once(
        scripts[renderer],
        r'"\$\{NETSUKE_RUST_TOOLCHAIN\}"\n',
        f'"{CHANNEL_A}"\n',
    )
    return scripts


def test_a_hardcoded_linux_prefix_is_exposed_by_a_second_channel(
    tmp_path: pathlib.Path,
) -> None:
    """A literal that matches channel A still fails for channel B."""
    definitions = load_definitions()
    scripts = _hardcoded_scripts(definitions, "linux")
    matching = render_all(tmp_path, CHANNEL_A, scripts)
    assert not check_rendered(matching, CHANNEL_A), (
        "a literal equal to the supplied channel renders cleanly, which is the trap"
    )
    found = check_rendered(
        render_all(tmp_path, CHANNEL_B, scripts),
        CHANNEL_B,
    )
    assert any(
        v.name == "renderer-missing-channel" and v.detail.startswith("linux")
        for v in found
    ), f"the second channel must expose the hardcoded Linux prefix: {found}"


def test_a_hardcoded_coverage_prefix_is_exposed_by_a_second_channel(
    tmp_path: pathlib.Path,
) -> None:
    """The coverage renderer is held to the same two-channel control."""
    definitions = load_definitions()
    scripts = _hardcoded_scripts(definitions, "coverage")
    found = check_rendered(render_all(tmp_path, CHANNEL_B, scripts), CHANNEL_B)
    assert any(
        v.name == "renderer-missing-channel" and v.detail.startswith("coverage")
        for v in found
    ), f"the second channel must expose the hardcoded coverage prefix: {found}"


def test_the_renderer_wiring_check_names_a_hardcoded_script() -> None:
    """The structural check also refuses a renderer that dropped the variable."""
    definitions = load_definitions()
    linux_text = (ACTION_DIR / "linux-gate-cache" / "action.yml").read_text(
        encoding="utf-8"
    )
    prefix = r'"\$\{NETSUKE_RUST_TOOLCHAIN\}"\n'
    key = r'"\$\{NETSUKE_RUST_TOOLCHAIN\}" '
    once = replace_once(linux_text, prefix, f'"{CHANNEL_A}"\n')
    mutation = replace_once(once, key, f'"{CHANNEL_A}" ')
    definitions["linux-gate-cache"] = _reparse(mutation)
    found = check_renderer_wiring(definitions)
    assert any(
        isinstance(v, Violation) and v.name == "renderer-missing-channel" for v in found
    ), f"the structural check must name the hardcoded renderer: {found}"
