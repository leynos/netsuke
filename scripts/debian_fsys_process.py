"""Drain the Debian filesystem and diagnostic pipes under one POSIX deadline."""

import collections.abc as cabc
import contextlib
import io
import os
import pathlib
import selectors
import signal
import subprocess  # ruff: ignore[suspicious-subprocess-import] - Debian query.
import time

from linux_package_validation_errors import (
    PackageValidationError,
    PackageValidationIssue,
)

_CHUNK = 64 * 1024
_STDERR_LIMIT = 64 * 1024
_REAP_SECONDS = 2
_FIELD = "Debian copyright"
type ArchiveLauncher = cabc.Callable[
    [list[str], float], contextlib.AbstractContextManager[io.Reader[bytes]]
]


class _Pipes:
    """Read stdout while consuming stderr so neither pipe blocks the producer."""

    def __init__(self, selector: selectors.BaseSelector, deadline: float) -> None:
        """Share the command's deadline across every pipe read."""
        self.selector = selector
        self.deadline = deadline
        self.stderr = bytearray()

    def read(self, size: int = -1, /) -> bytes:
        """Wait for bytes on stdout or for both pipes to close.

        Returns
        -------
        bytes
            One chunk, or empty bytes at EOF.
        """
        while self.selector.get_map():
            for key, _ in self.selector.select(self._remaining()):
                if chunk := self._consume(key, size):
                    return chunk
        return b""

    def _remaining(self) -> float:
        """Bound each wait by the time left before cleanup.

        Returns
        -------
        float
            Positive seconds available for the next poll.

        Raises
        ------
        TimeoutError
            If the producer has exhausted its read budget.
        """
        remaining = self.deadline - time.monotonic()
        if remaining <= 0:
            raise TimeoutError
        return remaining

    def _consume(self, key: selectors.SelectorKey, size: int) -> bytes:
        """Return ready stdout bytes, retaining only bounded stderr diagnostics.

        Returns
        -------
        bytes
            A stdout chunk or empty bytes when the selector should keep polling.
        """
        requested = size if key.data and size >= 0 else _CHUNK
        chunk = os.read(key.fd, requested)
        if not chunk:
            self.selector.unregister(key.fd)
        elif key.data:
            return chunk
        else:
            self.stderr.extend(chunk[: _STDERR_LIMIT - len(self.stderr)])
        return b""


def _stop(process: subprocess.Popen[bytes], deadline: float) -> None:
    """Reap a refused query, including any decompressor holding the pipes."""
    if process.returncode is not None:
        return
    try:
        os.killpg(process.pid, signal.SIGKILL)
    except OSError:
        process.kill()
    process.wait(timeout=max(0, deadline - time.monotonic()))


def _wait(process: subprocess.Popen[bytes], pipes: _Pipes, name: str) -> None:
    """Check the producer status after draining both pipes, including tar padding.

    Raises
    ------
    PackageValidationError
        When the tool exits unsuccessfully, even after producing a valid tar.
    """
    status = process.wait(timeout=max(0, pipes.deadline - time.monotonic()))
    if status:
        detail = pipes.stderr.decode("utf-8", errors="replace").strip()
        raise PackageValidationError(
            PackageValidationIssue.COMMAND_FAILED, (name, _FIELD, status, detail)
        )


def _pipe[T](stream: T | None) -> T:
    """Require both configured subprocess pipes.

    Returns
    -------
    BinaryIO
        A captured pipe for the selector.

    Raises
    ------
    OSError
        If the subprocess has no such pipe.
    """
    if stream is None:
        msg = "missing package inspection pipe"
        raise OSError(msg)
    return stream


@contextlib.contextmanager
def launch(argv: list[str], seconds: float) -> cabc.Iterator[io.Reader[bytes]]:
    """Own one filesystem query, reserving time to clean up a blocked producer.

    Yields
    ------
    io.Reader[bytes]
        A pipe reader for the archive scanner to drain or explicitly refuse.

    Raises
    ------
    PackageValidationError
        On a command, pipe or deadline failure.
    """
    name = pathlib.Path(argv[-1]).name
    deadline = time.monotonic() + seconds
    read_until = deadline - min(_REAP_SECONDS, seconds / 2)
    try:
        with selectors.DefaultSelector() as selector, contextlib.ExitStack() as stack:
            process = subprocess.Popen(  # ruff: ignore[subprocess-without-shell-equals-true] - fixed argv.
                argv,
                stdin=subprocess.DEVNULL,
                stdout=subprocess.PIPE,
                stderr=subprocess.PIPE,
                start_new_session=True,
            )
            try:
                selector.register(
                    stack.enter_context(_pipe(process.stdout)),
                    selectors.EVENT_READ,
                    data=True,
                )
                selector.register(
                    stack.enter_context(_pipe(process.stderr)),
                    selectors.EVENT_READ,
                    data=False,
                )
                pipes = _Pipes(selector, read_until)
                yield pipes
                _wait(process, pipes, name)
            finally:
                _stop(process, deadline)
    except (TimeoutError, subprocess.TimeoutExpired) as error:
        raise PackageValidationError(
            PackageValidationIssue.ARCHIVE_TIMEOUT, (name, seconds)
        ) from error
    except OSError as error:
        raise PackageValidationError(
            PackageValidationIssue.COMMAND_LAUNCH, (name, _FIELD, error)
        ) from error
