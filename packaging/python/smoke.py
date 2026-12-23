"""Smoke check of an installed documentdriver wheel (make release-smoke).

Run with the interpreter of a venv the wheel was pip-installed into:
    python smoke.py <release version> <PEP 440 version>
It checks the installed distribution's version, that binary() returns
a runnable program reporting the release version, that run() round-trips
results, outputs and the contract's errors, that the SDK creates, reads,
edits, renders and saves documents of every format, and that the SHA-256
self-check refuses a binary whose recorded digest differs. Dev only; it
is not part of the wheel.
"""

import io
import json
import os
import subprocess
import sys
import sysconfig
import tempfile
import zipfile
from importlib import metadata

import documentdriver
from documentdriver import docx, pptx, vsdx, xlsx
from documentdriver.errors import NotFoundError, StaleBaseError, UsageError

DECK = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "testdata", "soffice", "diagram.pptx")


def main():
    release, py_version = sys.argv[1], sys.argv[2]
    got = metadata.version("documentdriver")
    assert got == py_version, "installed version %s, want %s" % (got, py_version)
    assert documentdriver.__version__ == py_version, documentdriver.__version__
    assert documentdriver.names() == ["docx", "pptx", "vsdx", "xlsx"], documentdriver.names()
    check_licences()
    path = documentdriver.binary()
    out = subprocess.run([path, "--version"], capture_output=True, check=True).stdout
    v = json.loads(out)
    assert v["tool"] == "documentdriver" and v["version"] == release and v["formats"] == documentdriver.names(), out
    print("ok %s %s" % (path, out.decode().strip()))
    check_command(path, release)
    for name in documentdriver.names():
        assert documentdriver.command(name) == [path, name]
        text = subprocess.run(documentdriver.command(name) + ["help"], capture_output=True, check=True).stdout.decode()
        assert "usage: documentdriver %s " % name in text, text
    for bad in ["docx", "nope"]:
        refuses(lambda: documentdriver.binary(bad), "command(")
    refuses(lambda: documentdriver.command("documentdriver"), "no format")

    check_run(release)
    check_sdk()

    # The self-check: a recorded digest that differs must refuse the binary.
    documentdriver._checked.clear()
    documentdriver.DIGESTS["documentdriver"] = "0" * 64
    try:
        documentdriver.binary()
    except RuntimeError as e:
        print("ok self-check refuses a mismatch: %s" % str(e).split(";")[0])
    else:
        raise AssertionError("binary() accepted a digest mismatch")
    print("release-smoke OK: documentdriver %s" % py_version)


def check_command(path, release):
    """The program is installed once, as the environment's documentdriver
    command, and python -m documentdriver runs it with its own output and
    exit code."""
    scripts = sysconfig.get_path("scripts")
    assert path == os.path.join(scripts, "documentdriver"), "binary() is %s, not in %s" % (path, scripts)
    package = os.path.dirname(documentdriver.__file__)
    assert not os.path.exists(os.path.join(package, "bin")), "the package still carries its own bin/"
    out = subprocess.run([sys.executable, "-m", "documentdriver", "--version"], capture_output=True, check=True).stdout
    assert json.loads(out)["version"] == release, out
    bad = subprocess.run([sys.executable, "-m", "documentdriver", "docx", "read", "--no-such-flag"], capture_output=True)
    assert bad.returncode == 2 and json.loads(bad.stderr)["errors"][0]["code"] == "usage", (bad.returncode, bad.stderr)
    print("ok the documentdriver command is %s, and python -m documentdriver runs it" % path)


def refuses(call, words):
    """call() raises a plain ValueError (not EngineError, so nothing ran) whose text has words."""
    try:
        call()
    except ValueError as e:
        assert not isinstance(e, documentdriver.EngineError) and words in str(e), e
    else:
        raise AssertionError("no ValueError with %r" % words)


LICENCE_FILES = ["LICENSE", "fonts/OFL.txt", "fonts/LICENSE-DejaVu.txt", "fonts/PROVENANCE.md",
                 "go/LICENSE", "rust/crates/miniz_oxide-0.9.1.txt", "rust/crates/adler2-2.0.1.txt",
                 "rust/1.97.0/COPYRIGHT-library.html", "rust/1.97.0/musl.txt",
                 "linux/NOTICE.md", "linux/LGPL-2.1.txt"]


