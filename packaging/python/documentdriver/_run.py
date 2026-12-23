"""run(): one call of the bundled program, in a private directory.

It follows the agent contract (docs/contract.md): exit 0 with one
JSON document on stdout, exit 1 or 2 with one errors object on stderr.
run() turns that into a return value or an EngineError, so callers do not
each reimplement the subprocess, temp-file and error handling.
"""

import json
import os
import shutil
import subprocess
import sys
import tempfile
import threading
import time
import weakref
from types import TracebackType
from typing import Any, Callable, Dict, List, Mapping, NamedTuple, Optional, Sequence, Tuple, Type, Union

from ._build import COMMANDS, TOOLS, format_name
from ._speech import suggested

__all__ = ["run", "Run", "EngineError", "EngineFailure", "EngineTimeout", "DEFAULT_TIMEOUT", "STDOUT_CAP",
           "STDERR_CAP"]

DEFAULT_TIMEOUT = 60.0  # seconds
STDOUT_CAP = 64 << 20  # a whole document's markup and an apply's changed units fit
STDERR_CAP = 1 << 20


class Run(NamedTuple):
    """What run() returns: the result (a dict, str when parse=False, bytes when raw=True)
    and the bytes of the `output` file (None when no output was asked for or
    the tool wrote none, as a no-op apply or a dry run does)."""

    result: Any
    output: Optional[bytes]


class EngineFailure(RuntimeError):
    """A call that failed outside the contract, so there is no errors object.

    The result was over its size limit, the program printed something the
    contract does not allow, or it is missing, damaged or cannot be run.
    """


class EngineTimeout(EngineFailure):
    """The call ran past its time limit and was stopped."""


class EngineError(ValueError):
    """The program refused or failed with the contract's errors object.

    tool: the format the call named, or, when run() was given None, the one
    the program recognised, or None when it recognised none.
    errors: the list from {"errors": [...]}, each with code and message and
    optionally path, hint, suggestions, span, matches, detail. exit_code is 1 (refused or
    failed) or 2 (wrong command line, code "usage"). It is a ValueError:
    the input was wrong, not the installation. Each code the contract
    lists has a subclass in documentdriver.errors, chosen by the first
    error; a code this package does not know raises EngineError itself.
    """

    def __init__(self, tool: Optional[str], errors: List[Dict[str, Any]], exit_code: int) -> None:
        """Hold the errors object of one call."""
        self.tool = tool
        self.errors = errors
        self.exit_code = exit_code
        super().__init__(_error_text(tool, errors))

    def __reduce__(self) -> Tuple[Any, ...]:
        """Rebuild from the constructor's arguments, not from the message, so pickle and copy work."""
        return type(self), (self.tool, self.errors, self.exit_code), self.__dict__

    @property
    def code(self) -> str:
        """The first error's code, e.g. "not_found"."""
        code: str = self.errors[0].get("code", "")
        return code

    @property
    def path(self) -> Optional[str]:
        """The first error's path, or None when it has none."""
        return self.errors[0].get("path")

    @property
    def format(self) -> Optional[str]:
        """The format the program ran as (tool), or None when it recognised none."""
        return self.tool

    @property
    def message(self) -> Optional[str]:
        """The first error's message."""
        return self.errors[0].get("message")

    @property
    def hint(self) -> Optional[str]:
        """The first error's hint, or None when it has none."""
        return self.errors[0].get("hint")

    @property
    def suggestions(self) -> List[Dict[str, str]]:
        """The names near the wrong one of the first error, nearest first: each has name, usage and caption."""
        return self.errors[0].get("suggestions") or []

    @property
    def detail(self) -> Any:
        """The first error's detail, or None when it has none."""
        return self.errors[0].get("detail")

    @property
    def matches(self) -> Any:
        """The first error's matches, or None when it has none."""
        return self.errors[0].get("matches")

    @property
    def span(self) -> Optional[Dict[str, Any]]:
        """Where in the JSON text sent the first error is, or None when it has no span."""
        return self.errors[0].get("span")


def _label(tool: Optional[str]) -> str:
    """What to call the program in a message: the format, or its own name when there is none."""
    return tool or "documentdriver"


