"""Tests of the SDK's hand-written layer: snapshots, plans, results, engines, the transport and run()."""

import contextlib
import copy
import gc
import hashlib
import importlib.util
import inspect
import io
import json
import os
import pathlib
import pickle
import signal
import stat
import subprocess
import sys
import threading
import time
import typing
import unittest
from typing import Any, Dict, List
from unittest import mock

import documentdriver
from documentdriver import Engine, EngineError, EngineFailure, EngineTimeout, docx, errors, pptx, vsdx, xlsx
from documentdriver import _build, _document, _engine, _plan, _results, _run, _transport, _types
from documentdriver._document import Document, Other, text_bytes
from documentdriver._plan import Plan, plan_bytes
from documentdriver._speech import spoken
from documentdriver._transport import InputFile, Request, Response

from .helpers import DECK, REPORT, ROOT, Doc, FakeTransport, ScratchTest, errors_script, png, replace_op, words

ZERO = "sha256:" + "0" * 64


class DocxPlan(Plan):
    """A plan of the test documents' format."""

    format = "docx"


class PptxPlan(Plan):
    """A plan of another format."""

    format = "pptx"


class SnapshotTest(ScratchTest):
    """open, base, sharing, close and what removes the private files."""

    def test_open_sources(self) -> None:
        """Every kind of source gives the same base, the program's."""
        data = self.report().to_bytes()
        path = self.file("in.docx", data)
        want = "sha256:" + hashlib.sha256(data).hexdigest()
        with open(path, "rb") as f:
            for source in (data, bytearray(data), memoryview(data), path, pathlib.Path(path), f, io.BytesIO(data)):
                doc = Doc.open(source, engine=self.engine)
                self.assertEqual(doc.base, want)
                self.assertEqual(doc.to_bytes(), data)
        self.assertEqual(doc.find("draft").base, want)

    def test_open_reads_from_the_current_position(self) -> None:
        """A file object is read from where it stands."""
        f = io.BytesIO(b"skip" + b"rest")
        f.seek(4)
        self.assertEqual(Doc.open(f, engine=self.engine).to_bytes(), b"rest")

    def test_open_refuses(self) -> None:
        """A source that is none raises TypeError or OSError and leaves nothing."""
        for bad in (io.StringIO("text"), 3, None, ["x"]):
            with self.assertRaises(TypeError):
                Doc.open(bad, engine=self.engine)  # type: ignore[arg-type]
        with self.assertRaises(FileNotFoundError):
            Doc.open(os.path.join(self.home, "missing"), engine=self.engine)
        self.assertEqual(os.listdir(self.scratch), [])

    def test_open_interrupted(self) -> None:
        """A KeyboardInterrupt while the source is read removes the directory while it is still propagating."""
        source = mock.Mock()
        source.read.side_effect = [b"some", KeyboardInterrupt()]
        with self.assertRaises(KeyboardInterrupt) as caught:
            Doc.open(source, engine=self.engine)
        self.assertEqual(os.listdir(self.scratch), [])
        del caught

    def test_private(self) -> None:
        """The snapshot's directory is the user's alone, and the source is copied, not referenced."""
        path = self.file("in.docx", b"one")
        doc = Doc.open(path, engine=self.engine)
        self.file("in.docx", b"two")
        self.assertEqual(doc.to_bytes(), b"one")
        [name] = os.listdir(self.scratch)
        self.assertEqual(stat.S_IMODE(os.stat(os.path.join(self.scratch, name)).st_mode), 0o700)

    def test_close(self) -> None:
        """After close every command raises ValueError, and the directory is gone."""
        doc = self.report()
        doc.close()
        doc.close()
        self.assertEqual(os.listdir(self.scratch), [])
        calls = [lambda: doc.find("x"), lambda: doc.apply(replace_op("x", "y")), lambda: doc._dry_run({"ops": []}),
                 lambda: doc._file("render"), lambda: doc._text("xml"), doc.to_bytes,
                 lambda: doc.save(os.path.join(self.home, "out")), lambda: doc.with_engine(self.engine),
                 lambda: doc.__enter__()]
        for call in calls:
            with self.assertRaisesRegex(ValueError, "closed") as caught:
                call()
            self.assertNotIsInstance(caught.exception, EngineError)
        other = self.report()
        with self.assertRaisesRegex(ValueError, "closed"):
            other._json("diff", (), (Other(doc),))

    def test_with(self) -> None:
        """The with statement closes the document."""
        with self.report() as doc:
            self.assertEqual(len(doc.find("draft")["matches"]), 2)
        self.assertEqual(os.listdir(self.scratch), [])

    def test_shared(self) -> None:
        """A snapshot stays until the last document on it is closed or collected."""
        doc = self.report()
        other = doc.with_engine(Engine(scratch=self.scratch, timeout=30))
        self.assertEqual((other.base, other.engine.timeout), (doc.base, 30))
        self.assertEqual(len(os.listdir(self.scratch)), 1)
        doc.close()
        self.assertEqual(len(other.find("draft")["matches"]), 2)
        del other
        gc.collect()
        self.assertEqual(os.listdir(self.scratch), [])

    def test_collected_in_a_cycle(self) -> None:
        """A document in a reference cycle is released by the collector."""
        doc = self.report()
        doc.me = doc  # type: ignore[attr-defined]
        del doc
        gc.collect()
        self.assertEqual(os.listdir(self.scratch), [])

    def test_close_during_a_call(self) -> None:
        """Closing on one thread does not take the file from a call running on another."""
        doc = self.report()
        started, go = threading.Event(), threading.Event()
        seen: List[bool] = []

        def answer(request: Request) -> Response:
            """Wait for the close, then look for the file."""
            started.set()
            go.wait(30)
            path = request.args[1]
            assert isinstance(path, InputFile)
            seen.append(os.path.exists(path.path))
            return Response({"format": "docx"}, None, False)

        self.engine._transport = lambda: FakeTransport(answer)  # type: ignore[method-assign]
        call = threading.Thread(target=doc.find, args=("x",))
        call.start()
        self.assertTrue(started.wait(30))
        doc.close()
        go.set()
        call.join()
        self.assertEqual(seen, [True])
        self.assertEqual(os.listdir(self.scratch), [])

    def test_threads(self) -> None:
        """One document serves commands from several threads at once."""
        doc = self.report()
        at = doc.find("draft")["matches"][0]["at"]
        results: List[Any] = []

        def work(n: int) -> None:
            """Edit the shared document."""
            results.append((n, doc.apply(replace_op(at, "final %d" % n)).document.find("final %d" % n)["matches"]))

        threads = [threading.Thread(target=work, args=(n,)) for n in range(8)]
        for t in threads:
            t.start()
        for t in threads:
            t.join()
        self.assertEqual(sorted((n, len(m)) for n, m in results), [(n, 1) for n in range(8)])

    @unittest.skipUnless(hasattr(os, "fork"), "needs fork")
    def test_fork(self) -> None:
        """A forked child reads its parent's document, and its exit, close and collection leave the files alone."""
        code = (
            "import os, sys\n"
            "from documentdriver import docx, Engine\n"
            "doc = docx.create(html='<p>draft</p>', engine=Engine(scratch=sys.argv[1])).document\n"
            "other = doc.with_engine(doc.engine)\n"
            "pid = os.fork()\n"
            "if pid == 0:\n"
            "    assert len(doc.find('draft')['matches']) == 1\n"
            "    doc.close()\n"
            "    del other\n"
            "    sys.exit(0)\n"
            "assert os.waitpid(pid, 0)[1] == 0\n"
            "assert len(doc.find('draft')['matches']) == 1\n")
        done = self.python(code, self.scratch)
        self.assertEqual((done.returncode, done.stderr), (0, b""))

    def test_interpreter_exit(self) -> None:
        """Documents still open at exit are removed."""
        done = self.python("import sys\nfrom documentdriver import docx, Engine\n"
                           "doc = docx.create(html='<p>x</p>', engine=Engine(scratch=sys.argv[1])).document\n", self.scratch)
        self.assertEqual((done.returncode, done.stderr), (0, b""))
        self.assertEqual(os.listdir(self.scratch), [])

    def test_no_copy(self) -> None:
        """A document cannot be copied or pickled by accident, nor made by its constructor."""
        doc = self.report()
        for call in (lambda: copy.copy(doc), lambda: copy.deepcopy(doc), lambda: pickle.dumps(doc), Doc):
            with self.assertRaises(TypeError):
                call()


