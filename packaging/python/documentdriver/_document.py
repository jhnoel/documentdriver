"""Document: the base of each format's generated document class (docs/python-sdk-design.md, section 3).
"""

import contextlib
import inspect
import shutil
import weakref
from types import TracebackType
from typing import (
    TYPE_CHECKING, Any, Callable, ClassVar, Dict, Iterator, List, NoReturn, Optional, Sequence, Tuple, Type, TypeVar, Union,
)

from . import _help
from ._engine import Engine, Snapshot
from ._names import check_methods
from ._plan import PlanInput, plan_bytes
from ._results import Applied, Created, EditResult, Output, Result, write_atomically
from ._run import EngineError, EngineFailure
from ._transport import InputFile, Request, Response
from ._types import Files, Path, Source

__all__ = ["Document", "Other", "Flag", "Arg", "text_bytes"]

D = TypeVar("D", bound="Document")


class Other:
    """Marks a flag value or argument that is a second document (diff's other file, validate's --against).

    value is a Document of the same format or a Source. The call gives
    the program that document; a Source is held only for the call.
    """

    def __init__(self, value: Union["Document", Source]) -> None:
        """Mark value; it is read when the call is made."""
        self.value = value

    @contextlib.contextmanager
    def _held(self, engine: Engine) -> Iterator[Snapshot]:
        """Hold the document's snapshot for a call: the Document's own, or a new one of the Source."""
        if isinstance(self.value, Document):
            with self.value._held() as snapshot:
                yield snapshot
        else:
            with Snapshot(engine.scratch, "document").held() as snapshot:
                snapshot.fill(self.value)
                yield snapshot


# One flag as generated code passes it: its name as the program spells
# it ("--ignore-case") and its value. None and False leave the flag out;
# True gives the bare flag; a str or number is sent as --name=value (an
# int without a fraction, a float as repr gives it); a list or tuple is
# its items joined with "," (an empty one is a ValueError); an Other is the path of its document.
Flag = Tuple[str, Union[None, bool, str, int, float, Sequence[Union[str, int, float]], Other]]

# One positional argument after the document: text, or a second document.
Arg = Union[str, Other]


def _word(value: Any) -> str:
    """One flag value, or one item of a list, as the program reads it; TypeError for what is no str or number."""
    if isinstance(value, str):
        return str.__str__(value)
    if isinstance(value, int) and not isinstance(value, bool):
        return int.__repr__(value)
    if isinstance(value, float):
        return float.__repr__(value)  # not repr(), which a subclass (numpy.float64) changes
    raise TypeError("documentdriver: a value must be a str or a number, not %s" % type(value).__name__)


@contextlib.contextmanager
def _arguments(engine: Engine, flags: Sequence[Flag],
               args: Sequence[Union[Arg, InputFile]]) -> Iterator[List[Union[str, InputFile]]]:
    """A command's arguments: the flags, "--", then args, so no text in args is read as a flag.

    The documents of Other values are held until the with block ends.
    """
    words: List[Union[str, InputFile]] = []
    with contextlib.ExitStack() as held:
        for name, value in flags:
            if value is None or value is False:
                continue
            if value is True:
                words.append(name)
            elif isinstance(value, Other):
                words += [name, InputFile(held.enter_context(value._held(engine)).path)]
            elif isinstance(value, Sequence) and not isinstance(value, (str, bytes, bytearray, memoryview)):
                if not value:  # the program reads an empty value as no filter: everything
                    raise ValueError("documentdriver: %s must not be an empty list; leave it out for no choice" % name)
                words.append("%s=%s" % (name, ",".join(_word(item) for item in value)))
            else:
                words.append("%s=%s" % (name, _word(value)))
        words.append("--")
        for arg in args:
            if isinstance(arg, Other):
                words.append(InputFile(held.enter_context(arg._held(engine)).path))
            elif isinstance(arg, (str, InputFile)):
                words.append(arg)
            else:
                raise TypeError("documentdriver: an argument must be a str, not %s" % type(arg).__name__)
        yield words


def _object(response: Response) -> Dict[str, Any]:
    """The JSON object of a response to a request for one, without saved, the path of a private file."""
    return {key: value for key, value in (response.result or {}).items() if key != "saved"}