def _error_text(tool: Optional[str], errors: List[Dict[str, Any]]) -> str:
    """One line for a reader: '<tool>: <code>[ at <path>]: <message>; ...', at most five errors."""
    parts = []
    for error in errors[:5]:
        path = error.get("path")
        text = "%s at %s: %s" % (error.get("code", ""), path, error.get("message", "")) if path \
            else "%s: %s" % (error.get("code", ""), error.get("message", ""))
        if error.get("hint"):
            text += " Hint: %s" % error["hint"]
        text += suggested(error)
        parts.append(text)
    if len(errors) > 5:
        parts.append("and %d more" % (len(errors) - 5))
    return "%s: %s" % (_label(tool), "; ".join(parts))


def _check_name(name: Any, who: str = "documentdriver.run") -> None:
    """Refuse a file name that is not one plain component, so files and output stay in the run's directory."""
    if (not isinstance(name, str) or name in ("", ".", "..") or "/" in name or "\\" in name
            or "\0" in name or name.startswith("-")):
        raise ValueError("%s: file name %r must be a plain file name" % (who, name))


def _stdin_bytes(stdin: Any) -> bytes:
    """The bytes to feed on stdin: str as UTF-8, bytes as given, dict or list as compact JSON."""
    if isinstance(stdin, (bytes, bytearray, memoryview)):
        return bytes(stdin)
    if isinstance(stdin, str):
        return stdin.encode("utf-8")
    if isinstance(stdin, (dict, list)):
        return json.dumps(stdin, ensure_ascii=False, separators=(",", ":")).encode("utf-8")
    raise TypeError("documentdriver.run: stdin must be str, bytes, dict or list, not %s" % type(stdin).__name__)


def _read_capped(path: str, cap: int, tool: str, stream: str) -> bytes:
    """The file's bytes, or EngineFailure when it is larger than cap."""
    if os.path.getsize(path) > cap:
        raise EngineFailure("%s: %s is larger than its %d-byte limit" % (tool, stream, cap))
    with open(path, "rb") as f:
        return f.read()


def _error_class(code: Any) -> Type[EngineError]:
    """The generated subclass for an error code, or EngineError for one this package does not know."""
    from . import errors  # late: errors imports this module

    return errors.BY_CODE.get(code, EngineError) if isinstance(code, str) else EngineError


def _failure(tool: Optional[str], code: int, stderr: bytes,
             say: Callable[[List[Dict[str, Any]]], List[Dict[str, Any]]] = list) -> Exception:
    """The exception for a non-zero exit: an EngineError when stderr is the contract's errors object.

    say gives the errors as the caller's API words them.
    """
    snippet = stderr.decode("utf-8", "replace")[:300]
    if code in (1, 2):
        try:
            payload = json.loads(stderr.decode("utf-8"))
        except (ValueError, RecursionError):
            payload = None
        errors = payload.get("errors") if isinstance(payload, dict) else None
        if (isinstance(errors, list) and errors
                and isinstance(payload, dict) and all(isinstance(e, dict) and "code" in e and "message" in e for e in errors)):
            return _error_class(errors[0]["code"])(tool or payload.get("format"), say(errors), code)
    return EngineFailure("%s: exit %d: %s" % (_label(tool), code, snippet))


def _argv(tool: Optional[str], args: Sequence[Any]) -> List[str]:
    """The argv after the executable: tool (checked) and args, or args alone, starting with a command (checked)."""
    args = [str(a) for a in args]
    if tool is not None:
        if tool not in TOOLS:
            raise ValueError("documentdriver.run: no format %r (it has: %s)" % (tool, ", ".join(TOOLS)))
        return [tool] + args
    if not args or args[0] not in COMMANDS:
        raise ValueError("documentdriver.run: with no format, args must start with a command (%s), not %r"
                         % (", ".join(COMMANDS), args[0] if args else None))
    return args


