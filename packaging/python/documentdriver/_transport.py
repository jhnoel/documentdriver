"""The private seam between the SDK and the program (docs/python-sdk-design.md, section 5).

Nothing here is public API.

Every SDK call is one Request handed to a Transport, which answers with
a Response or raises. Document, Engine and the generated modules know
nothing else about how the program is reached. The one implementation,
ProcessTransport, runs the bundled program once per request. Another
(a long-lived worker over pipes) could replace it without a change to
any public signature, so nothing in a Request or a Response may assume
one process per call.
"""

import os
import shutil
from typing import Dict, List, Mapping, Optional, Sequence, Union

from ._speech import spoken
from ._run import STDERR_CAP, _check_name, _execute, _failure, _label, _parse_object, _PrivateDirectory
from ._types import FileInput, Files

__all__ = ["Request", "Response", "Transport", "ProcessTransport"]


# Seconds past which a time limit is no limit: the system's waits take no
# longer ones, infinity included.
_LONGEST = 1e6


class Request:
    """One command for the program.

    format, command: "docx", "apply"; format None leaves it out, for the
    program's own help and version and for recognising a document.
    args: the arguments after the command, in order. A str is sent as
    written; an InputFile is replaced by the path of that file.
    stdin: the bytes for a `-` argument, or None.
    files: files the command may name by plain file name (an operation's
    image); the transport makes them reachable under those names.
    output: a path the command is to write (the transport adds
    --out=<path>), or None. The caller owns the path.
    json: True when the result is one JSON object; False returns the
    bytes printed.
    """

    __slots__ = ("format", "command", "args", "stdin", "files", "output", "json")

    def __init__(self, format: Optional[str], command: str, args: Sequence[Union[str, "InputFile"]] = (), *,
                 stdin: Optional[bytes] = None, files: Optional[Files] = None,
                 output: Optional[str] = None, json: bool = True) -> None:
        """Describe one command; nothing is checked until it is sent."""
        self.format = format
        self.command = command
        self.args = tuple(args)
        self.stdin = stdin
        self.files: Files = {} if files is None else files
        self.output = output
        self.json = json


class InputFile:
    """An argument that is a file the SDK holds (a snapshot), by its path."""

    __slots__ = ("path",)

    def __init__(self, path: str) -> None:
        """Name the file by its absolute path."""
        self.path = path


class Response:
    """What a command gave: result (the parsed JSON object) or printed (bytes), and whether output was written."""

    __slots__ = ("result", "printed", "wrote_output")

    def __init__(self, result: Optional[Mapping[str, object]], printed: Optional[bytes], wrote_output: bool) -> None:
        """Hold what one request gave; one of result and printed is None."""
        self.result = result
        self.printed = printed
        self.wrote_output = wrote_output


class Transport:
    """How requests reach the program. Safe to call from several threads at once."""

    def send(self, request: Request) -> Response:
        """Run the request. Raises EngineError for the contract's errors object, EngineTimeout, EngineFailure."""
        raise NotImplementedError

    def close(self) -> None:
        """Release what the transport holds. ProcessTransport holds nothing."""


class ProcessTransport(Transport):
    """One run of the bundled program per request, as run() does it.

    Built from an Engine's settings: the executable, the time limit, the
    result size limit and the environment.
    """

    def __init__(self, *, binary: Optional[str], timeout: float, max_result: int,
                 environment: Mapping[str, str], scratch: Optional[str]) -> None:
        """Take the settings; binary None is the program the package ships, found and checked on each request."""
        self._binary = binary
        self._timeout = timeout
        self._max_result = max_result
        self._environment = dict(environment)
        self._scratch = scratch

    def send(self, request: Request) -> Response:
        """Run the program once in a new private directory, removed on every path."""
        from . import binary  # late: the package imports this module

        argv = _argv(request)
        for name in request.files:
            _check_name(name, "documentdriver")
        program = os.fsencode(self._binary or binary())
        label = _label(request.format)
        with _PrivateDirectory(self._scratch) as private:
            work, tmp = os.path.join(private, "work"), os.path.join(private, "tmp")
            os.mkdir(work, 0o700)
            os.mkdir(tmp, 0o700)
            for name, data in request.files.items():
                _place(os.path.join(work, name), name, data)
            environment: Dict[str, str] = dict(self._environment, TMPDIR=tmp)
            code, stdout, stderr = _execute(
                [program] + argv, private, env=environment, stdin=request.stdin,
                timeout=self._timeout if self._timeout <= _LONGEST else None,
                stdout_cap=self._max_result, stderr_cap=max(STDERR_CAP, self._max_result), label=label)
        if code != 0:
            raise _failure(request.format, code, stderr, spoken)
        wrote = request.output is not None and os.path.isfile(request.output)
        if request.json:
            return Response(_parse_object(stdout, label), None, wrote)
        return Response(None, stdout, wrote)


def _argv(request: Request) -> List[bytes]:
    """The request's argv after the program: format, command, --out and args, as UTF-8 whatever the locale is.

    ValueError for text no argv can hold (a NUL character, an unpaired surrogate).
    """
    argv = [] if request.format is None else [request.format.encode("utf-8")]
    argv.append(request.command.encode("utf-8"))
    if request.output is not None:
        argv.append(b"--out=" + os.fsencode(request.output))
    for arg in request.args:
        argv.append(os.fsencode(arg.path) if isinstance(arg, InputFile) else arg.encode("utf-8"))
    if any(b"\0" in arg for arg in argv):
        raise ValueError("documentdriver: an argument must not hold a NUL character")
    return argv


def _place(path: str, name: str, data: FileInput) -> None:
    """Write one of the request's files to path, from its bytes or as a copy of the file data names."""
    if isinstance(data, os.PathLike):
        with open(data, "rb") as source, open(path, "xb") as target:
            shutil.copyfileobj(source, target)
    elif isinstance(data, (bytes, bytearray, memoryview)):
        with open(path, "xb") as target:
            target.write(bytes(data))
    else:
        raise TypeError("documentdriver: file %r must be bytes or a pathlib.Path to copy, not %s"
                        % (name, type(data).__name__))
