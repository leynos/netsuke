"""Execute the macOS package step and its clean-home discovery policy.

The workflow runs under Bash with stand-ins for macOS tools. The native
release jobs own the actual installation. Run via make test-workflow-contracts.
"""

import os
import shutil
import subprocess  # ruff: ignore[suspicious-subprocess-import] - workflow fixture.
import typing as typ

import pytest
from composite_action_execution import run_shell
from workflow_loading import (
    PACKAGE_WORKFLOW_PATH,
    REPO_ROOT,
    job_steps,
    load_workflow,
    named_step,
)

if typ.TYPE_CHECKING:
    from pathlib import Path


def test_macos_rejects_corrupted_fish_before_unpacking(tmp_path: Path) -> None:
    """A replaced download must stop installation before extraction or sudo."""
    bash = shutil.which("bash")
    if not bash or not shutil.which("shasum"):
        pytest.skip("Fish archive verification requires Bash and shasum")
    steps = job_steps(load_workflow(PACKAGE_WORKFLOW_PATH), "build")
    run = str(named_step(steps, "Install and exercise macOS package")["run"])
    # Only the download is simulated. The actual digest check must reject it.
    for name in ("curl", "unzip", "brew", "sudo"):
        stub = tmp_path / name
        body = (
            'printf "tampered" > "${!#}"'
            if name == "curl"
            else 'touch "$TMPDIR/unverified"; exit 1'
        )
        stub.write_text(f"#!/usr/bin/env bash\n{body}\n", encoding="utf-8")
        stub.chmod(0o755)
    script = tmp_path / "install.sh"
    script.write_text(run, encoding="utf-8")
    result = subprocess.run(  # ruff: ignore[subprocess-without-shell-equals-true] - checked-in workflow.
        [bash, str(script)],
        env={
            "PATH": os.pathsep.join([
                str(tmp_path),
                os.environ.get("PATH", os.defpath),
            ]),
            "TMPDIR": str(tmp_path),
            "PKG_PATH": "netsuke.pkg",
        },
        check=False,
        text=True,
        capture_output=True,
        timeout=30,
    )
    assert result.returncode != 0, "a corrupt Fish download must fail the step"
    assert "FAILED" in result.stdout, f"expected digest rejection, got {result}"
    assert not (tmp_path / "unverified").exists(), "archive reached extraction"


# Keep the original step intact, including absolute binary lookup. Bash
# permits a function named by an absolute path, even on a Linux test host.
_MAC_TOOLS = r"""
curl() { : > "${!#}"; }
shasum() { cat >/dev/null; }
unzip() {
    local bin="$4/fish-4.9.3.app/Contents/Resources/base/usr/local/bin"
    mkdir -p "$bin"
    printf '#!/bin/sh\nexit 0\n' > "$bin/fish"
    chmod +x "$bin/fish"
}
record() {
    printf '%s\n' "$*" >> calls
    if [[ $1 == "$FAIL_AT" ]]; then return 19; fi
}
brew() {
    if [[ $1 == --prefix ]]; then printf '%s\n' "$PWD"; else record brew "$@"; fi
}
sudo() { record sudo "$@"; }
function /usr/local/bin/netsuke { record netsuke "$@"; }
sh() {
    if [[ $1 == *verify-installed-shells.sh ]]; then
        [[ -d $HOME && $HOME == "$TMPDIR"/*/home ]] || return 20
    fi
    record "$@"
}
"""
_CHECKS = ".github/package-validation/"
_EXPECTED = (
    "brew install bash bash-completion@2",
    "sudo installer -pkg candidate.pkg -target /",
    "netsuke --version",
    f"{_CHECKS}verify-installed-manpage.sh netsuke /usr/local",
    f"{_CHECKS}verify-installed-shells.sh netsuke /usr/local site-functions",
    f"{_CHECKS}verify-installed-removals.sh /usr/local site-functions",
)


@pytest.mark.parametrize("failure", [None, *range(len(_EXPECTED))])
def test_macos_step_executes_each_check(tmp_path: Path, failure: int | None) -> None:
    """Require each operation in order and stop at the first failed command."""
    steps = job_steps(load_workflow(PACKAGE_WORKFLOW_PATH), "build")
    step = named_step(steps, "Install and exercise macOS package")
    script = tmp_path / "step.sh"
    script.write_text(_MAC_TOOLS + str(step["run"]), encoding="utf-8")
    result = run_shell(
        tmp_path,
        script,
        {
            "PATH": os.defpath,
            "TMPDIR": str(tmp_path),
            "PKG_PATH": "candidate.pkg",
            "FAIL_AT": "" if failure is None else _EXPECTED[failure].split()[0],
        },
    )
    assert result.returncode == (0 if failure is None else 19), result
    expected = _EXPECTED if failure is None else _EXPECTED[: failure + 1]
    calls = (tmp_path / "calls").read_text(encoding="utf-8").splitlines()
    assert calls == list(expected), f"unexpected install sequence: {calls}"


# Map only payload existence checks to a private fixture. All routing decisions
# still see the macOS installer prefix. No system files are created.
_DISCOVERY = r"""
function [ {
    if [[ $1 == '!' && $2 == -s ]]; then
        builtin [ ! -s "$PWD$3" ]
    else
        builtin [ "$@"
    fi
}
brew() { [[ $* == '--prefix bash-completion@2' ]] && echo "$PWD/framework"; }
bash() { echo "bash ${!#}" >> calls; }
zsh() { echo "zsh ${PATH%%:*} ${!#}" >> calls; }
fish() { cat >/dev/null; echo "fish $*" >> calls; }
set -- netsuke /usr/local site-functions
source "$VERIFIER"
"""


def test_macos_uses_framework_and_default_discovery(tmp_path: Path) -> None:
    """Require the Homebrew framework, system Zsh and normal Fish startup."""
    for name in (
        "bash-completion/completions/netsuke",
        "zsh/site-functions/_netsuke",
        "fish/vendor_completions.d/netsuke.fish",
    ):
        path = tmp_path / "usr/local/share" / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text("present", encoding="utf-8")
    script = tmp_path / "discovery.sh"
    script.write_text(_DISCOVERY, encoding="utf-8")
    result = run_shell(
        tmp_path,
        script,
        {
            "PATH": os.defpath,
            "VERIFIER": str(REPO_ROOT / _CHECKS / "verify-installed-shells.sh"),
        },
    )
    assert result.returncode == 0, result
    framework = tmp_path / "framework/share/bash-completion/bash_completion"
    calls = (tmp_path / "calls").read_text(encoding="utf-8").splitlines()
    assert calls == [
        f"bash {framework}",
        f"zsh /bin {framework}",
        "fish /dev/stdin /usr/local/share/fish/vendor_completions.d/netsuke.fish 1",
    ], f"wrong macOS discovery configuration: {calls}"
