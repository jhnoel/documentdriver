"""xlsx through the SDK: the example of docs/python-sdk-design.md, section 2."""

import os
import shutil
import unittest

import documentdriver
from documentdriver import xlsx
from documentdriver.errors import NotFoundError, OperationFailedError

# Where the program looks for LibreOffice when it is not on PATH (internal/soffice, DefaultPaths).
SOFFICE_PATHS = ("/opt/homebrew/bin/soffice", "/Applications/LibreOffice.app/Contents/MacOS/soffice",
                 "/usr/bin/soffice", "/usr/local/bin/soffice")
NO_SOFFICE = "LibreOffice not found (DD_SOFFICE, soffice on PATH, or a usual install path)"


def have_soffice():
    """Report whether the program can find LibreOffice in this environment."""
    return bool(os.environ.get("DD_SOFFICE") or shutil.which("soffice")
                or any(os.path.isfile(p) for p in SOFFICE_PATHS))


def book_plan():
    """Return the plan of the example: a range, a new sheet, and a formula across sheets."""
    return (xlsx.Plan()
            .range_set(at="Sheet1!A1", values=[[1, 2, "=A1+B1"], ["x", None, True]])
            .sheet_add(name="Data", as_="d")
            .cell_set(at="Data!A1", value="=SUM(Sheet1!A1:B1)"))


class XlsxTest(unittest.TestCase):
    """The xlsx commands on workbooks the tests create."""

    def test_blank(self):
        """create without a plan gives a workbook with one sheet."""
        with xlsx.create().document as book:
            self.assertEqual(book.read()["sheets"][0]["id"], "sheet:Sheet1")
            with documentdriver.open(book.to_bytes()) as opened:
                self.assertIsInstance(opened, xlsx.Document)

    def test_create(self):
        """create with a plan: aliases, the stale_values hazard, and formulas without values."""
        made = xlsx.create(book_plan())
        self.assertEqual(made.aliases, {"d": "sheet:Data"})
        self.assertEqual(made.hazards[0]["kind"], "stale_values")
        with made.document as book:
            self.assertEqual(book.base, made.new_base)
            self.assertEqual(book.read(range="Sheet1!A1:C2")["cells"]["C1"], {"f": "=A1+B1"})
            self.assertEqual(book.read("Sheet1!A1:C2"), book.read(range="Sheet1!A1:C2"))
            self.assertEqual(book.read("Sheet1"), book.read(sheet="Sheet1"))
            self.assertEqual(book.find("SUM", view="formulas")["matches"],
                             [{"at": "Data!A1", "text": "=SUM(Sheet1!A1:B1)",
                               "value": "=SUM(Sheet1!A1:B1)", "not_replaceable": "formula"}])

    def test_create_dry_run(self):
        """A dry run reports the aliases and writes nothing."""
        dry = xlsx.create_dry_run(book_plan())
        self.assertTrue(dry.dry_run)
        self.assertFalse(dry.written)
        self.assertEqual(dry.aliases, {"d": "sheet:Data"})

    @unittest.skipUnless(have_soffice(), NO_SOFFICE)
    def test_recalc(self):
        """With recalc the formulas have the values LibreOffice computed."""
        made = xlsx.create(book_plan(), recalc=True)
        self.assertEqual(made.aliases, {"d": "sheet:Data"})
        self.assertEqual(made.hazards[0]["kind"], "stale_values")
        with made.document as book:
            self.assertEqual(book.read(range="Sheet1!A1:C2", view="values")["cells"],
                             {"A1": 1, "B1": 2, "C1": 3, "A2": "x", "C2": True})
            self.assertEqual(book.read(range="Sheet1!A1:C2")["cells"]["C1"], {"f": "=A1+B1", "v": 3})

    def test_recalc_without_libreoffice(self):
        """recalc with a LibreOffice that is not there is refused at the flag."""
        engine = documentdriver.Engine(env={"DD_SOFFICE": "/nonexistent"})
        with self.assertRaises(OperationFailedError) as caught:
            xlsx.create(book_plan(), recalc=True, engine=engine)
        self.assertEqual(caught.exception.path, "--recalc")

    def test_apply(self):
        """apply gives a new workbook; the old one keeps its cells."""
        with xlsx.create(book_plan()).document as book:
            res = book.apply(xlsx.Plan().cell_set(at="Sheet1!A1", value=5), changed="ids")
            with res.document as edited:
                self.assertEqual(edited.read(range="Sheet1!A1:A1", view="values")["cells"], {"A1": 5})
            self.assertEqual(book.read(range="Sheet1!A1:A1", view="values")["cells"], {"A1": 1})
            same = book.apply(xlsx.Plan().cell_set(at="Sheet1!A1", value=1))
            self.assertFalse(same.written)
            self.assertEqual(same.document.base, book.base)
            with self.assertRaises(NotFoundError) as caught:
                book.apply(xlsx.Plan().cell_set(at="Nope!A1", value=1))
            self.assertEqual(caught.exception.path, "ops[0].at")


if __name__ == "__main__":
    unittest.main()
