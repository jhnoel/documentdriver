"""docx through the SDK: the example of docs/python-sdk-design.md, section 2, and its refusals.

Paragraph ids and hashes depend on the document's bytes, so the tests
assert counts, texts, alias names and shapes instead.
"""

import json
import os
import tempfile
import unittest

import documentdriver
from documentdriver import docx
from documentdriver.errors import NotFoundError, StaleBaseError, UsageError

HTML = "<h1>Report</h1><p>This is a draft of the report.</p><p>Second draft paragraph.</p>"


def review_plan(doc):
    """Return the plan of the example: two tracked replacements, a new paragraph and a comment on it."""
    hits = doc.find("draft")
    plan = docx.Plan(change_mode="track", author="Ada", base=doc.base)
    for m in hits["matches"]:
        plan.text_replace(at=m["at"], select="draft", with_="final", all=True)
    plan.paragraph_insert(at=hits["matches"][-1]["at"], position="after",
                          html="<p>Reviewed.</p>", as_="note")
    plan.comment_add(at="$note", text="Check the date")
    return plan


class DocxTest(unittest.TestCase):
    """The docx commands on a document the tests create."""

    def setUp(self):
        """Create the document from HTML."""
        self.doc = docx.create(html=HTML).document
        self.addCleanup(self.doc.close)

    def test_create(self):
        """create returns a docx Document; a dry run returns a result without one."""
        self.assertIsInstance(self.doc, docx.Document)
        dry = docx.create_dry_run(html=HTML)
        self.assertTrue(dry.dry_run)
        self.assertFalse(dry.written)
        self.assertFalse(hasattr(dry, "document"))

    def test_create_with_a_plan(self):
        """create applies a plan to a document without content or to the HTML's; it needs no change_mode."""
        table = "<p>First</p><table><tr><td>b</td></tr></table>"
        for html, at, found in ((None, "00000001", 0), (table, "table:1/row:1/cell:1", 1)):
            plan = {"ops": [{"op": "paragraph.replace", "at": at, "html": "<p>caf\u00e9</p>"}]}
            made = docx.create(plan, html=html)
            self.addCleanup(made.document.close)
            self.assertEqual(made["change_mode"], "direct")
            self.assertEqual(len(made.document.find("caf\u00e9")["matches"]), 1)
            self.assertEqual(len(made.document.find("First")["matches"]), found)
        blank = docx.create()
        self.addCleanup(blank.document.close)
        self.assertEqual((blank.changed, blank["contents"]["paragraphs"]), ([], 1))

    def test_find(self):
        """find lists the paragraphs with the text; a query that starts with - is a query."""
        hits = self.doc.find("draft")
        self.assertEqual(hits.format, "docx")
        self.assertEqual(hits.base, self.doc.base)
        self.assertEqual([m["text"] for m in hits["matches"]],
                         ["This is a draft of the report.", "Second draft paragraph."])
        self.assertEqual(self.doc.find("DRAFT")["matches"], [])
        self.assertEqual(len(self.doc.find("DRAFT", ignore_case=True)["matches"]), 2)
        self.assertEqual(self.doc.find("-draft")["matches"], [])

    def test_review(self):
        """The example: a tracked edit, its result, and the new document beside the old one."""
        doc, plan = self.doc, review_plan(self.doc)
        before = doc.to_bytes()
        dry = doc.apply_dry_run(plan)
        self.assertTrue(dry.dry_run)
        self.assertIsNone(dry.new_base)

        res = doc.apply(plan, changed="ids")
        self.assertTrue(res.written)
        self.assertEqual(list(res.aliases), ["note"])
        targets = [op["at"] for op in plan.to_dict()["ops"][:2]]
        self.assertEqual(res.changed, targets + [res.aliases["note"], "section:final", "comment:0"])

        edited = res.document
        self.addCleanup(edited.close)
        self.assertIsInstance(edited, docx.Document)
        self.assertEqual(edited.base, res.new_base)
        self.assertNotEqual(edited.base, doc.base)
        self.assertEqual(doc.to_bytes(), before)
        self.assertEqual(edited.read(kind="comments")["comments"][0]["root"]["text"], "Check the date")
        self.assertIs(edited.validate(against=doc)["valid"], True)
        self.assertEqual(sorted(doc.diff(edited, changed="ids")["changed"]), sorted(res.changed))
        self.assertEqual([m["text"] for m in edited.find("final")["matches"]],
                         ["This is a final of the report.", "Second final paragraph."])

        with self.assertRaises(StaleBaseError) as caught:
            edited.apply(plan)
        self.assertEqual(caught.exception.path, "base")

    def test_second_document_from_bytes(self):
        """diff and validate take the other document as a Document or as any source."""
        edited = self.doc.apply(review_plan(self.doc)).document
        self.addCleanup(edited.close)
        self.assertEqual(self.doc.diff(edited.to_bytes()), self.doc.diff(edited))
        self.assertIs(edited.validate(against=self.doc.to_bytes())["valid"], True)

    def test_save_and_open(self):
        """save writes the bytes; open takes a path or bytes, with the format given or recognised."""
        with tempfile.TemporaryDirectory() as directory:
            path = os.path.join(directory, "report-edited.docx")
            self.doc.save(path)
            self.assertEqual(os.listdir(directory), ["report-edited.docx"])
            for opened in (docx.open(path), docx.open(self.doc.to_bytes()), documentdriver.open(path)):
                with opened:
                    self.assertIsInstance(opened, docx.Document)
                    self.assertEqual(opened.base, self.doc.base)

    def test_no_op(self):
        """A plan that changes nothing writes nothing and gives the document back."""
        at = self.doc.find("draft")["matches"][0]["at"]
        res = self.doc.apply(docx.Plan(change_mode="direct").text_replace(at=at, select="draft", with_="draft"))
        self.assertFalse(res.written)
        self.assertEqual(res.document.base, self.doc.base)
        self.assertEqual(res.new_base, res.base)
        self.assertEqual(res.parts, [])

    def test_plan_as_object_or_json(self):
        """A plan object or its JSON text gives the bytes the builder gives."""
        at = self.doc.find("draft")["matches"][0]["at"]
        built = docx.Plan(change_mode="direct").text_replace(at=at, select="draft", with_="final")
        plan = {"change_mode": "direct", "ops": [{"op": "text.replace", "at": at, "select": "draft", "with": "final"}]}
        self.assertEqual(built.to_dict(), plan)
        bases = {self.doc.apply(p).new_base for p in (built, plan, json.dumps(plan))}
        self.assertEqual(len(bases), 1)

    def test_xml(self):
        """xml gives a paragraph's XML as text or bytes, and the part list as the JSON text printed."""
        at = self.doc.find("draft")["matches"][0]["at"]
        text = self.doc.xml(at)
        self.assertTrue(text.startswith("<w:p"), text[:40])
        self.assertEqual(self.doc.xml_bytes(at).decode("utf-8"), text)
        self.assertIn("/word/document.xml", [p["name"] for p in json.loads(self.doc.xml())["parts"]])

    def test_errors(self):
        """Refusals come as the class of their code, with the path of what is wrong."""
        plan = docx.Plan(change_mode="direct").text_replace(
            at=self.doc.find("draft")["matches"][0]["at"], select="zzz", with_="x")
        with self.assertRaises(NotFoundError) as caught:
            self.doc.apply(plan)
        self.assertEqual((caught.exception.path, caught.exception.exit_code), ("ops[0].select", 1))
        with self.assertRaises(UsageError) as caught:
            self.doc.read(kind="nope")
        self.assertEqual(caught.exception.exit_code, 2)

    def test_help(self):
        """help gives the format's topics; the schema topic is JSON."""
        self.assertIsInstance(json.loads(docx.help("schema")), dict)
        self.assertIn("text.replace", docx.help("ops"))
        self.assertEqual(docx.Document.help("find"), docx.help("find"))
        self.assertEqual(documentdriver.help("docx", "find"), docx.help("find"))

    def test_format_by_its_programs_name(self):
        """word, excel, powerpoint and visio are taken for the formats, which keep their names."""
        for name, format in {"word": "docx", "excel": "xlsx", "powerpoint": "pptx", "visio": "vsdx"}.items():
            self.assertEqual(documentdriver.help(name), documentdriver.help(format))
            self.assertEqual(documentdriver.command(name), documentdriver.command(format))
            self.assertEqual(documentdriver.Engine().help(name), documentdriver.Engine().help(format))
        self.assertNotIn("word", documentdriver.names())
        with self.assertRaises(NotFoundError) as caught:
            documentdriver.run("word", ["xml", "in.docx", "nope"], {"in.docx": self.doc.to_bytes()}, parse=False)
        self.assertEqual(caught.exception.format, "docx")

    def test_help_on_several_topics(self):
        """Each page is as it is alone; one there is no help on refuses them all."""
        self.assertEqual(docx.help("find", "row.insert"), docx.help("find") + "\n" + docx.help("row.insert"))
        with self.assertRaises(UsageError) as caught:
            documentdriver.help("docx", "rows.insert", "row.delete")
        self.assertEqual(len(caught.exception.errors), 1)
        first = caught.exception.suggestions[0]
        self.assertEqual((first["name"], sorted(first)), ("row.insert", ["caption", "name", "usage"]))
        self.assertIn("\n  row.insert: %s: " % first["usage"], str(caught.exception))
        with self.assertRaises(UsageError) as caught:
            docx.help("nope", "neither")
        self.assertEqual(len(caught.exception.errors), 2)

    def test_version(self):
        """version gives the program's name, release and formats."""
        self.assertEqual(list(documentdriver.version()), ["tool", "version", "formats"])


if __name__ == "__main__":
    unittest.main()
