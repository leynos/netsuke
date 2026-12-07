"""Shared vocabulary for the toolchain data-flow contracts.

Run via ``make test-workflow-contracts``.
"""

import dataclasses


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


class DefinitionShapeError(TypeError):
    """A loaded workflow or action is not the mapping shape the checker reads.

    The contract's subject is the toolchain data flow, not malformed YAML, so
    a fixture that is not a mapping is a setup error rather than a violation.
    """

    def __init__(self, detail: str) -> None:
        """Record which definition failed the shape check."""
        self.detail = detail
        super().__init__(f"{detail} should be a mapping")