def check_licences():
    """The installed wheel names and carries the tools' and the
    embedded fonts' licence files, under the combined expression."""
    meta = metadata.metadata("documentdriver")
    expr = meta.get("License-Expression")
    want = ("Apache-2.0 AND OFL-1.1 AND Bitstream-Vera AND LicenseRef-Arev"
            " AND MIT AND Zlib AND Unicode-3.0 AND BSD-2-Clause AND BSD-3-Clause AND Apache-2.0 WITH LLVM-exception"
            " AND LGPL-2.1-or-later AND GPL-3.0-or-later WITH GCC-exception-3.1")
    assert expr == want, "License-Expression %r, want %r" % (expr, want)
    named = meta.get_all("License-File") or []
    files = {str(f): f for f in (metadata.files("documentdriver") or [])}
    for name in LICENCE_FILES:
        assert name in named, "METADATA names no License-File %s (has %s)" % (name, named)
        path = [p for p in files if p.endswith(".dist-info/licenses/" + name)]
        assert path, "the wheel has no licenses/%s" % name
        text = files[path[0]].read_text(encoding="utf-8")
        assert text.strip(), "licenses/%s is empty" % name
    print("ok licences: %s" % ", ".join(LICENCE_FILES))


def check_run(release):
    """run(): results, stdin, outputs, parse=False, raw=True, the errors object, and file-name refusals."""
    run, EngineError = documentdriver.run, documentdriver.EngineError
    for name in documentdriver.names():
        v, out = run(name, ["--version"])
        assert v["tool"] == "documentdriver" and v["version"] == release and out is None, v

    res, docx = run("docx", ["create", "-", "-o", "new.docx"], stdin="<p>Hello run</p>", output="new.docx")
    assert docx and docx[:2] == b"PK", res
    found, _ = run("docx", ["find", "in.docx", "Hello"], {"in.docx": docx})
    assert found["matches"], found

    # docx xml: the part list is JSON; a part or a paragraph is XML, as text or as the stored bytes.
    parts, _ = run("docx", ["xml", "in.docx"], {"in.docx": docx})
    assert "/word/document.xml" in [p["name"] for p in parts["parts"]], parts
    para, _ = run("docx", ["xml", "in.docx", found["matches"][0]["id"]], {"in.docx": docx}, parse=False)
    assert para.startswith("<w:p") and "Hello run" in para, para
    with zipfile.ZipFile(io.BytesIO(docx)) as z:
        stored = {i.filename: z.read(i) for i in z.infolist()}
    utf16 = stored["word/document.xml"].decode("utf-8").replace('encoding="UTF-8"', 'encoding="UTF-16"').encode("utf-16")
    stored["word/document.xml"] = utf16
    buf = io.BytesIO()
    with zipfile.ZipFile(buf, "w") as z:
        for part, data in stored.items():
            z.writestr(part, data)
    raw, _ = run("docx", ["xml", "in.docx", "word/document.xml"], {"in.docx": buf.getvalue()}, raw=True)
    assert raw == utf16, raw[:80]

    res, xlsx = run("xlsx", ["create", "-o", "new.xlsx"], output="new.xlsx")
    assert xlsx and xlsx[:2] == b"PK", res
    facts, _ = run("xlsx", ["read", "in.xlsx"], {"in.xlsx": xlsx})
    assert isinstance(facts, dict), facts

    # run(None, ...): the format is the one the document states, whatever its name.
    for name, data in [("docx", docx), ("xlsx", xlsx)]:
        named, _ = run(name, ["read", "in.bin"], {"in.bin": data})
        left_out, _ = run(None, ["read", "in.bin"], {"in.bin": data})
        assert named["format"] == name and left_out == named, left_out
    try:
        run(None, ["read", "in.bin", "--no-such-flag"], {"in.bin": xlsx})
    except EngineError as e:
        assert e.tool == "xlsx" and e.code == "usage", (e.tool, e.errors)
    else:
        raise AssertionError("run(None) with an unknown flag did not raise EngineError")
    try:
        run(None, ["read", "in.docx"], {"in.docx": b"not a package"})
    except EngineError as e:
        assert e.tool is None and e.code == "invalid_document" and str(e).startswith("documentdriver: "), (e.tool, e.errors)
    else:
        raise AssertionError("run(None) on a text file did not raise EngineError")
    refuses(lambda: run("read", ["in.docx"]), "no format 'read'")
    refuses(lambda: run(None, ["docx", "read", "in.docx"]), "start with a command")
    refuses(lambda: run(None, []), "start with a command")

    text, _ = run("docx", ["help"], parse=False)
    assert isinstance(text, str) and text, text

    try:
        run("docx", ["read", "missing.docx"])
    except EngineError as e:
        assert e.exit_code == 1 and e.code == "io" and str(e).startswith("docx: io"), (e.exit_code, e.errors)
    else:
        raise AssertionError("run() on a missing file did not raise EngineError")
    try:
        run("pptx", ["read", "--no-such-flag"])
    except EngineError as e:
        assert e.exit_code == 2 and e.code == "usage", (e.exit_code, e.errors)
    else:
        raise AssertionError("run() with an unknown flag did not raise EngineError")
    try:
        run("docx", ["apply", "in.docx", "-", "--dry-run"], {"in.docx": docx}, stdin={"ops": []})
    except EngineError as e:
        assert e.code == "invalid_plan" and e.path == "ops", e.errors
    else:
        raise AssertionError("run() with an empty plan did not raise EngineError")
    for bad in ["../x.docx", "a/b.docx", "", "..", "-o"]:
        try:
            run("docx", ["read", "x"], {bad: b""})
        except ValueError as e:
            assert not isinstance(e, EngineError), e
        else:
            raise AssertionError("run() accepted file name %r" % bad)
    print("ok run(): results, outputs, errors and file names")