def _written(response: Response, snapshot: Snapshot) -> bool:
    """Whether the program wrote the snapshot's file, which is then hashed and held to the result.

    EngineFailure when the file and the result disagree, so that a
    Document never stands for other bytes than the result describes.
    """
    result = response.result or {}
    if response.wrote_output != ("saved" in result):
        raise EngineFailure("documentdriver: the result and the file written disagree on whether there is one")
    if not response.wrote_output:
        return False
    snapshot.adopt()
    if result.get("new_base") != snapshot.base:
        raise EngineFailure("documentdriver: the file written has the hash %s, but the result says %s"
                            % (snapshot.base, result.get("new_base")))
    return True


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

    def __init_subclass__(cls) -> None:
        """Have each method of a format's class say what to write for a keyword it has not."""
        super().__init_subclass__()
        check_methods(cls)

    def __init__(self) -> None:
        """Not a constructor for callers: use open() or the format's create()."""
        raise TypeError("make a document with %s.open() or the format's create()" % type(self).__qualname__)

    _snapshot: Snapshot
    _engine: Engine
    _lease: "weakref.finalize[Any, Any]"

    @classmethod
    def _of(cls: Type[D], snapshot: Snapshot, engine: Engine) -> D:
        """A document on a snapshot, with a lease of its own that close() or collection gives back."""
        document = cls.__new__(cls)
        document._snapshot = snapshot
        document._engine = engine
        document._lease = weakref.finalize(document, snapshot.release, snapshot.acquire())
        return document

    @contextlib.contextmanager
    def _held(self) -> Iterator[Snapshot]:
        """Hold the snapshot for a call; ValueError when this document is closed."""
        if not self._lease.alive:
            raise ValueError("documentdriver: the document is closed")
        with self._snapshot.held() as snapshot:
            yield snapshot

    def __repr__(self) -> str:
        """The class and the base."""
        return "<%s.%s %s>" % (type(self).__module__, type(self).__qualname__, self.base)

    def __reduce_ex__(self, protocol: Any) -> NoReturn:
        """Refuse to copy or pickle: the file belongs to this process."""
        raise TypeError("a Document cannot be copied or pickled: use with_engine(), or to_bytes() and open()")

    @classmethod
    def open(cls: Type[D], source: Source, *, engine: Optional[Engine] = None) -> D:
        """Return the document at a path, in bytes, or read from a binary file object.

        Raises OSError when the path cannot be read. engine is the
        settings every command of this document, and of the documents
        made from it, runs with; None is Engine().
        """
        engine = engine or Engine()
        with Snapshot(engine.scratch, "document." + cls.format).held() as snapshot:
            snapshot.fill(source)
            return cls._of(snapshot, engine)

    @property
    def base(self) -> str:
        """The document's hash, "sha256:" and the hex SHA-256 of its bytes: what results call base."""
        return self._snapshot.base

    @property
    def engine(self) -> Engine:
        """The settings this document's commands run with."""
        return self._engine

    def with_engine(self: D, engine: Engine) -> D:
        """Return this same snapshot under other settings; no bytes are copied."""
        with self._held() as snapshot:
            return self._of(snapshot, engine)

    def to_bytes(self) -> bytes:
        """Return the document's bytes."""
        with self._held() as snapshot, open(snapshot.path, "rb") as f:
            return f.read()

    def save(self, path: Path) -> None:
        """Write the document to path: a temporary file beside it, then an atomic replace."""
        with self._held() as snapshot, open(snapshot.path, "rb") as f:
            write_atomically(path, lambda target: shutil.copyfileobj(f, target))

    def close(self) -> None:
        """Give up the snapshot. Later commands raise ValueError; closing twice is allowed."""
        self._lease()

    def __enter__(self: D) -> D:
        """Return this document; leaving the with block closes it."""
        with self._held():
            return self

    def __exit__(self, exc_type: Optional[Type[BaseException]], exc: Optional[BaseException],
                 tb: Optional[TracebackType]) -> None:
        """Close the document."""
        self.close()

    if not TYPE_CHECKING:  # a checker would take every name for one the class has
        def __getattr__(self, name: str) -> Any:
            """Refuse a name the class has not; for a method that other formats have, say what to use."""
            use = _help.INSTEAD.get(getattr(type(self), "format", None), {}).get(name)
            raise AttributeError("a %s document has no %s()%s" % (type(self).format, name, ": " + use) if use else
                                 "%r object has no attribute %r" % (type(self).__name__, name))

    @classmethod
    def help(cls, topic: Optional[str] = None, *more: str, engine: Optional[Engine] = None) -> str:
        """Return how to work with the format, or what a method, a topic ("ops" lists the operations) or an operation does.

        With several topics it returns their texts in order. One there is
        no help on is then a line that says so and names the nearest;
        EngineError is raised only when there is none on any.
        """
        if more:
            return _pages(lambda t: cls.help(t, engine=engine), [t for t in (topic, *more) if t is not None])
        if topic is None:
            return _help.OVERVIEWS[cls.format]
        method = getattr(cls, topic) if topic in vars(cls) else None
        if callable(method) and method.__doc__:  # python -OO leaves out the docstrings
            sign = inspect.signature(method)
            names = [p.replace(annotation=p.empty) for name, p in sign.parameters.items() if name != "self"]
            call = sign.replace(parameters=names, return_annotation=sign.empty)
            return "%s%s\n\n%s\n" % (topic, call, inspect.cleandoc(method.__doc__))
        text = (engine or Engine()).help(cls.format, topic)
        # A schema is JSON, and its texts stay the program's.
        for said, words in () if text.startswith("{") else _help.WORDS[cls.format]:
            text = text.replace(said, words)
        return text

    def _send(self, command: str, flags: Sequence[Flag], args: Sequence[Arg], *, json: bool = True,
              stdin: Optional[bytes] = None, files: Optional[Files] = None, output: Optional[str] = None) -> Response:
        """Send one command with the snapshot as its document."""
        with self._held() as snapshot, \
                _arguments(self._engine, flags, [InputFile(snapshot.path), *args]) as words:
            return self._engine._transport().send(
                Request(self.format, command, words, json=json, stdin=stdin, files=files, output=output))

    @classmethod
    def _send_create(cls, engine: Engine, content: Optional[bytes], flags: Sequence[Flag],
                     files: Optional[Files], output: str) -> Response:
        """Send create, which has no document and is refused without an output, on a dry run too.

        The program wants its input named: without a plan or HTML that is --empty.
        """
        if content is None and not any(flag == "--html" and value is not None for flag, value in flags):
            flags = [*flags, ("--empty", True)]
        with _arguments(engine, flags, () if content is None else ("-",)) as words:
            return engine._transport().send(
                Request(cls.format, "create", words, stdin=content, files=files, output=output))

    # What generated code calls. Each sends one command of this format,
    # with the snapshot as its document, through the engine's transport.

    def _json(self, command: str, flags: Sequence[Flag] = (), args: Sequence[Arg] = ()) -> Result:
        """Run a command whose result is JSON."""
        return Result(_object(self._send(command, flags, args)))

    def _text(self, command: str, flags: Sequence[Flag] = (), args: Sequence[Arg] = ()) -> str:
        """Run a command that prints text (SVG, XML), decoded as UTF-8 with replacement."""
        return self._bytes(command, flags, args).decode("utf-8", "replace")

    def _bytes(self, command: str, flags: Sequence[Flag] = (), args: Sequence[Arg] = ()) -> bytes:
        """Run a command and return what it printed, undecoded."""
        return self._send(command, flags, args, json=False).printed or b""

    def _file(self, command: str, flags: Sequence[Flag] = (), args: Sequence[Arg] = ()) -> Output:
        """Run a command that writes a file; the Output holds its bytes."""
        with self._held(), Snapshot(self._engine.scratch, "output").held() as made:
            response = self._send(command, flags, args, output=made.path)
            if not response.wrote_output:
                raise EngineFailure("documentdriver: the program reported success but wrote no file")
            with open(made.path, "rb") as f:
                return Output(_object(response), f.read())

    def _apply(self: D, plan: PlanInput, flags: Sequence[Flag] = (), *, files: Optional[Files] = None) -> "Applied[D]":
        """Run apply with the plan; the file it writes, or for a no-op this snapshot, becomes the new Document."""
        content = plan_bytes(plan, self.format)
        with self._held() as snapshot, Snapshot(self._engine.scratch, "document." + self.format).held() as made:
            response = self._send("apply", flags, ("-",), stdin=content, files=files, output=made.path)
            written = _written(response, made)
            # A no-op gets a Document of its own on this snapshot, so that
            # closing either one never closes the other.
            return Applied(_object(response), self._of(made if written else snapshot, self._engine), written)

    def _dry_run(self, plan: PlanInput, flags: Sequence[Flag] = (), *, files: Optional[Files] = None) -> EditResult:
        """Run apply as a dry run with the plan."""
        response = self._send("apply", [*flags, ("--dry-run", True)], ("-",),
                              stdin=plan_bytes(plan, self.format), files=files)
        return EditResult(_object(response))

    @classmethod
    def _create(cls: Type[D], content: Optional[bytes], flags: Sequence[Flag] = (), *,
                files: Optional[Files] = None, engine: Optional[Engine] = None) -> "Created[D]":
        """Run create; content (HTML or a plan) is its input, None leaves it out."""
        engine = engine or Engine()
        with Snapshot(engine.scratch, "document." + cls.format).held() as made:
            response = cls._send_create(engine, content, flags, files, made.path)
            if not _written(response, made):
                raise EngineFailure("documentdriver: the program reported success but wrote no document")
            return Created(_object(response), cls._of(made, engine), True)

    @classmethod
    def _create_dry_run(cls, content: Optional[bytes], flags: Sequence[Flag] = (), *,
                        files: Optional[Files] = None, engine: Optional[Engine] = None) -> EditResult:
        """Run create as a dry run."""
        engine = engine or Engine()
        with Snapshot(engine.scratch, "document." + cls.format).held() as made:
            return EditResult(_object(cls._send_create(engine, content, [*flags, ("--dry-run", True)],
                                                       files, made.path)))


def _pages(help: Callable[[str], str], topics: Sequence[str]) -> str:
    """The texts of several help topics, in order; when one is refused, only the refusal of each that is."""
    texts: List[str] = []
    refused: List[EngineError] = []
    for topic in topics:
        try:
            texts.append(help(topic))
        except EngineError as e:
            refused.append(e)
    if refused:
        first = refused[0]
        raise type(first)(first.tool, [error for e in refused for error in e.errors], first.exit_code)
    return "\n".join(texts)


def text_bytes(text: Any) -> bytes:
    """Return text as the bytes to send: a str as UTF-8, bytes as given; TypeError for anything else."""
    if isinstance(text, str):
        return text.encode("utf-8")
    if isinstance(text, (bytes, bytearray, memoryview)):
        return bytes(text)
    raise TypeError("documentdriver: text must be str or bytes, not %s" % type(text).__name__)