class SaveTest(ScratchTest):
    """save: atomic, with the target's permissions, through symlinks."""

    def test_replace(self) -> None:
        """An existing file is replaced, keeps its mode, and no temporary file is left."""
        doc = self.report()
        path = self.file("out.docx", b"old")
        os.chmod(path, 0o640)
        doc.save(path)
        with open(path, "rb") as f:
            self.assertEqual("sha256:" + hashlib.sha256(f.read()).hexdigest(), doc.base)
        self.assertEqual("sha256:" + hashlib.sha256(doc.to_bytes()).hexdigest(), doc.base)
        self.assertEqual(stat.S_IMODE(os.stat(path).st_mode), 0o640)
        self.assertEqual(os.listdir(self.home), ["out.docx"])

    def test_descriptor(self) -> None:
        """A path that names an open pipe or file (/dev/stdout, a shell's >(command)) is written to directly."""
        doc = self.report()
        content = doc.to_bytes()
        read, write = os.pipe()
        got: List[bytes] = []

        def collect() -> None:
            """Read the pipe to its end."""
            with os.fdopen(read, "rb") as f:
                got.append(f.read())

        reader = threading.Thread(target=collect)
        reader.start()
        doc.save("/dev/fd/%d" % write)
        os.close(write)
        reader.join()
        self.assertEqual(got, [content])
        with open(os.path.join(self.home, "out"), "wb") as f:
            inode = os.fstat(f.fileno()).st_ino
            doc.save("/dev/fd/%d" % f.fileno())
            self.assertEqual(os.stat(f.name).st_ino, inode)
            self.assertEqual(os.stat(f.name).st_size, len(content))

    def test_new_file_mode(self) -> None:
        """A new file gets the mode of any new file, not a private one."""
        path = pathlib.Path(self.home, "new.docx")
        self.report().save(path)
        plain = self.file("plain")
        self.assertEqual(os.stat(str(path)).st_mode, os.stat(plain).st_mode)

    def test_symlink(self) -> None:
        """Saving through a symlink replaces what it leads to, existing or not, and keeps the link."""
        os.mkdir(os.path.join(self.home, "d"))
        self.file(os.path.join("d", "real"), b"old")
        doc = self.report()
        for target in ("real", "none"):
            link = os.path.join(self.home, "link-" + target)
            os.symlink(os.path.join("d", target), link)
            doc.save(link)
            self.assertTrue(os.path.islink(link))
            with open(os.path.join(self.home, "d", target), "rb") as f:
                self.assertEqual(f.read(), doc.to_bytes())
        self.assertEqual(sorted(os.listdir(os.path.join(self.home, "d"))), ["none", "real"])

    def test_failure_leaves_the_target(self) -> None:
        """A failure while writing or replacing leaves the old file and nothing else."""
        path = self.file("out.docx", b"old")
        doc = self.report()
        for name in ("os.fsync", "os.replace"):
            for error in (OSError("disk"), KeyboardInterrupt()):
                with mock.patch(name, side_effect=error), self.assertRaises(type(error)):
                    doc.save(path)
                self.assertEqual(os.listdir(self.home), ["out.docx"])
        with open(path, "rb") as f:
            self.assertEqual(f.read(), b"old")

    def test_bad_targets(self) -> None:
        """A directory, an empty path and a missing directory are OSErrors."""
        doc = self.report()
        for path, error in ((self.home, IsADirectoryError), ("", FileNotFoundError),
                            (os.path.join(self.home, "x", "y"), FileNotFoundError),
                            (os.path.join(self.home, "x") + os.sep, IsADirectoryError)):
            with self.assertRaises(error):
                doc.save(path)
        self.assertEqual(os.listdir(self.home), [])

    @unittest.skipUnless(hasattr(os, "mkfifo"), "needs mkfifo")
    def test_pipe(self) -> None:
        """A path that is no regular file is written to, never replaced."""
        doc = self.report()
        path = os.path.join(self.home, "pipe")
        os.mkfifo(path)
        got: List[bytes] = []
        reader = threading.Thread(target=lambda: got.append(pathlib.Path(path).read_bytes()))
        reader.start()
        doc.save(path)
        reader.join()
        self.assertEqual(got, [doc.to_bytes()])
        self.assertTrue(stat.S_ISFIFO(os.stat(path).st_mode))

    def test_output(self) -> None:
        """Output.save writes its content."""
        path = os.path.join(self.home, "x.png")
        out = documentdriver.Output({"px": [1, 2]}, b"image")
        out.save(path)
        self.assertEqual(pathlib.Path(path).read_bytes(), out.content)


