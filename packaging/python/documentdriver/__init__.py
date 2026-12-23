"""Read, edit and create docx, pptx, vsdx and xlsx documents.

Each format has a module with a Document class, a Plan builder and, for
the formats that have it, create():

    from documentdriver import docx
    doc = docx.open("report.docx")               # or bytes, or a binary file object
    at = doc.find("draft")["matches"][0]["id"]
    plan = docx.Plan(change_mode="track", author="Ada")
    plan.text_replace(at=at, select="draft", with_="final")
    doc.apply(plan).document.save("final.docx")  # doc itself never changes

open() here takes the format from the document. A refusal is an
EngineError, with one subclass per error code in documentdriver.errors;
any other failure of a call is an EngineFailure.

This wheel carries the one documentdriver executable for one platform;
its command line, results and errors follow the agent contract
(docs/contract.md in the documentdriver repository). run() is the
low-level way to it: it makes one call in a private directory and returns
the parsed result, or raises EngineError with the contract's errors:

    import documentdriver
    facts, _ = documentdriver.run("docx", ["read", "in.docx"], {"in.docx": data})
    res, out = documentdriver.run("docx", ["apply", "in.docx", "-", "-o", "out.docx"],
                                  {"in.docx": data}, stdin=plan, output="out.docx")

run(None, ...) leaves the format out: the program takes it from the
document, and the result's "format" says which it was.

command("docx") returns the argv prefix of one format's commands, and
binary() the executable's path, to run it yourself. Installing the wheel
also puts the documentdriver command on PATH (pip install, uv tool
install, uvx), and python -m documentdriver runs it.

binary() checks the file against the SHA-256 recorded when the wheel was
built and raises if it differs, so a damaged or replaced install fails
loudly instead of running something else.
"""

import builtins
import csv
import hashlib
import os
import stat
import sysconfig
from typing import Any, Dict, List, Optional, Set

from . import errors as errors
from ._build import DIGESTS, TOOLS, VERSION, format_name
from ._document import Document as _Document
from ._engine import Engine, Snapshot as _Snapshot
from ._results import Applied, Created, EditResult, Output, Result
from ._run import DEFAULT_TIMEOUT, STDERR_CAP, STDOUT_CAP, EngineError, EngineFailure, EngineTimeout, Run, run
from ._types import Source as _Source

__all__ = ["binary", "command", "names", "run", "Run", "EngineError", "DEFAULT_TIMEOUT",
           "STDOUT_CAP", "STDERR_CAP", "__version__", "Engine", "EngineFailure", "EngineTimeout", "Result",
           "EditResult", "Applied", "Created", "Output", "errors", "recognise", "version"]
# open and help are left out: import * would hide the builtins.

__version__ = VERSION

_HERE = os.path.dirname(os.path.abspath(__file__))
_checked: Set[str] = set()


_PROGRAM = "documentdriver"


def names() -> List[str]:
    """Return the formats the program has, sorted: what run() and command() take as `tool`."""
    return list(TOOLS)


def command(tool: str) -> List[str]:
    """Return [path, tool], the argv prefix of one format's commands ("docx", "pptx", "vsdx", "xlsx")."""
    tool = format_name(tool)
    if tool not in TOOLS:
        raise ValueError("documentdriver has no format %r (it has: %s)" % (tool, ", ".join(TOOLS)))
    return [binary(), tool]


def _installed(name: str) -> str:
    """Return where the installer put the program `name`.

    The wheel ships it in its scripts directory, which the installer
    copies to the environment's bin/ (a venv, --user, --prefix, --target
    or a uv tool all differ), so the path comes from this distribution's
    own RECORD, beside the package; then bin/ beside the package (where
    pip install --target puts it); then the interpreter's scripts
    directory. Raises EngineFailure when neither has it.
    """
    site = os.path.dirname(_HERE)
    record = os.path.join(site, "%s-%s.dist-info" % (_PROGRAM, VERSION), "RECORD")
    tried = []
    try:
        with builtins.open(record, newline="", encoding="utf-8") as f:
            for row in csv.reader(f):
                parts = row[0].replace("\\", "/").split("/") if row else []
                if len(parts) >= 2 and parts[-1] == name and parts[-2] in ("bin", "Scripts") and parts[0] != _PROGRAM:
                    tried.append(os.path.normpath(os.path.join(site, row[0])))
    except OSError:
        pass
    tried.append(os.path.join(site, "bin", name))  # pip install --target: RECORD names a temporary layout
    scripts = sysconfig.get_path("scripts")
    if scripts:
        tried.append(os.path.join(scripts, name))
    for path in tried:
        if os.path.isfile(path):
            return path
    raise EngineFailure(
        "documentdriver: the %s program is not installed beside this package (looked in %s); "
        "reinstall documentdriver==%s" % (name, ", ".join(tried) or record, VERSION)
    )


