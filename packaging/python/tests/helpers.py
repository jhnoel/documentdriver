"""What the SDK's tests share: a scratch directory that must end empty, stand-in programs, a recording transport."""

import binascii
import json
import os
import shutil
import struct
import subprocess
import sys
import tempfile
import unittest
import zlib
from typing import Any, Callable, Dict, List, Mapping, Optional, Sequence

import documentdriver
from documentdriver._document import Document, Other
from documentdriver._transport import Request, Response, Transport

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
PACKAGE_PARENT = os.path.dirname(os.path.dirname(os.path.abspath(documentdriver.__file__)))
DECK = os.path.join(ROOT, "testdata", "soffice", "diagram.pptx")
REPORT = b"<h1>Report</h1><p>This is a draft of the report.</p><p>Second draft paragraph.</p>"


class Doc(Document):
    """A docx document with two methods, written as the generator writes them."""

    format = "docx"

    def find(self, query: str, **flags: Any) -> documentdriver.Result:
        """Find text."""
        return self._json("find", tuple(("--" + k.replace("_", "-"), v) for k, v in flags.items()), (query,))

    def apply(self, plan: Any, **flags: Any) -> "documentdriver.Applied[Doc]":
        """Apply a plan."""
        return self._apply(plan, tuple(("--" + k, v) for k, v in flags.items()))


class ScratchTest(unittest.TestCase):
    """A test whose engine keeps its private files in self.scratch, which must be empty when the test ends."""

    def setUp(self) -> None:
        """Make the scratch directory, a directory for the test's own files and the engine."""
        self.scratch = tempfile.mkdtemp(prefix="dd-scratch-")
        self.home = tempfile.mkdtemp(prefix="dd-home-")
        self.addCleanup(shutil.rmtree, self.home, ignore_errors=True)
        self.addCleanup(self._scratch_empty)
        self.engine = documentdriver.Engine(scratch=self.scratch)

    def _scratch_empty(self) -> None:
        """Fail when a private directory is left."""
        left = os.listdir(self.scratch)
        shutil.rmtree(self.scratch, ignore_errors=True)
        self.assertEqual(left, [], "private directories left behind")

    def report(self, engine: Optional[documentdriver.Engine] = None) -> Doc:
        """The two-paragraph document most tests edit."""
        return Doc._create(None, [("--html", Other(REPORT))], engine=engine or self.engine).document

    def file(self, name: str, data: bytes = b"") -> str:
        """Write a file of the test's own and return its path."""
        path = os.path.join(self.home, name)
        with open(path, "wb") as f:
            f.write(data)
        return path

    def program(self, body: str) -> str:
        """A stand-in for the program: an executable shell script with this body."""
        path = self.file("program.sh", ("#!/bin/sh\n" + body).encode("utf-8"))
        os.chmod(path, 0o700)
        return path

    def python(self, code: str, *args: str) -> "subprocess.CompletedProcess[bytes]":
        """Run code in a new interpreter that can import the package and the tests."""
        here = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
        env = dict(os.environ, PYTHONPATH=os.pathsep.join([PACKAGE_PARENT, here]), PYTHONDONTWRITEBYTECODE="1")
        return subprocess.run([sys.executable, "-c", code, *args], env=env, timeout=120,
                              stdout=subprocess.PIPE, stderr=subprocess.PIPE)


class FakeTransport(Transport):
    """Answers from a function and records every request; no process is started."""

    def __init__(self, answer: Callable[[Request], Response]) -> None:
        """Answer each request with answer(request)."""
        self.requests: List[Request] = []
        self._answer = answer

    def send(self, request: Request) -> Response:
        """Record the request and answer it."""
        self.requests.append(request)
        return self._answer(request)


def replace_op(at: str, new: str, select: str = "draft", **plan: Any) -> Dict[str, Any]:
    """A direct plan of one text.replace."""
    return dict({"change_mode": "direct",
                 "ops": [{"op": "text.replace", "at": at, "select": select, "with": new}]}, **plan)


def png() -> bytes:
    """A one-pixel PNG."""
    def chunk(kind: bytes, data: bytes) -> bytes:
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", binascii.crc32(kind + data))
    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", 1, 1, 8, 2, 0, 0, 0))
            + chunk(b"IDAT", zlib.compress(b"\0\xff\0\0")) + chunk(b"IEND", b""))


def words(request: Request) -> Sequence[Any]:
    """A request's arguments, with the path of each file argument as a 1-tuple."""
    return [arg if isinstance(arg, str) else (arg.path,) for arg in request.args]


def errors_script(errors: List[Mapping[str, Any]], code: int = 1) -> str:
    """The body of a stand-in program that refuses with these errors."""
    return "cat >&2 <<'END'\n%s\nEND\nexit %d\n" % (json.dumps({"errors": errors}), code)
