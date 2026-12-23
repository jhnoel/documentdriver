"""Engine: the settings a document's calls run with (docs/python-sdk-design.md, section 5).
"""

import contextlib
import hashlib
import math
import os
import threading
from types import MappingProxyType
from typing import IO, Any, Dict, Iterator, Mapping, Optional, Sequence, Tuple, Union

from ._run import STDOUT_CAP, EngineError, EngineFailure, _PrivateDirectory
from ._transport import InputFile, ProcessTransport, Request, Transport
from ._types import Source

__all__ = ["Engine", "ENGINE_TIMEOUT", "INHERITED"]

# Seconds one call may take. Longer than the 120 s the program gives
# LibreOffice (render, recalc), so its own error arrives first.
ENGINE_TIMEOUT = 180.0

# The environment variables the program inherits when they are set: where
# it looks for LibreOffice and a PDF rasteriser.
INHERITED = ("PATH", "DD_SOFFICE", "PPTX_SOFFICE", "HOME")


_CHUNK = 1 << 20  # bytes copied at a time

# Guards every snapshot's leases. Reentrant, because a garbage collection
# inside a guarded section may release a lease on the same thread.
_leases_lock = threading.RLock()


def _after_fork_in_child() -> None:
    """Replace the lock, which another thread of the parent may have held at the fork."""
    global _leases_lock
    _leases_lock = threading.RLock()


if hasattr(os, "register_at_fork"):
    os.register_at_fork(after_in_child=_after_fork_in_child)


class Snapshot:
    """One immutable document file in a private directory of its own, kept while anything has a lease on it.

    Each Document sharing the snapshot has a lease, and so has each call
    while it runs, so closing a document on one thread never takes the
    file from a call on another. The last release removes the directory;
    collection and interpreter exit do too. A forked child can read its
    parent's snapshots but never removes them.
    """

    def __init__(self, scratch: Optional[str], name: str) -> None:
        """Make the directory under scratch; the file, called name, does not exist yet."""
        self._directory = _PrivateDirectory(scratch)
        self.path = os.path.join(self._directory.path, name)
        self.base = ""
        self._leases: Dict[object, None] = {}

    def fill(self, source: Source) -> None:
        """Write the source's bytes to the file and hash them on the way."""
        digest = hashlib.sha256()
        with open(self.path, "xb") as target:
            for chunk in _chunks(source):
                digest.update(chunk)
                target.write(chunk)
        self.base = "sha256:" + digest.hexdigest()

    def adopt(self) -> None:
        """Hash the file the program wrote at path."""
        digest = hashlib.sha256()
        with open(self.path, "rb") as f:
            for chunk in _read_all(f):
                digest.update(chunk)
        self.base = "sha256:" + digest.hexdigest()

    def acquire(self) -> object:
        """Take a lease, to be given to release(); ValueError when the snapshot has been removed."""
        lease = object()
        with _leases_lock:
            self._leases[lease] = None
            if not self._directory.remove.alive:
                del self._leases[lease]
                raise ValueError("documentdriver: the document is closed")
        return lease

    def release(self, lease: object) -> None:
        """Give a lease back; the last one removes the directory."""
        with _leases_lock:
            self._leases.pop(lease, None)
            finished = None if self._leases else self._directory.remove.detach()
        if finished is not None:
            _, remove, args, _ = finished
            remove(*args)

    @contextlib.contextmanager
    def held(self) -> Iterator["Snapshot"]:
        """Hold a lease for a with block."""
        lease = self.acquire()
        try:
            yield self
        finally:
            self.release(lease)


def _read_all(stream: IO[bytes]) -> Iterator[bytes]:
    """The rest of a binary stream in chunks; TypeError when it does not give bytes."""
    while True:
        chunk = stream.read(_CHUNK)
        if not isinstance(chunk, (bytes, bytearray, memoryview)):
            raise TypeError("documentdriver: a file object must be binary: read() gave %s, not bytes"
                            % type(chunk).__name__)
        if not chunk:
            return
        yield chunk


def _chunks(source: Source) -> Iterator[bytes]:
    """The bytes of a Source, in chunks: a path's file, bytes as given, or the rest of a binary file object."""
    if isinstance(source, (str, os.PathLike)):
        with open(source, "rb") as f:
            yield from _read_all(f)
    elif isinstance(source, (bytes, bytearray, memoryview)):
        yield bytes(source)
    elif callable(getattr(source, "read", None)):
        yield from _read_all(source)
    else:
        raise TypeError("documentdriver: a document must be a path, bytes or a binary file object, not %s"
                        % type(source).__name__)


_SETTINGS = ("timeout", "max_result", "inherit", "env", "scratch", "binary")


def _rebuild(settings: Dict[str, Any]) -> "Engine":
    """The Engine with these settings: how a copied or unpickled one is made."""
    return Engine(**settings)


def _variable(name: Any) -> str:
    """name, when it can name an environment variable; TypeError or ValueError otherwise."""
    if not isinstance(name, str):
        raise TypeError("documentdriver.Engine: a variable's name must be a str, not %s" % type(name).__name__)
    if not name or "=" in name or "\0" in name:
        raise ValueError("documentdriver.Engine: %r cannot name an environment variable" % name)
    return name


