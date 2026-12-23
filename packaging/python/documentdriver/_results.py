"""What the SDK's calls return (docs/python-sdk-design.md, section 3).

A result is the program's JSON object, read-only, with a few properties
for the keys the contract (docs/contract.md, section 4) gives every
result of its kind. A property never invents a value: it is the key's
value, or None when the result has no such key. Keys the SDK does not
know stay reachable by subscript and in raw.
"""

import errno
import os
import stat
from typing import TYPE_CHECKING, IO, Any, Callable, Dict, Generic, Iterator, List, Mapping, Optional, TypeVar, cast

from ._types import Path

__all__ = ["Result", "EditResult", "Applied", "Created", "Output"]

D = TypeVar("D")


def write_atomically(path: Path, fill: Callable[[IO[bytes]], object]) -> None:
    """Replace the file at path with what fill writes, all or nothing.

    fill writes a temporary file beside the target, which is synced and
    renamed over it. A symlink stays and the file it leads to is
    replaced. An existing file keeps its permissions, and its owner and
    group where the system allows it; a new one gets those of any new
    file. A path that is no regular file (a device, a pipe) or names an
    open descriptor (/dev/stdout, /dev/fd/1) is written to directly. Raises OSError and leaves no temporary file.
    """
    name = os.fsdecode(path)
    if not name:
        raise FileNotFoundError(errno.ENOENT, os.strerror(errno.ENOENT), name)
    # Links are resolved only past the direct writes: a pipe's link in
    # /proc leads to no path at all.
    old: Optional[os.stat_result]
    try:
        old = os.stat(name)
    except FileNotFoundError:
        old = None
    if name.endswith(os.sep) or (old is not None and stat.S_ISDIR(old.st_mode)):
        raise IsADirectoryError(errno.EISDIR, os.strerror(errno.EISDIR), name)
    if (old is not None and not stat.S_ISREG(old.st_mode)) or _is_descriptor(name):
        with open(name, "wb") as f:
            fill(f)
        return
    target = os.path.realpath(name)
    # A new file's mode is subject to the umask, as any file's is. One
    # that replaces another stays private until it has that one's mode.
    temporary = os.path.join(os.path.dirname(target), ".documentdriver-%s.tmp" % os.urandom(8).hex())
    descriptor = os.open(temporary, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o666 if old is None else 0o600)
    try:
        with open(descriptor, "wb") as f:
            fill(f)
            f.flush()
            if old is not None:
                _keep_access(f.fileno(), old)
            os.fsync(f.fileno())
        os.replace(temporary, target)
    except BaseException:
        try:
            os.unlink(temporary)
        except FileNotFoundError:
            pass  # the interrupt came after the replace
        raise


def _is_descriptor(name: str) -> bool:
    """Whether a path names a descriptor of a process, whose file is not to be replaced behind it."""
    path = os.path.abspath(name)
    return path in ("/dev/stdout", "/dev/stderr") or path.startswith(("/dev/fd/", "/proc/"))


def _keep_access(descriptor: int, old: os.stat_result) -> None:
    """Give an open file the mode of the file it replaces, and its owner and group where the system allows it."""
    new = os.fstat(descriptor)
    try:
        if new.st_gid != old.st_gid:
            os.fchown(descriptor, -1, old.st_gid)
        if new.st_uid != old.st_uid:
            os.fchown(descriptor, old.st_uid, -1)
    except OSError:
        pass  # only a privileged user may give a file away; save promises the bytes
    os.fchmod(descriptor, stat.S_IMODE(old.st_mode) & 0o777)


