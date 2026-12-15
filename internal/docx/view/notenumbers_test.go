package view

import (
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/docx/math"
	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/ooxml/ctypes"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/opc"
)

// collidingNotesDocument is a document whose note revisions repeat ids
// other stories hold (ruling Q1 (c) of T37): the body holds w:ins 1, the
// header the sections use w:del 9; footnote 1 holds w:ins 1 (the
// body's id) and w:ins 20; footnote 2 a deleted paragraph mark 9 (the
// header's id) and a w:rPrChange 20 (footnote 1's); footnote 3, which
// nothing references, w:ins 30; footnote 4 w:ins 30 (only the unshown
// note's id) and w:ins 41; endnote 1 w:del 41 (footnote 4's id) and
// w:del 50.
func collidingNotesDocument(t *testing.T) *model.Document {
	t.Helper()
	const decl = `<?xml version="1.0" encoding="UTF-8" standalone="yes"?>` + "\n"
	const ns = ` xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"` +
		` xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"`
	const relsNS = `<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">`
	const date = ` w:author="A" w:date="2020-01-01T00:00:00Z"`
	rel := func(id, typ, target string) string {
		return `<Relationship Id="` + id + `" Type="` + typ + `" Target="` + target + `"/>`
	}
	over := func(part, ct string) string { return `<Override PartName="` + part + `" ContentType="` + ct + `"/>` }
	run := func(text string) string { return `<w:r><w:t xml:space="preserve">` + text + `</w:t></w:r>` }
	delRun := func(text string) string { return `<w:r><w:delText xml:space="preserve">` + text + `</w:delText></w:r>` }
	note := func(tag, id, body string) string {
		return `<w:` + tag + ` w:id="` + id + `">` + body + `</w:` + tag + `>`
	}
	ref := func(tag, id string) string { return `<w:r><w:` + tag + `Reference w:id="` + id + `"/></w:r>` }
	b, err := opc.BuildZip(
		opc.ZipMember{Name: "[Content_Types].xml", Body: decl + `<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">` +
			`<Default Extension="rels" ContentType="` + ctypes.CTPackageRelationships + `"/><Default Extension="xml" ContentType="application/xml"/>` +
			over("/word/document.xml", ctypes.CTWordprocessingmlDocumentMain) +
			over("/word/header1.xml", ctypes.CTWordprocessingmlHeader) +
			over("/word/footnotes.xml", ctypes.CTWordprocessingmlFootnotes) +
			over("/word/endnotes.xml", ctypes.CTWordprocessingmlEndnotes) + `</Types>`},
		opc.ZipMember{Name: "_rels/.rels", Body: decl + relsNS + rel("rId1", ctypes.RelOfficeDocument, "word/document.xml") + `</Relationships>`},
		opc.ZipMember{Name: "word/_rels/document.xml.rels", Body: decl + relsNS +
			rel("rId1", ctypes.RelFootnotes, "footnotes.xml") + rel("rId2", ctypes.RelHeader, "header1.xml") +
			rel("rId3", ctypes.RelEndnotes, "endnotes.xml") + `</Relationships>`},
		opc.ZipMember{Name: "word/document.xml", Body: decl + `<w:document` + ns + `><w:body>` +
			`<w:p><w:ins w:id="1"` + date + `>` + run("Body") + `</w:ins>` +
			ref("footnote", "1") + ref("footnote", "2") + ref("footnote", "4") + ref("endnote", "1") + `</w:p>` +
			`<w:sectPr><w:headerReference w:type="default" r:id="rId2"/></w:sectPr></w:body></w:document>`},
		opc.ZipMember{Name: "word/header1.xml", Body: decl + `<w:hdr` + ns + `><w:p><w:del w:id="9"` + date + `>` +
			delRun("Head") + `</w:del></w:p></w:hdr>`},
		opc.ZipMember{Name: "word/footnotes.xml", Body: decl + `<w:footnotes` + ns + `>` +
			`<w:footnote w:type="separator" w:id="-1"><w:p><w:r><w:separator/></w:r></w:p></w:footnote>` +
			note("footnote", "1", `<w:p><w:r><w:footnoteRef/></w:r><w:ins w:id="1"`+date+`>`+run(" One")+`</w:ins>`+
				`<w:ins w:id="20"`+date+`>`+run(" Twenty")+`</w:ins></w:p>`) +
			note("footnote", "2", `<w:p><w:pPr><w:rPr><w:del w:id="9"`+date+`/></w:rPr></w:pPr><w:r><w:footnoteRef/></w:r>`+
				`<w:r><w:rPr><w:b/><w:rPrChange w:id="20"`+date+`><w:rPr/></w:rPrChange></w:rPr><w:t xml:space="preserve"> Bold</w:t></w:r></w:p>`+
				`<w:p>`+run("Next")+`</w:p>`) +
			note("footnote", "3", `<w:p><w:r><w:footnoteRef/></w:r><w:ins w:id="30"`+date+`>`+run(" Unshown")+`</w:ins></w:p>`) +
			note("footnote", "4", `<w:p><w:r><w:footnoteRef/></w:r><w:ins w:id="30"`+date+`>`+run(" Thirty")+`</w:ins>`+
				`<w:ins w:id="41"`+date+`>`+run(" FortyOne")+`</w:ins></w:p>`) +
			`</w:footnotes>`},
		opc.ZipMember{Name: "word/endnotes.xml", Body: decl + `<w:endnotes` + ns + `>` +
			`<w:endnote w:type="separator" w:id="-1"><w:p><w:r><w:separator/></w:r></w:p></w:endnote>` +
			note("endnote", "1", `<w:p><w:r><w:endnoteRef/></w:r><w:del w:id="41"`+date+`>`+delRun(" Gone")+`</w:del>`+
				`<w:del w:id="50"`+date+`>`+delRun(" Fifty")+`</w:del></w:p>`) +
			`</w:endnotes>`},
	)
	if err != nil {
		t.Fatal(err)
	}
	d, err := model.OpenDocument(b)
	if err != nil {
		t.Fatal(err)
	}
	return d
}