class CommandTest(ScratchTest):
    """Commands, plans and errors through the program."""

    def test_find(self) -> None:
        """Matches, and a query that starts with a dash is a query."""
        doc = self.report()
        found = doc.find("draft")
        self.assertEqual([(m["text"], m["index"]) for m in found["matches"]],
                         [("This is a draft of the report.", 2), ("Second draft paragraph.", 3)])
        self.assertEqual((found.format, found.base, found.notes), ("docx", doc.base, []))
        self.assertEqual(found.raw["matches"], found["matches"])
        self.assertEqual(doc.find("-draft")["matches"], [])
        self.assertEqual(doc.find("--view=final")["matches"], [])
        self.assertEqual(len(doc.find("DRAFT", ignore_case=True, limit=2)["matches"]), 2)
        self.assertEqual(doc.find("DRAFT", ignore_case=False, limit=None)["matches"], [])

    def test_unicode_whatever_the_locale(self) -> None:
        """A query reaches the program as UTF-8 under a locale that has no such letter."""
        code = ("import sys\nfrom documentdriver import docx, Engine\n"
                "doc = docx.create(html='<p>caf\\u00e9 \\u4e2d</p>', engine=Engine(scratch=sys.argv[1])).document\n"
                "assert len(doc.find('caf\\u00e9 \\u4e2d')['matches']) == 1\n")
        with mock.patch.dict(os.environ, LC_ALL="C", PYTHONUTF8="0", PYTHONCOERCECLOCALE="0"):
            done = self.python(code, self.scratch)
        self.assertEqual((done.returncode, done.stderr), (0, b""))

    def test_text_no_argument_can_hold(self) -> None:
        """A NUL and an unpaired surrogate are ValueErrors; nothing runs."""
        doc = self.report()
        for bad in ("a\0b", "\ud800"):
            with self.assertRaises(ValueError) as caught:
                doc.find(bad)
            self.assertNotIsInstance(caught.exception, EngineError)
        with self.assertRaises(TypeError):
            doc.find(3)  # type: ignore[arg-type]

    def test_apply(self) -> None:
        """An edit gives a new document; the old one stays."""
        doc = self.report()
        base = doc.base
        at = doc.find("draft")["matches"][0]["at"]
        res = doc.apply(replace_op(at, "final"))
        self.assertTrue(res.written)
        self.assertFalse(res.dry_run)
        self.assertEqual(res.document.base, res.new_base)
        self.assertNotEqual(res.document.base, base)
        self.assertEqual((doc.base, res.base), (base, base))
        self.assertEqual(res.parts, ["/word/document.xml"])
        self.assertIsInstance(res.document, Doc)
        self.assertIs(res.document.engine, doc.engine)
        self.assertEqual(len(res.document.find("final")["matches"]), 1)
        self.assertEqual(len(doc.find("draft")["matches"]), 2)

    def test_no_op(self) -> None:
        """A plan that changes nothing gives the same bytes, in a document that outlives the first."""
        doc = self.report()
        res = doc.apply(replace_op(doc.find("draft")["matches"][0]["at"], "draft"))
        self.assertFalse(res.written)
        self.assertEqual(res.document.base, doc.base)
        self.assertEqual((res.parts, res.new_base), ([], res.base))
        self.assertEqual(len(os.listdir(self.scratch)), 1)
        doc.close()
        self.assertEqual(len(res.document.find("draft")["matches"]), 2)

    def test_empty_list(self) -> None:
        """An empty list for a flag is refused: the program would read it as no filter."""
        with self.assertRaisesRegex(ValueError, "--ids"):
            self.report()._json("find", (("--ids", []),), ("x",))

    def test_many_errors(self) -> None:
        """A refusal with more errors than STDERR_CAP holds is still an EngineError with all of them."""
        with self.assertRaises(EngineError) as caught:
            self.report().apply({"change_mode": "direct", "ops": [{"op": "text.replace"}] * 6000})
        self.assertGreaterEqual(len(caught.exception.errors), 6000)

    def test_ignored_sigchld(self) -> None:
        """A refusal is raised even when the host ignores SIGCHLD, which hides the exit code."""
        doc = self.report()
        old = signal.signal(signal.SIGCHLD, signal.SIG_IGN)
        try:
            with self.assertRaises(EngineError) as caught:
                doc._text("xml", (), ("nope",))
        finally:
            signal.signal(signal.SIGCHLD, old)
        self.assertEqual(caught.exception.code, "not_found")

    def test_dry_run(self) -> None:
        """A dry run reports and writes nothing."""
        doc = self.report()
        res = doc._dry_run(replace_op(doc.find("draft")["matches"][0]["at"], "final"))
        self.assertTrue(res.dry_run)
        self.assertFalse(res.written)
        self.assertIsNone(res.new_base)
        self.assertEqual(len(os.listdir(self.scratch)), 1)

    def test_create_dry_run(self) -> None:
        """create's dry run works for every format that has it and leaves nothing."""
        here = sorted(os.listdir("."))
        for res in (docx.create_dry_run(html="<p>x</p>", engine=self.engine), xlsx.create_dry_run(engine=self.engine),
                    vsdx.create_dry_run(engine=self.engine)):
            self.assertTrue(res.dry_run)
            self.assertFalse(res.written)
            self.assertEqual(os.listdir(self.scratch), [])
        self.assertEqual(sorted(os.listdir(".")), here)

    def refused(self, call: Any, kind: Any, code: str) -> EngineError:
        """The error call raises, which must be of the class and code."""
        with self.assertRaises(kind) as caught:
            call()
        error: EngineError = caught.exception
        self.assertIs(type(error), errors.BY_CODE[code])
        self.assertEqual((error.code, error.format, error.tool), (code, "docx", "docx"))
        return error

    def test_errors(self) -> None:
        """Each refusal raises its code's class with the first error's facts."""
        doc = self.report()
        at = doc.find("draft")["matches"][0]["at"]
        e = self.refused(lambda: doc.apply(replace_op(at, "x", select="t")), errors.AmbiguousError, "ambiguous")
        self.assertEqual((e.matches, e.path, e.exit_code), (3, "ops[0].select", 1))
        self.assertEqual((e.message, e.span), (e.errors[0]["message"], e.errors[0].get("span")))
        self.refused(lambda: doc.apply(replace_op(at, "x", select="zzz")), errors.NotFoundError, "not_found")
        e = self.refused(lambda: doc.apply(replace_op(at, "x", base=ZERO)), errors.StaleBaseError, "stale_base")
        self.assertEqual(e.path, "base")
        e = self.refused(lambda: doc._json("find", (("--no-such", True),), ("x",)), errors.UsageError, "usage")
        self.assertEqual(e.exit_code, 2)
        self.assertEqual(len(os.listdir(self.scratch)), 1)

    def test_hints_name_calls(self) -> None:
        """A hint says the call to make; run(), which takes command lines, gives the program's own."""
        doc = self.report()
        for call, hint in ((lambda: docx.help("text.set", engine=self.engine), 'run `docx.help("ops")` for the list'),
                           (lambda: doc._text("xml", (), ("nope",)), "run `doc.xml()` for the parts; `doc.read()` gives"),
                           (lambda: xlsx.help("freeze", engine=self.engine), "run `xlsx.help(operation)`")):
            with self.assertRaises(EngineError) as caught:
                call()
            self.assertIn(hint, caught.exception.hint or "")
            self.assertIn(hint, str(caught.exception))
        with self.assertRaises(EngineError) as caught:
            documentdriver.run("docx", ["help", "text.set"])
        self.assertIn("`documentdriver docx help ops`", caught.exception.hint or "")

    def test_keywords(self) -> None:
        """An address may be given as at; any other keyword a method has not is refused with what to write."""
        deck: Any = pptx.open(DECK, engine=self.engine)
        self.assertEqual(deck.read(at="slide1"), deck.read("slide1"))
        self.assertEqual(deck.xml(at="slide1/s4"), deck.xml("slide1/s4"))
        book: Any = xlsx.create(engine=self.engine).document
        self.assertEqual(book.read(at="Sheet1!A1:B2"), book.read("Sheet1!A1:B2"))
        ops: Any = {"ops": []}
        plan: Any = pptx.Plan()
        for call, says in (
                (lambda: deck.read("slide1", at="slide1"), "read() has no argument at: it has slide, detail"),
                (lambda: deck.find(at="a"), "find() has no argument at: it has query"),
                (lambda: deck.find("a", ignoreCase=True), "find() has no argument ignoreCase: write ignore_case"),
                (lambda: deck.find("a", regex=True), "find() has no argument regex: it looks for the text as it is"),
                (lambda: deck.read(pretty=True), "json.dumps(dict(result), indent=1) prints it"),
                (lambda: deck.apply(ops, output="x"), "the result's document has save(path)"),
                (lambda: deck.apply(ops, dry_run=True), "apply_dry_run() makes no document"),
                (lambda: plan.object_move(at="slide1/s4", to=[1, 2]), "object_move() has no argument to: it has at, dx, dy")):
            with self.assertRaises(TypeError) as caught:
                call()
            self.assertIn(says, str(caught.exception))
        self.assertEqual(plan.ops, [])
        self.assertIn("slide", inspect.signature(pptx.Document.read).parameters)

    def test_result_attributes(self) -> None:
        """A name a result has not says where its value is."""
        result: Any = self.report().find("draft")
        for name, says in (("result", "it is the result itself"), ("matches", "write result['matches']")):
            with self.assertRaises(AttributeError) as caught:
                getattr(result, name)
            self.assertIn(says, str(caught.exception))
        self.assertFalse(hasattr(result, "nope"))
        self.assertEqual(copy.copy(result), result)
        self.assertEqual(pickle.loads(pickle.dumps(result)), result)
        self.assertEqual(json.loads(json.dumps(dict(result))), result)

    def test_spoken_lines(self) -> None:
        """What stands for each form of a command line."""
        for said, call in (
                ("`documentdriver pptx read <file> <slideN>`", "`doc.read(slideN)`"),
                ("`documentdriver xlsx read <file> <sheet> --detail styles`", '`doc.read(sheet, detail="styles")`'),
                ("`documentdriver docx find <file> <text> --ignore-case`", "`doc.find(text, ignore_case=True)`"),
                ("`documentdriver docx help text.replace cell.merge`", '`docx.help("text.replace", "cell.merge")`'),
                ("`documentdriver help`", "`documentdriver.help()`"),
                ("leave --ignore-case out -- or not", "leave ignore_case out -- or not")):
            self.assertEqual(spoken([{"code": "usage", "hint": said}, {"code": "x"}]),
                             [{"code": "usage", "hint": call}, {"code": "x"}])

    def test_every_fault_together(self) -> None:
        """A plan's faults come in one exception."""
        doc = self.report()
        at = doc.find("draft")["matches"][0]["at"]
        plan = {"change_mode": "track", "ops": [
            {"op": "text.replace", "at": at, "select": "", "with": "x"}, {"op": "nope"},
            {"op": "comment.add", "at": "bad", "text": "x"}]}
        with self.assertRaises(errors.InvalidOperationError) as caught:
            doc.apply(plan)
        self.assertEqual([(e["code"], e["path"]) for e in caught.exception.errors], [
            ("invalid_operation", "ops[0].select"), ("invalid_plan", "ops[1].op"),
            ("invalid_operation", "ops[2].at"), ("invalid_plan", "author")])

    def test_wrong_plan(self) -> None:
        """A plan of another format is a TypeError and nothing is sent."""
        doc = self.report()
        fake = FakeTransport(lambda request: Response({}, None, False))
        self.engine._transport = lambda: fake  # type: ignore[method-assign]
        for call in (doc.apply, doc._dry_run):
            with self.assertRaises(TypeError):
                call(PptxPlan().add({"op": "x"}))
        self.assertEqual(fake.requests, [])

    def test_other(self) -> None:
        """A second document is a Document or a Source, as an argument and as a flag."""
        doc = self.report()
        edited = doc.apply(replace_op(doc.find("draft")["matches"][0]["at"], "final")).document
        for other in (edited, edited.to_bytes(), io.BytesIO(edited.to_bytes())):
            self.assertEqual(len(doc._json("diff", (("--changed", "ids"),), (Other(other),))["changed"]), 1)
        self.assertTrue(edited._json("validate", (("--against", Other(doc)),))["valid"])
        self.assertEqual(len(os.listdir(self.scratch)), 2)

    def test_text_and_bytes(self) -> None:
        """Text commands give str or the bytes printed."""
        doc = self.report()
        at = doc.find("draft")["matches"][0]["at"]
        text = doc._text("xml", (), (at,))
        self.assertTrue(text.startswith("<w:p"))
        self.assertEqual(doc._bytes("xml", (), (at,)).decode("utf-8"), text)

    def test_file(self) -> None:
        """A command that writes a file gives its bytes, for a render that needs no other program."""
        plan = vsdx.Plan().object_add(at="page0", geom="rect", box=[72, 72, 144, 72])
        out = vsdx.create(plan, engine=self.engine).document.render(page="page0", renderer="svg")
        self.assertEqual(out.content[:8], b"\x89PNG\r\n\x1a\n")

    def test_files(self) -> None:
        """An operation's file is reachable by its plain name, from bytes or a path."""
        deck = pptx.open(DECK, engine=self.engine)
        plan = {"ops": [{"op": "object.add", "at": "slide1", "kind": "picture", "name": "P", "image": "p.png",
                         "box": [0, 0, 10, 10]}]}
        for data in (png(), pathlib.Path(self.file("elsewhere.png", png()))):
            self.assertIn("/ppt/media/image1.png", deck.apply(plan, files={"p.png": data}).parts or [])
        with self.assertRaises(errors.OperationFailedError) as caught:
            deck.apply(plan)
        self.assertEqual(caught.exception.path, "ops[0].image")
        for name in ("../x", "a/b", "", "..", "-o", "a\0b", "a\\b"):
            with self.assertRaises(ValueError) as refused:
                deck.apply(plan, files={name: b""})
            self.assertNotIsInstance(refused.exception, EngineError)
        with self.assertRaises(TypeError):
            deck.apply(plan, files={"p.png": "p.png"})  # type: ignore[dict-item]
        with self.assertRaises(FileNotFoundError):
            deck.apply(plan, files={"p.png": pathlib.Path(self.home, "missing")})
        self.assertEqual(len(os.listdir(self.scratch)), 1)

    def test_recognise(self) -> None:
        """The format comes from the document, for recognise and the package's open."""
        made: Dict[str, Any] = {
            "docx": self.report().to_bytes(), "xlsx": xlsx.create(engine=self.engine).document.to_bytes(),
            "vsdx": vsdx.create(engine=self.engine).document.to_bytes(), "pptx": DECK}
        for format, source in made.items():
            self.assertEqual(self.engine.recognise(source), format)
            self.assertEqual(documentdriver.recognise(source, engine=self.engine), format)
            opened = documentdriver.open(source, engine=self.engine)
            self.assertIs(type(opened), sys.modules["documentdriver." + format].Document)
        self.assertEqual(documentdriver.open(io.BytesIO(made["docx"]), engine=self.engine).to_bytes(), made["docx"])
        for call in (self.engine.recognise, lambda s: documentdriver.open(s, engine=self.engine)):
            with self.assertRaises(errors.InvalidDocumentError):
                call(b"not a package")

    def test_help_and_version(self) -> None:
        """Help and version come from the program."""
        self.assertEqual(documentdriver.version()["formats"], documentdriver.names())
        self.assertTrue(documentdriver.help("docx", "find").startswith("find(query, *, ignore_case=False"))
        self.assertIn("usage: documentdriver docx find", self.engine.help("docx", "find"))
        self.assertEqual(Doc.help("ops"), documentdriver.help("docx", "ops"))
        self.assertIn("documentdriver", documentdriver.help())
        with self.assertRaises(errors.UsageError):
            documentdriver.help(topic="ops")
        with self.assertRaises(errors.UsageError):
            Doc.help("nope")


