"""Carry the two artefact paths the gate writes and names in its outputs.

The shell derived each artefact's parent with coreutils ``dirname(1)`` applied
to the operator's own string, and passed that same string to every other
boundary: the sink adapter, the workflow outputs, and the open that truncates
the file. The configured spelling and the derived parent are therefore not
interchangeable, so they travel together in :class:`OutputPath`, and the pair of
paths travels in :class:`Destination`.

This module exists separately from :mod:`configuration` because the ceiling on
Python module length is a repository rule, and because a path's spelling is a
different question from the settings the gate is told: the spelling survives
every boundary whether or not any other setting is valid.
"""

import dataclasses
import typing as typ
from pathlib import Path

from . import environment

if typ.TYPE_CHECKING:
    import collections.abc as cabc


@dataclasses.dataclass(frozen=True, slots=True)
class Destination:
    """Hold the two artefact files the gate writes and names in its outputs.

    The paths are derived together and consumed together -- by the sinks, the
    artefact creation, and the workflow outputs -- so they travel as one value.
    """

    metrics_file: OutputPath
    trace_file: OutputPath


@dataclasses.dataclass(frozen=True, slots=True)
class OutputPath:
    """Carry one artefact path in both forms its two consumers need.

    ``configured`` is the string the operator supplied, verbatim, and
    ``directory`` is the parent the shell's ``mkdir -p "$(dirname "$file")"``
    named for it. They are not interchangeable: the configured string reaches
    *every* observable boundary -- the argument a sink adapter is named with,
    the workflow outputs, and the open that truncates the file -- so a path's
    original spelling survives wherever the shell preserved it. ``directory``
    is the ``mkdir`` operand alone, and :func:`directory_name` is where its
    difference from :attr:`~pathlib.Path.parent` is set out.

    Rendering ``Path`` back to text at any of the configured boundaries would
    rewrite the operator's spelling, and at the truncation open it would change
    which file is written: ``Path("metrics.jsonl/")`` drops the slash, so the
    resolved form creates the regular file where the shell's redirection
    refused one. A trailing slash is a filesystem distinction rather than a
    cosmetic one, which is why :class:`~.filesystem.FileSystem` truncates by
    the configured spelling and makes the parent by this operand.
    """

    configured: str
    directory: Path

    @classmethod
    def of(
        cls, variables: cabc.Mapping[str, str], variable: str, default: str
    ) -> OutputPath:
        """Resolve one artefact path from its variable and default."""
        configured = environment.optional(variables, variable, default)
        return cls(configured=configured, directory=Path(directory_name(configured)))


def directory_name(configured: str) -> str:
    """Return the directory the shell's ``dirname`` named for *configured*.

    The shell computed the ``mkdir`` operand as ``$(dirname "$file")``, so the
    operand is coreutils ``dirname(1)`` applied to the operator's own string --
    not the configured path's :attr:`~pathlib.Path.parent`, and not
    :func:`os.path.dirname` either. All three disagree somewhere, and the
    disagreement that matters is a final ``/.``: ``dirname(1)`` answers
    ``reports`` for ``reports/.``, ``Path("reports/.").parent`` answers ``.``,
    and making the latter is a no-op, so the truncation would then fail with
    ``No such file or directory`` where the shell had already created
    ``reports`` and failed with ``Is a directory``.

    :func:`os.path.dirname` is the near miss rather than the answer: it answers
    ``reports`` for ``reports/`` where ``dirname(1)`` answers ``.``, which would
    put a new divergence where the trailing-slash cases already look.

    Returns
    -------
    str
        The parent directory of the configured string, spelled as the shell's
        ``dirname`` spelled it.

    Examples
    --------
    >>> directory_name("reports/."), directory_name("reports/")
    ('reports', '.')
    >>> directory_name("/obs//m.jsonl"), directory_name("obs//")
    ('/obs', '.')
    >>> directory_name("/"), directory_name("")
    ('/', '.')
    """
    # dirname(1)'s own algorithm: strip the trailing separators first, so a
    # string that was *only* separators has no final component to shed, then
    # shed everything from the last remaining separator onwards. A path with no
    # separator left has no directory part and names the current directory; one
    # whose directory part is empty is the filesystem root.
    stripped = configured.rstrip("/")
    if not stripped:
        return "/" if configured.startswith("/") else "."
    parent, separator, _ = stripped.rpartition("/")
    if not separator:
        return "."
    return parent.rstrip("/") or "/"
