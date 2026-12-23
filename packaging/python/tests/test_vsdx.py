"""vsdx through the SDK: the example of docs/python-sdk-design.md, section 2."""

import unittest

import documentdriver
from documentdriver import vsdx
from documentdriver.errors import EngineError, NotFoundError


def flow_plan():
    """Return the plan of the example: two shapes, a connector and a shape data row."""
    plan = vsdx.Plan()
    plan.object_add(at="page0", geom="rect", box=[72, 72, 144, 72], name="A", html="<p>Start</p>", as_="a")
    plan.object_add(at="page0", geom="ellipse", pin=[400, 108], html="<p>Approve</p>", as_="b")
    plan.object_add(at="page0", kind="connector", from_=[216, 108], to=[364, 108], as_="c")
    plan.prop_add(at="$a", name="Cost", type="number", value=12.5)
    return plan


class VsdxTest(unittest.TestCase):
    """The vsdx commands on the drawing of the example."""

    def setUp(self):
        """Create the drawing."""
        self.made = vsdx.create(flow_plan())
        self.drawing = self.made.document
        self.addCleanup(self.drawing.close)

    def test_create(self):
        """create with a plan gives the aliases and the drawing's page."""
        self.assertEqual(self.made.aliases, {"a": "page0/s1", "b": "page0/s2", "c": "page0/s3"})
        page = self.drawing.read()["pages"][0]
        self.assertEqual({k: page[k] for k in ("id", "name", "size", "objects")},
                         {"id": "page0", "name": "Page-1", "size": [612, 792], "objects": 3})
        self.assertEqual(vsdx.create_dry_run(flow_plan()).aliases, self.made.aliases)

    def test_blank(self):
        """create without a plan gives an empty page."""
        with vsdx.create().document as blank:
            self.assertEqual(blank.read()["pages"][0]["objects"], 0)

    def test_recognised(self):
        """documentdriver.open gives the vsdx class for bytes."""
        with documentdriver.open(self.drawing.to_bytes()) as opened:
            self.assertIsInstance(opened, vsdx.Document)

    def test_find(self):
        """find lists the shapes with the text."""
        self.assertEqual(self.drawing.find("approve", ignore_case=True)["matches"],
                         [{"at": "page0/s2", "text": "Approve"}])

    def test_render(self):
        """render with the program's own renderer needs no LibreOffice."""
        self.assertEqual(self.drawing.read("page0"), self.drawing.read(page="page0"))
        self.assertEqual(self.drawing.read_svg("page0"), self.drawing.read_svg(page="page0"))
        with self.assertRaisesRegex(EngineError, "given twice"):
            self.drawing.read("page0", page="page0")
        self.assertEqual(self.drawing.render("page0", renderer="svg").content,
                         self.drawing.render(page="page0", renderer="svg").content)
        out = self.drawing.render(page="page0", renderer="svg")
        self.assertEqual((out["px"], out["renderer"]), ([918, 1188], "svg"))
        self.assertEqual(out.content[:8], b"\x89PNG\r\n\x1a\n")

    def test_svg_and_xml(self):
        """read_svg and xml give text."""
        svg = self.drawing.read_svg(page="page0")
        self.assertTrue(svg.startswith("<svg "), svg[:40])
        xml = self.drawing.xml("page0/s1")
        self.assertTrue(xml.startswith("<Shape "), xml[:40])
        self.assertEqual(self.drawing.xml_bytes("page0/s1").decode("utf-8"), xml)

    def test_media_not_found(self):
        """media of a shape without an image is refused."""
        with self.assertRaises(NotFoundError):
            self.drawing.media("page0/s1")

    def test_apply(self):
        """apply gives a new drawing; a move by nothing gives this one."""
        with self.drawing.apply(vsdx.Plan().object_delete(at="page0/s3")).document as edited:
            self.assertEqual(edited.read()["pages"][0]["objects"], 2)
        self.assertEqual(self.drawing.read()["pages"][0]["objects"], 3)
        res = self.drawing.apply(vsdx.Plan().object_move(at="page0/s1", dx=0, dy=0))
        self.assertFalse(res.written)
        self.assertEqual(res.document.base, self.drawing.base)


if __name__ == "__main__":
    unittest.main()