class SeamTest(ScratchTest):
    """The document tests through a transport that records requests and starts no process."""

    def setUp(self) -> None:
        """Install the fake transport and make any process start a failure."""
        super().setUp()
        self.write = True
        self.result: Dict[str, Any] = {"format": "docx"}
        self.fake = FakeTransport(self.answer)
        self.engine._transport = lambda: self.fake  # type: ignore[method-assign]
        started = mock.patch("subprocess.Popen", side_effect=AssertionError("a process was started"))
        started.start()
        self.addCleanup(started.stop)

    def answer(self, request: Request) -> Response:
        """Write the output when asked to, and answer with self.result."""
        result = dict(self.result)
        if request.output and self.write:
            with open(request.output, "wb") as f:
                f.write(b"written")
            result = dict({"saved": "x", "new_base": "sha256:" + hashlib.sha256(b"written").hexdigest()}, **result)
        return Response(result, None, bool(request.output) and self.write)

    def test_requests(self) -> None:
        """Each kind of call is one request with the snapshot, the flags before "--" and the input."""
        doc = Doc.open(b"bytes", engine=self.engine)
        path = doc._snapshot.path
        doc._json("find", (("--a", True), ("--b", False), ("--c", None), ("--d", 5), ("--e", 1.5), ("--f", "x y"),
                           ("--g", [1, 2.5, 3]), ("--h", ("p", "q"))), ("-q",))
        applied = doc._apply({"ops": []}, (("--changed", "ids"),), files={"a": b"1"})
        doc._dry_run('{"ops": 1}')
        out = doc._file("render", (("--scale", 2),))
        find, apply, dry, render = self.fake.requests
        self.assertEqual(words(find), ["--a", "--d=5", "--e=1.5", "--f=x y", "--g=1,2.5,3", "--h=p,q", "--", (path,), "-q"])
        self.assertEqual((find.format, find.command, find.stdin, find.output, find.json, dict(find.files)),
                         ("docx", "find", None, None, True, {}))
        self.assertEqual(words(apply), ["--changed=ids", "--", (path,), "-"])
        self.assertEqual((apply.command, apply.stdin, dict(apply.files)), ("apply", b'{"ops":[]}', {"a": b"1"}))
        self.assertEqual(apply.output, applied.document._snapshot.path)
        self.assertEqual(applied.document.to_bytes(), b"written")
        self.assertEqual((words(dry), dry.stdin, dry.output), (["--dry-run", "--", (path,), "-"], b'{"ops": 1}', None))
        self.assertEqual((words(render), out.content), (["--scale=2", "--", (path,)], b"written"))

    def test_create_requests(self) -> None:
        """create has no document and names its input, --empty without one; its dry run names an output too."""
        self.assertEqual(Doc._create(b"x", engine=self.engine).document.to_bytes(), b"written")
        Doc._create_dry_run(None, engine=self.engine)
        create, dry = self.fake.requests
        self.assertEqual((words(create), create.stdin), (["--", "-"], b"x"))
        self.assertEqual((words(dry), dry.stdin), (["--dry-run", "--empty", "--"], None))
        self.assertTrue(create.output and dry.output)

    def test_broken_program(self) -> None:
        """A result that disagrees with the file written is an EngineFailure, and nothing is left."""
        doc = Doc.open(b"bytes", engine=self.engine)
        self.result = {"new_base": ZERO}
        with self.assertRaises(EngineFailure):
            doc.apply({})
        self.write, self.result = False, {"saved": "x"}
        with self.assertRaises(EngineFailure):
            doc.apply({})
        self.result = {}
        for call in (lambda: Doc._create(b"", engine=self.engine), lambda: doc._file("render")):
            with self.assertRaises(EngineFailure):
                call()
        self.assertEqual(len(os.listdir(self.scratch)), 1)

    def test_flag_types(self) -> None:
        """A flag value that is no text, number or list of them is a TypeError."""
        doc = Doc.open(b"bytes", engine=self.engine)
        for bad in (b"x", [True], [None], {"a": 1}, object()):
            with self.assertRaises(TypeError):
                doc._json("find", (("--x", bad),))  # type: ignore[arg-type]
        self.assertEqual(self.fake.requests, [])