class Engine:
    """Settings for a document's calls; immutable, safe to share between threads.

    timeout: seconds one call may take (EngineTimeout past it).
    max_result: the most bytes one result may hold (EngineFailure past it).
    inherit: names of environment variables the program inherits from
    os.environ when set, read once, at the engine's first call. env: further variables, set as given. Nothing
    else of the caller's environment reaches the program. They are
    settings of the engine, not of one call.
    scratch: the directory the SDK keeps its private files in (document
    snapshots and working files, each in a directory of mode 0700); None
    is tempfile's default.
    binary: the program to use; None is the one this package ships,
    checked against its recorded SHA-256. A path given here is used as
    it is, unchecked.
    """

    timeout: float
    max_result: int
    inherit: Sequence[str]
    env: Mapping[str, str]
    scratch: Optional[str]
    binary: Optional[str]

    def __init__(self, *, timeout: float = ENGINE_TIMEOUT, max_result: int = STDOUT_CAP,
                 inherit: Sequence[str] = INHERITED, env: Optional[Mapping[str, str]] = None,
                 scratch: Optional[str] = None, binary: Optional[str] = None) -> None:
        """Check and hold the settings; a relative scratch or binary is taken from the current directory now."""
        if isinstance(inherit, (str, bytes)):
            raise TypeError("documentdriver.Engine: inherit must be a sequence of names, not one string")
        if math.isnan(timeout) or timeout <= 0:
            raise ValueError("documentdriver.Engine: timeout must be more than 0 seconds, not %r" % timeout)
        if max_result < 0:
            raise ValueError("documentdriver.Engine: max_result must not be negative, not %r" % max_result)
        variables = {_variable(name): value for name, value in (env or {}).items()}
        for name, value in variables.items():
            if not isinstance(value, str):
                raise TypeError("documentdriver.Engine: env[%r] must be a str, not %s" % (name, type(value).__name__))
            if "\0" in value:
                raise ValueError("documentdriver.Engine: env[%r] must not hold a NUL character" % name)
        self.__dict__.update(
            timeout=timeout, max_result=max_result, inherit=tuple(_variable(name) for name in inherit),
            env=MappingProxyType(variables),
            scratch=None if scratch is None else os.path.abspath(os.fsdecode(scratch)),
            binary=None if binary is None else os.path.abspath(os.fsdecode(binary)))

    def __setattr__(self, name: str, value: Any) -> None:
        """Refuse to change a setting; replace() makes a changed copy."""
        if name in _SETTINGS:
            raise AttributeError("an Engine is immutable: use replace(%s=...)" % name)
        super().__setattr__(name, value)

    def __delattr__(self, name: str) -> None:
        """Refuse to delete a setting."""
        if name in _SETTINGS:
            raise AttributeError("an Engine is immutable")
        super().__delattr__(name)

    def __repr__(self) -> str:
        """The settings, with the names of env's variables but not their values, which may be secrets."""
        shown = ["%s=%r" % (name, self.__dict__[name]) for name in _SETTINGS if name != "env"]
        return "Engine(%s, env=<%s>)" % (", ".join(shown), ", ".join(self.env))

    def __reduce__(self) -> Tuple[Any, ...]:
        """Copy and pickle by the settings alone."""
        return _rebuild, (self._settings(),)

    def _settings(self) -> Dict[str, Any]:
        """The settings as the constructor's keywords."""
        return dict({name: self.__dict__[name] for name in _SETTINGS}, env=dict(self.env))

    def _transport(self) -> Transport:
        """Return the transport this engine's calls go through, built on first use from its settings.

        Private: the only way the SDK reaches the program. Tests replace
        it to record requests.
        """
        transport: Optional[Transport] = self.__dict__.get("_process")
        if transport is None:
            environment = {name: os.environ[name] for name in self.inherit if name in os.environ}
            environment.update(self.env)
            # Two threads may both build one; it holds nothing, and setdefault keeps the first.
            transport = self.__dict__.setdefault("_process", ProcessTransport(
                binary=self.binary, timeout=self.timeout, max_result=self.max_result,
                environment=environment, scratch=self.scratch))
        return transport

    def replace(self, **changes: Any) -> "Engine":
        """Return a copy with the given settings changed (the keywords of Engine())."""
        return Engine(**dict(self._settings(), **changes))

    def version(self) -> Dict[str, Any]:
        """Return the program's version object: {"tool", "version", "contract", "formats"}."""
        return dict(self._transport().send(Request(None, "--version")).result or {})

    def help(self, format: Optional[str] = None, topic: Optional[str] = None, *more: str) -> str:
        """Return the program's own help text, or a format's: that of its command line.

        How to use this package is what the help of a format's module says.

        topic is a command, a help topic (ops, html, ...) or an operation's
        name. A topic without a format is refused (UsageError), and so are
        several topics when there is no help on one of them.
        """
        words = [word for word in (format, topic, *more) if word is not None]
        printed = self._transport().send(Request(None, "help", words, json=False)).printed
        return (printed or b"").decode("utf-8", "replace")

    def recognise(self, source: Source) -> str:
        """Return the format the document states ("docx", "pptx", "vsdx" or "xlsx").

        The program decides, from the content type of the package's main
        part; the SDK never looks at a file name. Raises the program's
        error for a file that is no package (InvalidDocumentError) or
        states no format the program knows (UsageError).
        """
        with Snapshot(self.scratch, "document").held() as snapshot:
            snapshot.fill(source)
            return self._recognise(snapshot)

    def _recognise(self, snapshot: Snapshot) -> str:
        """The format of a snapshot: that of the program's refusal of an apply without a plan.

        The program recognises the document before it checks the
        arguments, and has no command that only names the format.
        """
        try:
            self._transport().send(Request(None, "apply", [InputFile(snapshot.path)]))
        except EngineError as refusal:
            if refusal.code == "usage" and refusal.tool:
                return refusal.tool
            raise
        raise EngineFailure("documentdriver: the program did not say which format the document is")