def raises(error, path, call):
    """call() raises exactly the class error, at path."""
    try:
        call()
    except documentdriver.EngineError as e:
        assert type(e) is error and e.path == path, (type(e), e.errors)
    else:
        raise AssertionError("no %s" % error.__name__)


def check_sdk():
    """The SDK on the installed wheel: every format, one refusal of each kind, and the type marker."""
    assert os.path.isfile(os.path.join(os.path.dirname(documentdriver.__file__), "py.typed")), "the package has no py.typed"

    doc = docx.create("<h1>Report</h1><p>This is a draft.</p>").document
    at = doc.find("draft")["matches"][0]["id"]
    plan = docx.Plan(change_mode="track", author="Ada", base=doc.base).text_replace(at=at, select="draft", with_="final")
    edited = doc.apply(plan).document
    with tempfile.TemporaryDirectory() as directory:
        path = os.path.join(directory, "edited.docx")
        edited.save(path)
        reopened = docx.open(path)
        assert reopened.base == edited.base != doc.base, (reopened.base, edited.base, doc.base)
        assert reopened.find("final", view="final")["matches"], "the edit is not in the saved document"
    raises(StaleBaseError, "base", lambda: edited.apply(plan))
    raises(NotFoundError, "ops[0].select", lambda: doc.apply(
        docx.Plan(change_mode="direct").text_replace(at=at, select="zzz", with_="x")))
    raises(UsageError, "--kind", lambda: doc.read(kind="nope"))

    book = xlsx.create(xlsx.Plan().range_set(at="Sheet1!A1", values=[[1, "x", None, True]])).document
    cells = book.read(range="Sheet1!A1:D1", view="values")["cells"]
    assert cells == {"A1": 1, "B1": "x", "D1": True}, cells

    drawing = vsdx.create(vsdx.Plan().object_add(at="page0", geom="rect", box=[72, 72, 144, 72], as_="a")).document
    shot = drawing.render(page="page0", renderer="svg")
    assert shot["px"] == [918, 1188] and shot.content[:4] == b"\x89PNG", shot.raw

    deck = pptx.open(DECK)
    assert deck.read()["slides"][0]["objects"] == 7, deck.read().raw
    same = deck.apply(pptx.Plan().object_move(at="slide1/s4", dx=0, dy=0))
    assert not same.written and same.document.base == deck.base, same.raw

    for module, document in [(docx, doc), (xlsx, book), (vsdx, drawing), (pptx, deck)]:
        opened = documentdriver.open(document.to_bytes())
        assert type(opened) is module.Document and opened.base == document.base, type(opened)
    print("ok SDK: docx, pptx, vsdx and xlsx documents, plans, render and errors")


if __name__ == "__main__":
    main()