class PlanTest(unittest.TestCase):
    """The plan builder and the bytes sent for it."""

    def test_builder(self) -> None:
        """Fields left out are not sent, order is kept, and nested None is null."""
        plan = DocxPlan(settings=(("author", "A"), ("styles", None)), base="b")
        same = plan._op("x.y", ("at", "p"), ("with", None), ("values", [[None, 1]]))
        self.assertIs(same.add({"op": "z", "k": None}), plan)
        self.assertEqual((len(plan), plan.base), (2, "b"))
        self.assertEqual(plan.to_json(), '{"base":"b","author":"A","ops":'
                                         '[{"op":"x.y","at":"p","values":[[null,1]]},{"op":"z","k":null}]}')
        self.assertEqual(json.loads(plan.to_json()), plan.to_dict())
        plan.ops[0]["at"] = "q"
        self.assertEqual(plan.to_dict()["ops"][0]["at"], "q")
        self.assertEqual(DocxPlan().to_dict(), {"ops": []})

    def test_values_are_copied(self) -> None:
        """A list the caller reuses does not change an operation already added."""
        box = [1, 2]
        op = {"op": "a", "box": box}
        plan = DocxPlan()._op("a", ("box", box)).add(op)
        box.append(3)
        op["op"] = "b"
        self.assertEqual(plan.ops, [{"op": "a", "box": [1, 2]}] * 2)

    def test_plan_bytes(self) -> None:
        """Text goes as written, anything else as compact JSON."""
        self.assertEqual(plan_bytes(' {"é": 1}', "docx"), ' {"é": 1}'.encode("utf-8"))
        self.assertEqual(plan_bytes(b"\xff", "docx"), b"\xff")
        self.assertEqual(plan_bytes({"é": (1, 2)}, "docx"), '{"é":[1,2]}'.encode("utf-8"))
        self.assertEqual(plan_bytes(DocxPlan(), "docx"), b'{"ops":[]}')
        loop: List[Any] = []
        loop.append(loop)
        for bad in ({"a": float("nan")}, {"a": "\ud800"}, {"a": loop}, "\ud800"):
            with self.assertRaises(ValueError):
                plan_bytes(bad, "docx")
        for wrong in (None, [1], 3, {"a": object()}, {"a": {1: 2}}, {"a": b"x"}, PptxPlan()):
            with self.assertRaises(TypeError):
                plan_bytes(wrong, "docx")  # type: ignore[arg-type]

    def test_text_bytes(self) -> None:
        """text_bytes encodes str and refuses what is no text."""
        self.assertEqual((text_bytes("é"), text_bytes(b"\xff")), ("é".encode("utf-8"), b"\xff"))
        with self.assertRaises(TypeError):
            text_bytes(None)


