"""pptx through the SDK: the example of docs/python-sdk-design.md, section 2, on testdata/soffice/diagram.pptx."""

import os
import shutil
import struct
import tempfile
import unittest
import zlib

import documentdriver
from documentdriver import pptx
from documentdriver.errors import NotFoundError

DECK = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "..", "testdata", "soffice", "diagram.pptx")

# Where the program looks for LibreOffice when it is not on PATH (internal/soffice, DefaultPaths).
SOFFICE_PATHS = ("/opt/homebrew/bin/soffice", "/Applications/LibreOffice.app/Contents/MacOS/soffice",
                 "/usr/bin/soffice", "/usr/local/bin/soffice")
NO_SOFFICE = "LibreOffice not found (PPTX_SOFFICE, soffice on PATH, or a usual install path)"


def have_soffice():
    """Report whether the program can find LibreOffice in this environment."""
    return bool(os.environ.get("PPTX_SOFFICE") or shutil.which("soffice")
                or any(os.path.isfile(p) for p in SOFFICE_PATHS))


def chunk(kind, data):
    """Return one PNG chunk."""
    return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))


def make_png(size=4):
    """Return a square red PNG."""
    rows = (b"\0" + b"\xff\0\0" * size) * size
    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", size, size, 8, 2, 0, 0, 0))
            + chunk(b"IDAT", zlib.compress(rows)) + chunk(b"IEND", b""))


def diagram_plan():
    """Return the plan of the example: a box with text, moved, and a picture."""
    plan = pptx.Plan()
    plan.object_add(at="slide1", kind="shape", name="Box", geom="rect",
                    box=[10, 10, 100, 50], fill={"hex": "#FF0000"}, as_="b")
    plan.text_set(at="$b", html="<p>Hi</p>").object_move(at="$b", dx=5)
    plan.object_add(at="slide1", kind="picture", name="Logo", image="logo.png", box=[0, 0, 100, 100])
    return plan


class PptxTest(unittest.TestCase):
    """The pptx commands on the committed diagram."""

    def setUp(self):
        """Open the deck from bytes."""
        with open(DECK, "rb") as f:
            self.deck = pptx.open(f.read())
        self.addCleanup(self.deck.close)

    def test_read(self):
        """read gives the deck, a slide's objects, and the units asked for."""
        self.assertEqual(self.deck.read()["slides"][0]["objects"], 7)
        slide = self.deck.read(slide="slide1")
        self.assertEqual(self.deck.read("slide1"), slide)
        self.assertEqual([o["id"] for o in slide["objects"]], ["slide1/s%d" % n for n in range(4, 11)])
        self.assertEqual(self.deck.read(slide="slide1", units="emu")["size"], [12192000, 6858000])

    def test_find(self):
        """What find shows can be replaced at its address, and is then found with the new text."""
        text = next(m["text"] for m in self.deck.find("")["matches"] if m["text"].isalpha())
        match = self.deck.find(text.upper(), ignore_case=True, slide="slide1", limit=1)["matches"][0]
        self.assertEqual(match, {"at": match["at"], "text": text})
        plan = pptx.Plan().text_replace(at=match["at"], select=text, with_="Found")
        with self.deck.apply(plan).document as edited:
            self.assertEqual(list(edited.find("Found")["matches"]), [{"at": match["at"], "text": "Found"}])

    def test_recognised(self):
        """documentdriver.open gives the pptx class for a path."""
        with documentdriver.open(DECK) as deck:
            self.assertIsInstance(deck, pptx.Document)
            self.assertEqual(deck.base, self.deck.base)

    def test_apply(self):
        """The example: add a shape and a picture whose file is given with the call."""
        res = self.deck.apply(diagram_plan(), files={"logo.png": make_png()})
        self.assertEqual(res.aliases["b"], "slide1/s11")
        self.assertIn("/ppt/media/image1.png", res.parts)
        with res.document as edited:
            objects = {o["name"]: o for o in edited.read(slide="slide1")["objects"]}
            self.assertEqual(len(objects), 9)
            self.assertEqual(objects["Box"]["box"], [15, 10, 100, 50])
            svg = edited.read_svg(slide="slide1")
            self.assertTrue(svg.startswith("<svg "), svg[:40])
            xml = edited.xml("slide1/s4")
            self.assertTrue(xml.startswith("<p:sp>"), xml[:40])
            self.assertEqual(edited.xml_bytes("slide1/s4").decode("utf-8"), xml)
        self.assertEqual(self.deck.read()["slides"][0]["objects"], 7)

    @unittest.skipUnless(have_soffice(), NO_SOFFICE)
    def test_render(self):
        """render gives the PNG's bytes with its facts; save writes them."""
        with self.deck.apply(diagram_plan(), files={"logo.png": make_png()}).document as edited:
            shot = edited.render(slide="slide1", overlay=["ids"])
        self.assertEqual((shot["px"], shot["scale"]), ([1441, 810], 1.5))
        self.assertEqual(shot.content[:8], b"\x89PNG\r\n\x1a\n")
        with tempfile.TemporaryDirectory() as directory:
            path = os.path.join(directory, "slide1.png")
            shot.save(path)
            with open(path, "rb") as f:
                self.assertEqual(f.read(), shot.content)

    def test_no_op(self):
        """A move by nothing writes nothing."""
        res = self.deck.apply(pptx.Plan().object_move(at="slide1/s4", dx=0, dy=0))
        self.assertFalse(res.written)
        self.assertEqual(res.document.base, self.deck.base)

    def test_not_found(self):
        """An object the slide does not have is refused at the operation."""
        with self.assertRaises(NotFoundError) as caught:
            self.deck.apply(pptx.Plan().object_move(at="slide1/s2", dx=1))
        self.assertEqual(caught.exception.path, "ops[0].at")

    def test_create(self):
        """create with a plan gives a deck of the plan's slides, in the look asked for."""
        plan = pptx.Plan().slide_add(layout="slideLayout2", as_="s").text_set(at="$s/s2", html="Agenda")
        made = pptx.create(plan, size="4:3", accents="#C0392B", fonts=["Georgia", "Arial"])
        self.assertEqual(made.aliases, {"s": "slide1"})
        with made.document as deck:
            self.assertEqual([s["title"] for s in deck.read()["slides"]], ["Agenda"])
            slide = deck.read(slide="slide1")
            self.assertEqual(slide["size"], [720, 540])
            self.assertEqual(slide["colors"]["accent1"], "#C0392B")
            self.assertEqual(slide["fonts"], {"+mj-lt": "Georgia", "+mn-lt": "Arial"})
        self.assertEqual(pptx.create_dry_run(plan).aliases, made.aliases)

    def test_create_blank(self):
        """create without a plan gives one empty title slide."""
        with pptx.create().document as deck:
            self.assertEqual(len(deck.read()["slides"]), 1)


if __name__ == "__main__":
    unittest.main()