class Result(Mapping[str, Any]):
    """One JSON result of the program: a read-only mapping of its keys."""

    def __init__(self, data: Dict[str, Any]) -> None:
        """Wrap a parsed JSON object, which is not copied."""
        self._data = data

    def __getitem__(self, key: str) -> Any:
        """The value of a key; KeyError when the result has no such key."""
        return self._data[key]

    def __iter__(self) -> Iterator[str]:
        """The keys, in the order the program gave them."""
        return iter(self._data)

    def __len__(self) -> int:
        """The number of keys."""
        return len(self._data)

    def __repr__(self) -> str:
        """The class and the JSON object."""
        return "%s(%r)" % (type(self).__name__, self._data)

    if not TYPE_CHECKING:  # a checker would take every name for one the class has
        def __getattr__(self, name: str) -> Any:
            """Refuse a name the class has not, saying where its value is."""
            says = "%r object has no attribute %r" % (type(self).__name__, name)
            if name == "result":
                says += ": it is the result itself, a mapping"
            elif not name.startswith("_") and name in self._data:
                says += ": write result[%r]" % name
            raise AttributeError(says)

    @property
    def raw(self) -> Dict[str, Any]:
        """The parsed JSON object itself."""
        return self._data

    @property
    def format(self) -> str:
        """The format the command ran as: "docx", "pptx", "vsdx" or "xlsx"."""
        return cast(str, self._data.get("format"))

    @property
    def base(self) -> Optional[str]:
        """The hash of the document read ("sha256:..."), or None when the result has none."""
        return self._data.get("base")

    @property
    def notes(self) -> Optional[List[Dict[str, Any]]]:
        """What the program left out or could not read, [{"at", "reason"}]; [] means complete."""
        return self._data.get("notes")


class EditResult(Result):
    """The edit result of apply, create and their dry runs (contract, section 4)."""

    def __init__(self, data: Dict[str, Any], written: bool = False) -> None:
        """Hold the result, and whether the call made a document."""
        super().__init__(data)
        self._written = written

    @property
    def dry_run(self) -> bool:
        """True when the call was a dry run."""
        return self._data.get("dry_run") is True

    @property
    def written(self) -> bool:
        """True when the call made a document. False on a dry run and for a no-op."""
        return self._written

    @property
    def new_base(self) -> Optional[str]:
        """The hash of the document written; equal to base for a no-op; None on a dry run."""
        return self._data.get("new_base")

    @property
    def aliases(self) -> Optional[Dict[str, str]]:
        """Each `as` name and the address it got."""
        return self._data.get("aliases")

    @property
    def changed(self) -> Optional[List[Any]]:
        """Every new or changed unit: as read shows it, or its address with changed="ids"."""
        return self._data.get("changed")

    @property
    def deleted(self) -> Optional[List[str]]:
        """Addresses the input had that no longer exist."""
        return self._data.get("deleted")

    @property
    def hazards(self) -> Optional[List[Dict[str, Any]]]:
        """Where the document now contradicts itself, [{"kind", "id", "detail", "new"}]."""
        return self._data.get("hazards")

    @property
    def parts(self) -> Optional[List[str]]:
        """The package parts whose bytes differ from the input's."""
        return self._data.get("parts")


class Applied(EditResult, Generic[D]):
    """The result of apply, with the document after the plan.

    document is a new snapshot when the plan changed something. For a
    no-op (written is False) the program writes nothing, and document has
    the bytes and base of the one the plan was applied to. Either way it
    is a Document of its own: closing one never closes the other.
    """

    def __init__(self, data: Dict[str, Any], document: D, written: bool = False) -> None:
        """Hold the result and the document it is about."""
        super().__init__(data, written)
        self._document = document

    @property
    def document(self) -> D:
        """The document as the plan left it."""
        return self._document


class Created(EditResult, Generic[D]):
    """The result of create, with the new document."""

    def __init__(self, data: Dict[str, Any], document: D, written: bool = False) -> None:
        """Hold the result and the document it is about."""
        super().__init__(data, written)
        self._document = document

    @property
    def document(self) -> D:
        """The new document."""
        return self._document


class Output(Result):
    """The result of a command that writes a file (render, media), with the file's bytes."""

    def __init__(self, data: Dict[str, Any], content: bytes) -> None:
        """Hold the result and the bytes of the file it reports."""
        super().__init__(data)
        self._content = content

    @property
    def content(self) -> bytes:
        """The bytes of the file the program wrote."""
        return self._content

    def save(self, path: Path) -> None:
        """Write content to path, replacing it atomically."""
        write_atomically(path, lambda f: f.write(self._content))