class ResultTest(unittest.TestCase):
    """Results never invent a value."""

    def test_absent(self) -> None:
        """A key the result lacks is None in its property and a KeyError by subscript."""
        res = documentdriver.EditResult({"format": "docx", "extra": 1})
        self.assertEqual((res.format, res["extra"], list(res), len(res)), ("docx", 1, ["format", "extra"], 2))
        for name in ("base", "notes", "new_base", "aliases", "changed", "deleted", "hazards", "parts"):
            self.assertIsNone(getattr(res, name))
        self.assertEqual((res.dry_run, res.written), (False, False))
        with self.assertRaises(KeyError):
            res["base"]
        with self.assertRaises(TypeError):
            res["base"] = 1  # type: ignore[index]
        self.assertEqual(pickle.loads(pickle.dumps(res)), res)


class EngineTest(ScratchTest):
    """The settings, and the program's limits and environment."""

    def test_immutable(self) -> None:
        """A setting cannot change; replace makes a changed copy; copies and pickles keep the settings."""
        engine = Engine(timeout=5, env={"A": "secret"}, inherit=["X"])
        for change in (lambda: setattr(engine, "timeout", 1), lambda: delattr(engine, "env")):
            with self.assertRaises(AttributeError):
                change()
        with self.assertRaises(TypeError):
            engine.env["B"] = "2"  # type: ignore[index]
        engine._transport()
        for other in (engine.replace(max_result=7), copy.copy(engine), pickle.loads(pickle.dumps(engine))):
            self.assertEqual((other.timeout, dict(other.env), other.inherit), (5, {"A": "secret"}, ("X",)))
        self.assertEqual(engine.replace(max_result=7).max_result, 7)
        self.assertNotIn("secret", repr(engine))
        with self.assertRaises(TypeError):
            engine.replace(nope=1)

    def test_bad_settings(self) -> None:
        """Settings that cannot work are refused at once."""
        bad: List[Dict[str, Any]] = [
            {"timeout": 0}, {"timeout": float("nan")}, {"timeout": "x"}, {"max_result": -1}, {"inherit": "PATH"},
            {"inherit": ["A=B"]}, {"env": {"": "x"}}, {"env": {"A": 1}}, {"env": {"A": "\0"}}, {"scratch": 3}]
        for settings in bad:
            with self.assertRaises((TypeError, ValueError), msg=str(settings)):
                Engine(**settings)

    def test_relative_paths(self) -> None:
        """A relative scratch and binary work: the program runs in another directory."""
        here = os.getcwd()
        self.addCleanup(os.chdir, here)
        exe = documentdriver.binary()
        os.symlink(exe, os.path.join(self.home, "prog"))
        os.chdir(self.home)
        engine = Engine(scratch=os.path.relpath(self.scratch), binary="prog")
        os.chdir(here)
        self.assertEqual(len(self.report(engine).find("draft")["matches"]), 2)

    def test_timeout(self) -> None:
        """Past the limit the program is killed and EngineTimeout raised."""
        doc = self.report()
        pid_file = os.path.join(self.home, "pid")
        slow = self.engine.replace(binary=self.program("echo $$ > '%s'\nexec sleep 60\n" % pid_file), timeout=1)
        began = time.monotonic()
        with self.assertRaises(EngineTimeout):
            doc.with_engine(slow).find("draft")
        self.assertLess(time.monotonic() - began, 30)
        with open(pid_file) as f, self.assertRaises(ProcessLookupError):
            os.kill(int(f.read()), 0)
        self.assertEqual(len(doc.with_engine(self.engine.replace(timeout=float("inf"))).find("draft")["matches"]), 2)

    @unittest.skipUnless(hasattr(signal, "setitimer"), "needs setitimer")
    def test_interrupt(self) -> None:
        """A KeyboardInterrupt kills the program and removes the private files."""
        pid_file = os.path.join(self.home, "pid")
        doc = Doc.open(b"x", engine=self.engine.replace(
            binary=self.program("echo $$ > '%s'\nexec sleep 60\n" % pid_file)))

        def interrupt(signum: int, frame: Any) -> None:
            """Do what Ctrl-C does."""
            raise KeyboardInterrupt

        self.addCleanup(signal.signal, signal.SIGALRM, signal.signal(signal.SIGALRM, interrupt))
        signal.setitimer(signal.ITIMER_REAL, 1)
        with self.assertRaises(KeyboardInterrupt):
            doc.apply({"ops": []})
        self.assertEqual(len(os.listdir(self.scratch)), 1)
        with open(pid_file) as f, self.assertRaises(ProcessLookupError):
            os.kill(int(f.read()), 0)

    def test_timeout_without_threads(self) -> None:
        """Where no thread can be started, as at interpreter exit, calls work and the time limit still holds."""
        doc = self.report()
        with mock.patch("threading.Thread.start", side_effect=RuntimeError):
            self.assertEqual(len(doc.find("draft")["matches"]), 2)
            slow = self.engine.replace(binary=self.program("exec sleep 60\n"), timeout=0.5)
            with self.assertRaises(EngineTimeout):
                doc.with_engine(slow).find("draft")

    def test_result_limit(self) -> None:
        """A result over max_result is an EngineFailure."""
        doc = self.report()
        with self.assertRaisesRegex(EngineFailure, "10-byte"):
            doc.with_engine(self.engine.replace(max_result=10)).find("draft")

    def test_failures(self) -> None:
        """What is no result of the program is an EngineFailure, never an EngineError."""
        doc = Doc.open(b"x", engine=self.engine)
        for body in ("echo not json", "echo []", "echo oops >&2; exit 1", "exit 3", "kill -9 $$",
                     errors_script([], 1), errors_script([{"code": "io", "message": "m"}], 3)):
            with self.assertRaises(EngineFailure, msg=body):
                doc.with_engine(self.engine.replace(binary=self.program(body + "\n"))).find("x")
        with self.assertRaises(EngineFailure):
            doc.with_engine(self.engine.replace(binary=os.path.join(self.home, "missing"))).find("x")

    def test_unknown_code(self) -> None:
        """A code this package does not know raises EngineError itself."""
        doc = Doc.open(b"x", engine=self.engine)
        for code in ("brand_new", ["odd"]):
            engine = self.engine.replace(binary=self.program(errors_script([{"code": code, "message": "m"}])))
            with self.assertRaises(EngineError) as caught:
                doc.with_engine(engine).find("x")
            self.assertIs(type(caught.exception), EngineError)
            self.assertIsNone(caught.exception.hint)

    def test_environment(self) -> None:
        """The program sees TMPDIR, the inherited names that are set, env, and nothing else."""
        show = self.program("exec '%s' -I -c 'import json, os, sys\n"
                            "print(json.dumps({\"env\": dict(os.environ), \"cwd\": os.getcwd(), "
                            "\"argv\": sys.argv[1:], \"tmp\": os.path.isdir(os.environ[\"TMPDIR\"])}))' \"$@\"\n"
                            % sys.executable)
        ignored = {"PWD", "SHLVL", "_", "OLDPWD", "LC_CTYPE", "__CF_USER_TEXT_ENCODING"}  # the shell's own, and python's
        with mock.patch.dict(os.environ, {"HOME": "h", "DD_SECRET": "s", "DD_SEEN": "y"}):
            os.environ.pop("DD_SOFFICE", None)
            engine = self.engine.replace(binary=show, inherit=("HOME", "DD_SEEN", "DD_SOFFICE"),
                                         env={"HOME": "mine", "TMPDIR": "x"})
            seen = Doc.open(b"x", engine=engine)._json("find", (), ("q",))
            bare = Doc.open(b"x", engine=engine.replace(inherit=(), env=None))._json("find", (), ("q",))
        self.assertEqual({k: v for k, v in seen["env"].items() if k not in ignored},
                         {"HOME": "mine", "DD_SEEN": "y", "TMPDIR": seen["env"]["TMPDIR"]})
        self.assertEqual(set(bare["env"]) - ignored, {"TMPDIR"})
        self.assertTrue(seen["tmp"])
        self.assertEqual(os.path.basename(seen["cwd"]), "work")
        self.assertEqual(seen["argv"][:3:2], ["docx", "--"])
        self.assertFalse(os.path.exists(seen["cwd"]))


