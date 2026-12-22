"""The private seam between the SDK and the program (docs/python-sdk-design.md, section 5).

Interface stub: chunk RUNTIME implements it. Nothing here is public API.

Every SDK call is one Request handed to a Transport, which answers with
a Response or raises. Document, Engine and the generated modules know
nothing else about how the program is reached. The one implementation,
ProcessTransport, runs the bundled program once per request. Another
(a long-lived worker over pipes) could replace it without a change to
any public signature, so nothing in a Request or a Response may assume
one process per call.
"""

from typing import Mapping, Optional, Sequence, Union

from ._types import Files

__all__ = ["Request", "Response", "Transport", "ProcessTransport"]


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
        raise NotImplementedError


class InputFile:
    """An argument that is a file the SDK holds (a snapshot), by its path."""

    __slots__ = ("path",)

    def __init__(self, path: str) -> None:
        raise NotImplementedError


class Response:
    """What a command gave: result (the parsed JSON object) or printed (bytes), and whether output was written."""

    __slots__ = ("result", "printed", "wrote_output")

    def __init__(self, result: Optional[Mapping[str, object]], printed: Optional[bytes], wrote_output: bool) -> None:
        raise NotImplementedError


class Transport:
    """How requests reach the program. Safe to call from several threads at once."""

    def send(self, request: Request) -> Response:
        """Run the request. Raises EngineError for the contract's errors object, EngineTimeout, EngineFailure."""
        raise NotImplementedError

    def close(self) -> None:
        """Release what the transport holds. ProcessTransport holds nothing."""
        raise NotImplementedError


class ProcessTransport(Transport):
    """One run of the bundled program per request, as run() does it.

    Built from an Engine's settings: the executable, the time limit, the
    result size limit and the environment.
    """

    def __init__(self, *, binary: Optional[str], timeout: float, max_result: int,
                 environment: Mapping[str, str], scratch: Optional[str]) -> None:
        raise NotImplementedError