def _built() -> str:
    """The program of a source checkout: $DOCUMENTDRIVER_BINARY, or bin/documentdriver, which make build writes."""
    root = os.path.dirname(os.path.dirname(os.path.dirname(_HERE)))
    path = os.path.abspath(os.environ.get("DOCUMENTDRIVER_BINARY") or os.path.join(root, "bin", _PROGRAM))
    if not os.path.isfile(path):
        raise EngineFailure("documentdriver: no program at %s; run make build, or set DOCUMENTDRIVER_BINARY" % path)
    return path


def binary(name: str = _PROGRAM) -> str:
    """Return the absolute path of the bundled documentdriver executable.

    The first call hashes it and compares the digest recorded at build
    time; a mismatch raises EngineFailure, a RuntimeError. It also restores the executable
    bit if an installer dropped it. There is one executable: any other
    name, "docx" included, is a ValueError (see command()).

    A source checkout records no digest: there it is
    $DOCUMENTDRIVER_BINARY, or the checkout's own build, unchecked. An
    installed wheel ignores that variable.
    """
    if not DIGESTS and name == _PROGRAM:
        return _built()
    want = DIGESTS.get(name)
    if want is None:
        raise ValueError(
            "documentdriver has no binary %r: it is one program, %s; "
            "command(%r) gives the argv prefix of a format's commands" % (name, _PROGRAM, name)
        )
    path = _installed(name)
    if path in _checked:
        return path
    h = hashlib.sha256()
    with builtins.open(path, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    got = h.hexdigest()
    if got != want:
        raise EngineFailure(
            "documentdriver: %s has SHA-256 %s, but this wheel recorded %s; "
            "reinstall documentdriver==%s" % (path, got, want, VERSION)
        )
    mode = os.stat(path).st_mode
    if mode & stat.S_IXUSR == 0:
        os.chmod(path, mode | stat.S_IXUSR | stat.S_IXGRP | stat.S_IXOTH)
    _checked.add(path)
    return path


def open(source: _Source, *, engine: Optional[Engine] = None) -> _Document:
    """Return the document at a path, in bytes, or read from a binary file object, as its format's Document.

    The program says which format it is, from the document itself, never
    from its name. Raises what recognise() raises, and OSError when the
    path cannot be read.
    """
    from ._formats import DOCUMENTS  # late: it imports every format's module

    engine = engine or Engine()
    with _Snapshot(engine.scratch, "document").held() as snapshot:
        snapshot.fill(source)
        format = engine._recognise(snapshot)
        if format not in DOCUMENTS:
            raise EngineFailure("documentdriver: this package has no module for the format %r" % format)
        return DOCUMENTS[format]._of(snapshot, engine)


def recognise(source: _Source, *, engine: Optional[Engine] = None) -> str:
    """Return the format the document states: "docx", "pptx", "vsdx" or "xlsx" (see Engine.recognise)."""
    return (engine or Engine()).recognise(source)


def version(*, engine: Optional[Engine] = None) -> Dict[str, Any]:
    """Return the program's version object: {"tool", "version", "contract", "formats"}."""
    return (engine or Engine()).version()


def help(format: Optional[str] = None, topic: Optional[str] = None, *more: str,
         engine: Optional[Engine] = None) -> str:
    """Return the help of a format's Document class (see docx.Document.help), or without a format the program's own."""
    from ._formats import DOCUMENTS  # late: it imports every format's module

    format = None if format is None else format_name(format)
    if format in DOCUMENTS:
        return DOCUMENTS[format].help(topic, *more, engine=engine)
    return (engine or Engine()).help(format, topic, *more)
