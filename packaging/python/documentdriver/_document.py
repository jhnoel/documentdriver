"""Document: the base of each format's generated document class (docs/python-sdk-design.md, section 3).

Interface stub: chunk RUNTIME implements it. The signatures are normative.
"""

import os
from types import TracebackType
from typing import Any, ClassVar, Optional, Sequence, Tuple, Type, TypeVar, Union

from ._engine import Engine
from ._plan import PlanInput
from ._results import Applied, Created, EditResult, Output, Result
from ._types import Files, Source

__all__ = ["Document", "Other", "Flag", "Arg", "text_bytes"]

D = TypeVar("D", bound="Document")


class Other:
    """Marks a flag value or argument that is a second document (diff's other file, validate's --against).

    value is a Document of the same format or a Source. The call gives
    the program that document; a Source is held only for the call.
    """

    def __init__(self, value: Union["Document", Source]) -> None:
        raise NotImplementedError


# One flag as generated code passes it: its name as the program spells
# it ("--ignore-case") and its value. None and False leave the flag out;
# True gives the bare flag; a str or number is sent as --name=value (an
# int without a fraction, a float as repr gives it); a list or tuple is
# its items joined with ","; an Other is the path of its document.
Flag = Tuple[str, Union[None, bool, str, int, float, Sequence[Union[str, int, float]], Other]]

# One positional argument after the document: text, or a second document.
Arg = Union[str, Other]


class Document:
    """One document, held as an immutable snapshot of its bytes.

    open() copies the source once into a private file; every call then
    reads that file, which never changes. apply() leaves this document as it is and returns the
    edited one as a new Document. The private file is removed when no
    Document uses it any more (close(), the with statement, garbage
    collection or interpreter exit). A Document is safe to use from
    several threads at once.

    A format's class (documentdriver.docx.Document, ...) subclasses this
    with one method per command of the format. Opening does not check
    the file: a file that is not a package, or not of this format, is
    refused by the first command (InvalidDocumentError).
    """

    format: ClassVar[str] = ""

    def __init__(self) -> None:
        """Not a constructor for callers: use open() or the format's create()."""
        raise NotImplementedError

    @classmethod
    def open(cls: Type[D], source: Source, *, engine: Optional[Engine] = None) -> D:
        """Return the document at a path, in bytes, or read from a binary file object.

        Raises OSError when the path cannot be read. engine is the
        settings every command of this document, and of the documents
        made from it, runs with; None is Engine().
        """
        raise NotImplementedError

    @property
    def base(self) -> str:
        """The document's hash, "sha256:" and the hex SHA-256 of its bytes: what results call base."""
        raise NotImplementedError

    @property
    def engine(self) -> Engine:
        """The settings this document's commands run with."""
        raise NotImplementedError

    def with_engine(self: D, engine: Engine) -> D:
        """Return this same snapshot under other settings; no bytes are copied."""
        raise NotImplementedError

    def to_bytes(self) -> bytes:
        """Return the document's bytes."""
        raise NotImplementedError

    def save(self, path: Union[str, "os.PathLike[str]"]) -> None:
        """Write the document to path: a temporary file beside it, then an atomic replace."""
        raise NotImplementedError

    def close(self) -> None:
        """Give up the snapshot. Later commands raise ValueError; closing twice is allowed."""
        raise NotImplementedError

    def __enter__(self: D) -> D:
        raise NotImplementedError

    def __exit__(self, exc_type: Optional[Type[BaseException]], exc: Optional[BaseException],
                 tb: Optional[TracebackType]) -> None:
        raise NotImplementedError

    @classmethod
    def help(cls, topic: Optional[str] = None, *, engine: Optional[Engine] = None) -> str:
        """Return the format's help text: its overview, or a command's, a topic's or an operation's."""
        raise NotImplementedError

    # What generated code calls. Each sends one command of this format,
    # with the snapshot as its document, through the engine's transport.

    def _json(self, command: str, flags: Sequence[Flag] = (), args: Sequence[Arg] = ()) -> Result:
        """Run a command whose result is JSON."""
        raise NotImplementedError

    def _text(self, command: str, flags: Sequence[Flag] = (), args: Sequence[Arg] = ()) -> str:
        """Run a command that prints text (SVG, XML), decoded as UTF-8 with replacement."""
        raise NotImplementedError

    def _bytes(self, command: str, flags: Sequence[Flag] = (), args: Sequence[Arg] = ()) -> bytes:
        """Run a command and return what it printed, undecoded."""
        raise NotImplementedError

    def _file(self, command: str, flags: Sequence[Flag] = (), args: Sequence[Arg] = ()) -> Output:
        """Run a command that writes a file; the Output holds its bytes."""
        raise NotImplementedError

    def _apply(self: D, plan: PlanInput, flags: Sequence[Flag] = (), *, files: Optional[Files] = None) -> "Applied[D]":
        """Run apply with the plan; the file it writes becomes the new Document."""
        raise NotImplementedError

    def _dry_run(self, plan: PlanInput, flags: Sequence[Flag] = (), *, files: Optional[Files] = None) -> EditResult:
        """Run apply as a dry run with the plan."""
        raise NotImplementedError

    @classmethod
    def _create(cls: Type[D], content: Optional[bytes], flags: Sequence[Flag] = (), *,
                files: Optional[Files] = None, engine: Optional[Engine] = None) -> "Created[D]":
        """Run create; content (HTML or a plan) is its input, None leaves it out."""
        raise NotImplementedError

    @classmethod
    def _create_dry_run(cls, content: Optional[bytes], flags: Sequence[Flag] = (), *,
                        files: Optional[Files] = None, engine: Optional[Engine] = None) -> EditResult:
        """Run create as a dry run."""
        raise NotImplementedError


def text_bytes(text: Any) -> bytes:
    """Return text as the bytes to send: a str as UTF-8, bytes as given; TypeError for anything else."""
    raise NotImplementedError