// TestNoteRevisionCollisions (T37 C1b, ruling Q1 (c)): a revision inside
// a shown note whose id the body, a header or footer the sections use, or
// an earlier shown note already holds is written with no number
// (data-revision left off, data-break-* empty) and Collides reports it;
// every other note revision keeps its number.
func TestNoteRevisionCollisions(t *testing.T) {
	d := collidingNotesDocument(t)
	opt := Options{Equation: math.OMMLToLaTeX}
	r, err := RenderAgent(d, Markup, opt)
	if err != nil {
		t.Fatal(err)
	}
	html := r.HTML
	for _, want := range []string{
		`<ins data-revision="1" data-author="A">Body</ins>`,     // the body's own
		`<del data-revision="9" data-author="A">Head</del>`,     // the header's own
		`<ins data-author="A"> One</ins>`,                       // footnote 1: the body's id
		`<ins data-revision="20" data-author="A"> Twenty</ins>`, // footnote 1: its own
		`data-break-del=""`, // footnote 2: the header's id
		`<b data-format-change="true" data-author="A"> Bold</b>`, // footnote 2: footnote 1's id
		`<ins data-revision="30" data-author="A"> Thirty</ins>`,  // footnote 4: only the unshown note had 30
		`<ins data-revision="41" data-author="A"> FortyOne</ins>`,
		`<del data-author="A"> Gone</del>`, // endnote 1: footnote 4's id
		`<del data-revision="50" data-author="A"> Fifty</del>`,
	} {
		if !strings.Contains(html, want) {
			t.Errorf("markup lacks %s\n%s", want, html)
		}
	}
	for _, gone := range []string{`data-revision="1" data-author="A"> One`, `data-break-del="9"`, `data-revision="41" data-author="A"> Gone`, `data-revision="20" data-author="A"> Bold`} {
		if strings.Contains(html, gone) {
			t.Errorf("markup still numbers %s", gone)
		}
	}
	s := NotesShown(r)
	shownOf, err := NotesShownOf(d, opt)
	if err != nil {
		t.Fatal(err)
	}
	for _, row := range []struct {
		part, local, id, text string
		want                  bool
	}{
		{"word/footnotes.xml", "ins", "1", "", true},
		{"word/footnotes.xml", "ins", "20", "", false},
		{"word/footnotes.xml", "del", "9", "", true},
		{"word/footnotes.xml", "rPrChange", "20", "", true},
		{"word/footnotes.xml", "ins", "30", " Unshown", false},
		{"word/footnotes.xml", "ins", "30", " Thirty", false},
		{"word/footnotes.xml", "ins", "41", "", false},
		{"word/endnotes.xml", "del", "41", "", true},
		{"word/endnotes.xml", "del", "50", "", false},
		{d.Pkg.DocumentPartName(), "ins", "1", "", false},
	} {
		n := findElement(t, d, row.part, row.local, func(n *tree.Node) bool {
			return model.AttrOr(n, "id") == row.id && (row.text == "" || strings.Contains(textOf(n), row.text))
		})
		if got := s.Collides(n); got != row.want {
			t.Errorf("Collides(%s w:%s %s%s) = %v, want %v", row.part, row.local, row.id, row.text, got, row.want)
		}
		if got := shownOf.Collides(n); got != row.want {
			t.Errorf("NotesShownOf: Collides(%s w:%s %s%s) = %v, want %v", row.part, row.local, row.id, row.text, got, row.want)
		}
	}
	var none *ShownNotes
	if none.Collides(findElement(t, d, "word/footnotes.xml", "ins", func(*tree.Node) bool { return true })) {
		t.Error("a nil ShownNotes reports a collision")
	}
}

// TestNoteRevisionCollisionsOtherViews (T37 C1b): the final and original
// views show no revision numbers, so they are unchanged by collisions,
// and the full (non-agent) markup leaves the same numbers off as the
// agent markup.
func TestNoteRevisionCollisionsOtherViews(t *testing.T) {
	d := collidingNotesDocument(t)
	opt := Options{Equation: math.OMMLToLaTeX}
	r, err := Render(d, Markup, opt)
	if err != nil {
		t.Fatal(err)
	}
	if !strings.Contains(r.HTML, `<ins data-author="A"> One</ins>`) || !strings.Contains(r.HTML, `<ins data-revision="20" data-author="A"> Twenty</ins>`) {
		t.Errorf("full markup numbers differ from the agent markup's:\n%s", r.HTML)
	}
	for _, v := range []View{Final, Original} {
		r, err := RenderAgent(d, v, opt)
		if err != nil {
			t.Fatal(err)
		}
		if strings.Contains(r.HTML, "data-revision") || strings.Contains(r.HTML, "data-break-") {
			t.Errorf("view %v shows revision markers:\n%s", v, r.HTML)
		}
	}
}

// textOf is the text of n's w:t and w:delText descendants.
func textOf(n *tree.Node) string {
	var b strings.Builder
	n.Walk(func(c *tree.Node) bool {
		if model.IsW(c, "t") || model.IsW(c, "delText") {
			b.WriteString(c.Text())
		}
		return true
	})
	return b.String()
}
