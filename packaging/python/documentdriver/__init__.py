"""The documentdriver program, as a static binary.

This wheel carries the one documentdriver executable for one platform. It
reads, edits and creates docx, pptx, vsdx and xlsx documents; its command
line, results and errors follow the agent contract
(docs/contract.md in the documentdriver repository). run() makes one call
in a private directory and returns the parsed result, or raises
EngineError with the contract's errors:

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

import csv
import hashlib
import os
import stat
import sysconfig

from ._digests import DIGESTS, TOOLS, VERSION
from ._run import DEFAULT_TIMEOUT, STDERR_CAP, STDOUT_CAP, EngineError, Run, run

__all__ = ["binary", "command", "names", "run", "Run", "EngineError", "DEFAULT_TIMEOUT",
           "STDOUT_CAP", "STDERR_CAP", "__version__"]

__version__ = VERSION

_HERE = os.path.dirname(os.path.abspath(__file__))
_checked = set()


_PROGRAM = "documentdriver"


def names():
    """Return the formats the program has, sorted: what run() and command() take as `tool`."""
    return list(TOOLS)


def command(tool):
    """Return [path, tool], the argv prefix of one format's commands ("docx", "pptx", "vsdx", "xlsx")."""
    if tool not in TOOLS:
        raise ValueError("documentdriver has no format %r (it has: %s)" % (tool, ", ".join(TOOLS)))
    return [binary(), tool]


def _installed(name):
    """Return where the installer put the program `name`.

    The wheel ships it in its scripts directory, which the installer
    copies to the environment's bin/ (a venv, --user, --prefix, --target
    or a uv tool all differ), so the path comes from this distribution's
    own RECORD, beside the package; then bin/ beside the package (where
    pip install --target puts it); then the interpreter's scripts
    directory. Raises RuntimeError when neither has it.
    """
    site = os.path.dirname(_HERE)
    record = os.path.join(site, "%s-%s.dist-info" % (_PROGRAM, VERSION), "RECORD")
    tried = []
    try:
        with open(record, newline="", encoding="utf-8") as f:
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
    raise RuntimeError(
        "documentdriver: the %s program is not installed beside this package (looked in %s); "
        "reinstall documentdriver==%s" % (name, ", ".join(tried) or record, VERSION)
    )


def binary(name=_PROGRAM):
    """Return the absolute path of the bundled documentdriver executable.

    The first call hashes it and compares the digest recorded at build
    time; a mismatch raises RuntimeError. It also restores the executable
    bit if an installer dropped it. There is one executable: any other
    name, "docx" included, is a ValueError (see command()).
    """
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
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    got = h.hexdigest()
    if got != want:
        raise RuntimeError(
            "documentdriver: %s has SHA-256 %s, but this wheel recorded %s; "
            "reinstall documentdriver==%s" % (path, got, want, VERSION)
        )
    mode = os.stat(path).st_mode
    if mode & stat.S_IXUSR == 0:
        os.chmod(path, mode | stat.S_IXUSR | stat.S_IXGRP | stat.S_IXOTH)
    _checked.add(path)
    return path
