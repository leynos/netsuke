"""Prove the packaging workflow inspects the payloads it publishes.

``build-and-package.yml`` builds the ``.deb``, ``.rpm`` and ``.pkg`` and, before
this suite existed, published them having only compared staged bytes with
nothing. A completion installed at the wrong path, or a package that quietly
shipped none, would still pass every other check here.

These tests read the workflow's own validation steps: each Linux validator's
``expected-paths`` must name the installed completions for its own format, and
the macOS comparison must reject a payload file that differs from the staged
one. The Linux case is exercised twice over — once against the shipped
workflow, and once against a copy with Debian and RPM swapped — so a reader can
see the check would reject the transposition, not merely that it accepts the
current text.

They live here rather than in ``package_completions_test.py`` to keep both
modules inside the repository's 400-line file limit. Shared parsing helpers
live in ``workflow_loading.py``.

Run via ``make test-workflow-contracts``.
"""

import shutil
import subprocess  # ruff: ignore[suspicious-subprocess-import] - the step's own script is under test.
import typing as typ

import pytest
from workflow_loading import (
    PACKAGE_WORKFLOW_PATH,
    job_steps,
    load_workflow,
    named_step,
    require_mapping,
)

if typ.TYPE_CHECKING:
    from pathlib import Path

STEPS = job_steps(load_workflow(PACKAGE_WORKFLOW_PATH), "build")

#: The installed completion each Linux format must verify, keyed by the Zsh
#: search directory that format's validator declares.
LINUX_COMPLETIONS = {
    "vendor-completions": {
        "/usr/share/bash-completion/completions/netsuke",
        "/usr/share/zsh/vendor-completions/_netsuke",
        "/usr/share/fish/vendor_completions.d/netsuke.fish",
    },
    "site-functions": {
        "/usr/share/bash-completion/completions/netsuke",
        "/usr/share/zsh/site-functions/_netsuke",
        "/usr/share/fish/vendor_completions.d/netsuke.fish",
    },
}


def _check_linux_payload(expected_paths: str, label: str, zsh: str) -> None:
    """Require the format's three installed completions in ``expected_paths``.

    Parameters
    ----------
    expected_paths:
        The validator step's ``expected-paths`` value, one path per line.
    label:
        Format name used in the failure message.
    zsh:
        The Zsh search directory this format installs into.
    """
    missing = LINUX_COMPLETIONS[zsh] - set(expected_paths.split())
    assert not missing, f"{label} validation omits {missing}"


@pytest.mark.parametrize(
    ("label", "zsh"), [("Debian", "vendor-completions"), ("RPM", "site-functions")]
)
def test_linux_payload_validation(label: str, zsh: str) -> None:
    """Require the installed paths in each format's real validation sandbox."""
    step = named_step(STEPS, f"Validate {label} package")
    inputs = require_mapping(step["with"], label)
    _check_linux_payload(str(inputs["expected-paths"]), label, zsh)


def test_reject_transposed_linux_payload_paths() -> None:
    """Show the Debian check rejects the workflow's RPM Zsh directory.

    Swapping only the Zsh directory leaves both the Bash and Fish paths intact,
    so a check that merely required "some" completion paths would still pass.
    The mutation proves the Debian validator's own directory is what the check
    binds.
    """
    vendor = "/usr/share/zsh/vendor-completions/_netsuke"
    site = "/usr/share/zsh/site-functions/_netsuke"
    deb = named_step(STEPS, "Validate Debian package")
    shipped = str(require_mapping(deb["with"], "Debian inputs")["expected-paths"])
    assert vendor in shipped, "The Debian validator must name its vendor directory"
    transposed = shipped.replace(vendor, site)
    assert vendor not in transposed, "The mutation must drop the vendor path"
    with pytest.raises(AssertionError, match="Debian validation omits"):
        _check_linux_payload(transposed, "Debian", "vendor-completions")


#: The macOS payload destinations the workflow compares, each with the staged
#: source it must match. Every one is exercised so removing or misdirecting a
#: single comparison fails the test rather than only the Zsh one.
MACOS_DESTINATIONS = (
    ("bash/netsuke", "bash-completion/completions/netsuke"),
    ("zsh/_netsuke", "zsh/site-functions/_netsuke"),
    ("fish/netsuke.fish", "fish/vendor_completions.d/netsuke.fish"),
)


def test_macos_payload_validation(tmp_path: Path) -> None:
    """Exercise the workflow comparisons with an expanded component fixture."""
    step = named_step(STEPS, "Verify macOS completion payload")
    assert step["if"] == "inputs.platform == 'macos'", "Check both macOS targets"
    share = tmp_path / "fixture/component.pkg/Payload/usr/local/share"
    for source, destination in MACOS_DESTINATIONS:
        for path in (tmp_path / source, share / destination):
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text(source, encoding="utf-8")
    script = (
        "STAGED=$PWD; PKG_PATH=fixture\n"
        'pkgutil() { test "$1" = --expand-full && cp -R "$2" "$3"; }\n'
        f"{step['run']}"
    )
    bash = shutil.which("bash")
    assert bash, "The packaging workflow requires Bash"

    def run() -> int:
        """Run the workflow's macOS comparison and return its exit status."""
        return subprocess.run(  # ruff: ignore[subprocess-without-shell-equals-true] - trusted step.
            [bash, "-c", script], cwd=tmp_path, check=False, timeout=30
        ).returncode

    assert run() == 0, "The shipped macOS payload must pass every comparison"
    for _, destination in MACOS_DESTINATIONS:
        target = share / destination
        original = target.read_bytes()
        target.write_bytes(b"wrong")
        assert run() != 0, (
            f"Corrupting {destination} must fail the macOS payload check; a "
            "passing run means that comparison is missing or misdirected"
        )
        target.write_bytes(original)