class LowLevelTest(ScratchTest):
    """run(), EngineError, binary() and the package's names, as before the SDK."""

    def test_smoke_check_run(self) -> None:
        """The release smoke test's check of run() passes unchanged."""
        spec = importlib.util.spec_from_file_location("dd_smoke", os.path.join(ROOT, "packaging", "python", "smoke.py"))
        assert spec is not None and spec.loader is not None
        smoke = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(smoke)
        with contextlib.redirect_stdout(io.StringIO()):
            smoke.check_run(documentdriver.version()["version"])

    def test_run_failures(self) -> None:
        """run() raises its RuntimeErrors as the SDK's classes, and its EngineErrors by code."""
        slow = self.program("exec sleep 60\n")
        with mock.patch.dict(os.environ, DOCUMENTDRIVER_BINARY=slow):
            with self.assertRaisesRegex(EngineTimeout, "docx: ran past its 0.5 s limit"):
                documentdriver.run("docx", ["help"], parse=False, timeout=0.5)
        with self.assertRaisesRegex(RuntimeError, "stdout is larger than its 5-byte limit"):
            documentdriver.run("docx", ["help"], parse=False, stdout_cap=5)
        with self.assertRaisesRegex(EngineFailure, "output is not JSON"):
            documentdriver.run("docx", ["help"])
        with self.assertRaises(errors.IoError) as caught:
            documentdriver.run("docx", ["read", "missing.docx"])
        self.assertIsInstance(caught.exception, ValueError)
        self.assertEqual(documentdriver.run("docx", ["help"], raw=True, timeout=None).result[:4], b"docx")

    def test_run_environment_is_empty(self) -> None:
        """run() still gives the program no environment and one working directory."""
        with mock.patch("subprocess.Popen", wraps=subprocess.Popen) as ran:
            documentdriver.run("docx", ["--version"])
        self.assertEqual(ran.call_args[1]["env"], {})
        self.assertFalse(os.path.exists(os.path.dirname(ran.call_args[1]["cwd"])))

    def test_run_tuple(self) -> None:
        """Run is a pair that pickles."""
        pair = documentdriver.Run({"a": 1}, None)
        result, output = pair
        self.assertEqual((result, output, pair._fields), ({"a": 1}, None, ("result", "output")))
        self.assertEqual(pickle.loads(pickle.dumps(pair)), pair)

    def test_engine_error(self) -> None:
        """EngineError keeps its text and args, and copies and pickles whole."""
        for cls in (EngineError, errors.NotFoundError):
            e = cls("docx", [{"code": "not_found", "message": "no", "path": "at", "hint": "look"}], 1)
            self.assertEqual(str(e), "docx: not_found at at: no Hint: look")
            self.assertEqual(e.args, (str(e),))
            for other in (copy.copy(e), copy.deepcopy(e), pickle.loads(pickle.dumps(e))):
                self.assertIs(type(other), cls)
                self.assertEqual((other.tool, other.errors, other.exit_code, str(other)),
                                 (e.tool, e.errors, e.exit_code, str(e)))

    def test_binary(self) -> None:
        """binary() in a checkout is the built program or the variable's; elsewhere the digest decides."""
        with mock.patch.dict(_build.DIGESTS, clear=True):
            with mock.patch.dict(os.environ, DOCUMENTDRIVER_BINARY=os.path.join(self.home, "none")):
                with self.assertRaisesRegex(EngineFailure, "make build"):
                    documentdriver.binary()
            mine = self.file("mine")
            with mock.patch.dict(os.environ, DOCUMENTDRIVER_BINARY=mine):
                self.assertEqual(documentdriver.binary(), mine)
                with self.assertRaisesRegex(ValueError, "command\\("):
                    documentdriver.binary("docx")
                documentdriver.DIGESTS["documentdriver"] = "0" * 64  # a wheel: the variable is ignored
                with mock.patch("documentdriver._installed", return_value=self.file("wheel")):
                    with self.assertRaisesRegex(RuntimeError, "SHA-256"):
                        documentdriver.binary()
                    documentdriver.DIGESTS["documentdriver"] = hashlib.sha256(b"").hexdigest()
                    self.assertEqual(documentdriver.binary(), os.path.join(self.home, "wheel"))
                    self.assertTrue(os.access(os.path.join(self.home, "wheel"), os.X_OK))
                    self.assertIn(os.path.join(self.home, "wheel"), documentdriver._checked)

    @unittest.skipUnless(sys.platform == "linux", "a Linux system may lack glibc")
    def test_no_glibc(self) -> None:
        """A program that is there but whose loader is not says so."""
        orphan = self.file("orphan")
        with open(orphan, "w", encoding="utf-8") as f:
            f.write("#!/no/such/loader\n")
        os.chmod(orphan, 0o755)
        with mock.patch.dict(_build.DIGESTS, clear=True), mock.patch.dict(os.environ, DOCUMENTDRIVER_BINARY=orphan):
            with self.assertRaisesRegex(EngineFailure, "lacks the glibc.*musllinux"):
                Engine().version()

    def test_main(self) -> None:
        """python -m documentdriver is the program."""
        done = self.python("import sys, runpy\nsys.argv = ['x', 'docx', 'read', '--no-such']\n"
                           "runpy.run_module('documentdriver', run_name='__main__')\n")
        self.assertEqual((done.returncode, json.loads(done.stderr)["errors"][0]["code"]), (2, "usage"))

    def test_import(self) -> None:
        """import * keeps the builtins, and the formats are imported on first use."""
        names: Dict[str, Any] = {}
        exec("from documentdriver import *", names)
        self.assertNotIn("open", names)
        self.assertNotIn("help", names)
        done = self.python("import sys, documentdriver\n"
                           "assert not [m for m in sys.modules if m.startswith('documentdriver.docx')]\n"
                           "documentdriver.errors.NotFoundError\n")
        self.assertEqual((done.returncode, done.stderr), (0, b""))

    def test_hints_resolve(self) -> None:
        """typing.get_type_hints works on every public function and method, on every Python version."""
        spaces: List[Any] = [documentdriver, docx, pptx, xlsx, vsdx, _document, _engine, _plan, _results, _run,
                             _transport]
        checked = 0
        for space in spaces:
            classes = [c for c in vars(space).values() if isinstance(c, type) and c.__module__ == space.__name__]
            for holder in [space] + classes:
                for value in vars(holder).values():
                    function = inspect.unwrap(getattr(value, "__func__", getattr(value, "fget", None) or value))
                    if inspect.isfunction(function) and function.__module__ == space.__name__:
                        typing.get_type_hints(function)
                        checked += 1
        self.assertGreater(checked, 150)
        self.assertIn(str, typing.get_type_hints(docx.open)["source"].__args__)
        self.assertTrue(_types.Files)


if __name__ == "__main__":
    unittest.main()
