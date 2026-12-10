"""Shared value types and constants for the toolchain data-flow contracts.

``Violation`` names one defect and the workflow, job or step that owns it.
``Rendered`` keeps a renderer's ``GITHUB_OUTPUT`` values separate from its
``GITHUB_ENV`` values so a restore expression is checked against the scope it
actually reads. ``RenderOptions`` carries per-request renderer overrides,
``WindowsInputs`` the composite action's inputs, and ``RenderRequest`` one
complete renderer execution. ``DefinitionShapeError`` reports a malformed
workflow or action fixture as a setup error rather than a contract violation.

The consumers are ``toolchain_renderers.py``, ``toolchain_data_flow.py``,
``toolchain_restore_wiring.py``, ``toolchain_rendered_keys.py``,
``toolchain_steps.py`` and the matching ``*_test.py`` modules.

Run via ``make test-workflow-contracts``.
"""

import dataclasses
import typing as typ

if typ.TYPE_CHECKING:
    import collections.abc as cabc


@dataclasses.dataclass(frozen=True, slots=True)
class Violation:
    """One named defect in the toolchain data flow.

    Attributes
    ----------
    name
        A stable kebab-case classification the tests assert by name.
    detail
        The workflow, job or step that owns the defect.
    """

    name: str
    detail: str

    def __str__(self) -> str:
        """Render the classification with its owning location."""
        return f"{self.name}: {self.detail}"


#: Scopes a renderer can write to, matching the restore expression prefixes.
OUTPUT_SCOPE = "output"
ENV_SCOPE = "env"


@dataclasses.dataclass(frozen=True, slots=True)
class Rendered:
    """The values one renderer wrote, split by destination file.

    Attributes
    ----------
    outputs
        Values written to ``GITHUB_OUTPUT``, read via ``steps.<id>.outputs``.
    environment
        Values written to ``GITHUB_ENV``, read via ``env``.
    """

    outputs: dict[str, str]
    environment: dict[str, str]

    def value(self, name: str, scope: str) -> str:
        """Return a value from the named scope, or the empty string."""
        match scope:
            case "output":
                return self.outputs.get(name, "")
            case "env":
                return self.environment.get(name, "")
            case _:
                return ""


@dataclasses.dataclass(frozen=True, slots=True)
class RenderOptions:
    """Optional inputs shared by the renderer execution helpers.

    Attributes
    ----------
    script
        A renderer body to run instead of the one in ``scripts``.
    overrides
        File contents replacing the staged workspace defaults.
    extra
        Additional environment entries, used to prove an unread value does
        not move a key.
    windows_action
        Parsed Windows cache action replacing the loaded definition, used by
        the hardcoded-mapping control.
    """

    script: str | None = None
    overrides: dict[str, str] | None = None
    extra: dict[str, str] | None = None
    windows_action: object | None = None


@dataclasses.dataclass(frozen=True, slots=True)
class WindowsInputs:
    """The composite action inputs for one Windows cache profile.

    Attributes
    ----------
    toolchain
        Value supplied for ``inputs.toolchain``.
    profile
        Value supplied for ``inputs.profile``.
    """

    toolchain: str
    profile: str


@dataclasses.dataclass(frozen=True, slots=True)
class RenderRequest:
    """One complete renderer execution across every cache family.

    Attributes
    ----------
    channel
        Resolved toolchain channel supplied through the environment.
    scripts
        Renderer bodies, keyed by family.
    windows_action
        Parsed Windows cache composite action whose ``env`` mapping is
        evaluated rather than bypassed.
    options
        Per-request options shared by the families.
    """

    channel: str
    scripts: cabc.Mapping[str, str]
    windows_action: object
    options: RenderOptions | None = None


class DefinitionShapeError(TypeError):
    """A loaded workflow or action is not the mapping shape the checker reads.

    The contract's subject is the toolchain data flow, not malformed YAML, so
    a fixture that is not a mapping is a setup error rather than a violation.
    """

    def __init__(self, detail: str) -> None:
        """Record which definition failed the shape check."""
        self.detail = detail
        super().__init__(f"{detail} should be a mapping")