def _parse_object(stdout: bytes, label: str) -> Dict[str, Any]:
    """The JSON object a command printed, or EngineFailure when it is not one."""
    try:
        result = json.loads(stdout.decode("utf-8"))
    except (ValueError, RecursionError):
        raise EngineFailure("%s: output is not JSON: %s" % (label, stdout[:300].decode("utf-8", "replace"))) from None
    if not isinstance(result, dict):
        raise EngineFailure("%s: output is not a JSON object" % label)
    return result


def _remove(directory: str, owner: int) -> None:
    """Remove a private directory, only in the process that made it: a forked child holds a copy of its parent's."""
    if os.getpid() != owner:
        return
    for _ in range(5):
        shutil.rmtree(directory, ignore_errors=True)
        if not os.path.lexists(directory):
            return
        time.sleep(0.1)  # after a time limit, a LibreOffice being taken down may still write here


class _PrivateDirectory:
    """A new directory of mode 0700, removed by remove(), the with statement, collection or interpreter exit.

    tempfile.TemporaryDirectory is not used because a forked child that
    exits would remove the directories its parent is still using.
    """

    def __init__(self, parent: Optional[str] = None) -> None:
        """Make the directory under parent, or where tempfile puts one."""
        self.path = os.path.abspath(tempfile.mkdtemp(prefix="documentdriver-", dir=parent))
        self.remove = weakref.finalize(self, _remove, self.path, os.getpid())

    def __enter__(self) -> str:
        """Return the directory's path."""
        return self.path

    def __exit__(self, exc_type: Optional[Type[BaseException]], exc: Optional[BaseException],
                 tb: Optional[TracebackType]) -> None:
        """Remove the directory."""
        self.remove()


def _wait(process: Any, stdin: Optional[bytes], timeout: Optional[float]) -> None:
    """Feed stdin and wait for the program, which is killed after timeout seconds; TimeoutExpired then.

    subprocess's own time limit asks again and again whether the program
    has ended, sleeping twice as long each time, up to 50 ms: as long as
    a small call takes. This waits for the end itself, and a timer
    thread does the killing.
    """
    if timeout is None:
        process.communicate(stdin)
        return
    expired = threading.Event()

    def expire() -> None:
        """Kill the program: its time is up."""
        expired.set()
        process.kill()

    timer = threading.Timer(min(timeout, threading.TIMEOUT_MAX), expire)
    timer.daemon = True
    try:
        timer.start()
        started = True
    except RuntimeError:  # no thread can be started, as when the interpreter is exiting
        started = False
    if not started:
        process.communicate(stdin, timeout=timeout)
        return
    try:
        process.communicate(stdin)
    finally:
        timer.cancel()
    if expired.is_set() and process.returncode != 0:
        raise subprocess.TimeoutExpired(process.args, timeout)


def _execute(argv: Sequence[Union[str, bytes]], private: str, *, env: Mapping[str, str], stdin: Optional[bytes],
             timeout: Optional[float], stdout_cap: int, stderr_cap: int, label: str) -> Tuple[int, bytes, bytes]:
    """Run argv once in private/work and return its exit code, stdout and stderr.

    What it prints goes to files in private, outside its working
    directory, so a large result cannot fill a pipe. The program is
    killed and reaped when it runs past timeout (EngineTimeout) and when
    anything else, a KeyboardInterrupt included, ends the wait.
    """
    out_path = os.path.join(private, "stdout")
    err_path = os.path.join(private, "stderr")
    with open(out_path, "wb") as out_f, open(err_path, "wb") as err_f:
        try:
            process = subprocess.Popen(
                argv, cwd=os.path.join(private, "work"), env=env,
                stdin=subprocess.PIPE if stdin is not None else subprocess.DEVNULL, stdout=out_f, stderr=err_f)
        except OSError as error:
            why = ""
            # A program that is there is "not found" when the loader it names is not.
            if isinstance(error, FileNotFoundError) and sys.platform == "linux" and os.path.isfile(argv[0]):
                why = " (it is there, but this system lacks the glibc it needs: install the musllinux wheel)"
            raise EngineFailure("%s: cannot run the binary: %s%s" % (label, error, why)) from None
        # Not subprocess.run, which does not wait for the program after a KeyboardInterrupt.
        try:
            _wait(process, stdin, timeout)
        except BaseException as stopped:
            process.kill()
            process.wait()
            if process.stdin is not None:
                process.stdin.close()
            if isinstance(stopped, subprocess.TimeoutExpired):
                raise EngineTimeout("%s: ran past its %g s limit" % (label, timeout or 0)) from None
            raise
    stdout = _read_capped(out_path, stdout_cap, label, "stdout")
    stderr = _read_capped(err_path, stderr_cap, label, "stderr")
    code = process.returncode
    if code == 0 and stderr and not stdout:
        # The contract prints a result on stdout or errors on stderr. This
        # is a failure whose exit code Python could not read, as when the
        # host process ignores SIGCHLD.
        code = 1
    return code, stdout, stderr


def run(tool: Optional[str], args: Sequence[Any],
        files: Optional[Mapping[str, Union[str, bytes, bytearray, memoryview]]] = None, *,
        stdin: Union[None, str, bytes, bytearray, memoryview, Dict[str, Any], List[Any]] = None,
        output: Optional[str] = None, parse: bool = True, raw: bool = False,
        timeout: Optional[float] = DEFAULT_TIMEOUT, stdout_cap: int = STDOUT_CAP,
        stderr_cap: int = STDERR_CAP) -> Run:
    """Run `documentdriver <tool> <args>` once and return a Run(result, output).

    `tool` is a format ("docx", "pptx", "vsdx", "xlsx"): the program then
    treats the document as that format whatever it is. With None the format
    is left out and the program takes it from the document, which must be
    the first argument after the command (create has none, so it needs a
    format); the result's "format" says which it was.

    Each call gets a new private directory (mode 0700, removed on every
    path) that is the program's working directory. `files` maps plain file
    names to bytes (or str, written as UTF-8); they are written there first
    and `args` name them, e.g. run("docx", ["read", "in.docx"], {"in.docx": data}).
    `stdin` (str, bytes, or a dict or list sent as JSON) feeds a `-`
    argument, the way a plan or HTML is given without a file; without it
    stdin is empty. `output` names a file the command writes (its `-o`);
    its bytes come back in Run.output.

    The program runs from argv (no shell) with an empty environment; stdout
    and stderr go to files in the directory, so a large result cannot
    deadlock a pipe. With exit 0, Run.result is the parsed JSON object
    (parse=False: the stdout text, for svg, xml and help output; raw=True:
    the stdout bytes, unparsed and undecoded, for `docx xml` of a part,
    which may be stored in another encoding than UTF-8).

    Raises EngineError for the contract's errors object (exit 1 or 2),
    EngineFailure, a RuntimeError, when the program runs past `timeout`
    seconds (EngineTimeout; it is killed), writes more than stdout_cap or stderr_cap bytes, prints
    something the contract does not allow, or cannot be started, and
    ValueError for a bad file name, format or command.
    """
    from . import binary  # late: __init__ imports this module

    tool = None if tool is None else format_name(tool)
    argv = _argv(tool, args)
    exe = binary()
    label = _label(tool)
    files = files or {}
    for name in files:
        _check_name(name)
    if output is not None:
        _check_name(output)
    data_in = _stdin_bytes(stdin) if stdin is not None else None

    with _PrivateDirectory() as private:
        directory = os.path.join(private, "work")  # the program's cwd; stdout and stderr stay outside it
        os.mkdir(directory, 0o700)
        for name, data in files.items():
            with open(os.path.join(directory, name), "wb") as f:
                f.write(data.encode("utf-8") if isinstance(data, str) else bytes(data))
        code, stdout, stderr = _execute([exe] + argv, private, env={}, stdin=data_in, timeout=timeout,
                                        stdout_cap=stdout_cap, stderr_cap=stderr_cap, label=label)
        if code != 0:
            raise _failure(tool, code, stderr)
        result: Any
        if raw:
            result = stdout
        elif parse:
            result = _parse_object(stdout, label)
        else:
            result = stdout.decode("utf-8", "replace")
        produced = None
        if output is not None:
            path = os.path.join(directory, output)
            if os.path.isfile(path):
                with open(path, "rb") as f:
                    produced = f.read()
        return Run(result, produced)
