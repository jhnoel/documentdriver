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
// other stories hold: the body holds w:ins 1, the header the sections
// use w:del 9; footnote 1 holds w:ins 1 (the body's id) and w:ins 20;
// footnote 2 a deleted paragraph mark 9 (the header's id) and a
// w:rPrChange 20 (footnote 1's); footnote 3, which nothing references,
// w:ins 30; footnote 4 w:ins 30 (only the unshown note's id) and w:ins
// 41; endnote 1 w:del 41 (footnote 4's id) and w:del 50.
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

// TestRevisionNumbersAcrossStories (ruling B46): a revision whose id an
// earlier listed revision holds (the body, a header or footer the
// sections use, a note shown earlier in story order) is shown as
// "id~k", k counting the listed revisions with that id; a note nothing
// references is not listed and does not count. Number gives the same
// number the markup shows, from the render and from NotesShownOf.
func TestRevisionNumbersAcrossStories(t *testing.T) {
	d := collidingNotesDocument(t)
	opt := Options{Equation: math.OMMLToLaTeX}
	r, err := RenderAgent(d, Markup, opt)
	if err != nil {
		t.Fatal(err)
	}
	html := r.HTML
	for _, want := range []string{
		`<ins data-revision="1" data-author="A">Body</ins>`,                           // the body's own
		`<del data-revision="9" data-author="A">Head</del>`,                           // the header's own
		`<ins data-revision="1~2" data-author="A"> One</ins>`,                         // footnote 1: the body's id
		`<ins data-revision="20" data-author="A"> Twenty</ins>`,                       // footnote 1: its own
		`data-break-del="9~2"`,                                                        // footnote 2: the header's id
		`<b data-format-change="true" data-revision="20~2" data-author="A"> Bold</b>`, // footnote 2: footnote 1's id
		`<ins data-revision="30" data-author="A"> Thirty</ins>`,                       // footnote 4: only the unshown note had 30
		`<ins data-revision="41" data-author="A"> FortyOne</ins>`,
		`<del data-revision="41~2" data-author="A"> Gone</del>`, // endnote 1: footnote 4's id
		`<del data-revision="50" data-author="A"> Fifty</del>`,
	} {
		if !strings.Contains(html, want) {
			t.Errorf("markup lacks %s\n%s", want, html)
		}
	}
	if strings.Contains(html, `data-revision=""`) || strings.Contains(html, `data-break-del=""`) || strings.Contains(html, `<ins data-author`) {
		t.Errorf("markup shows a revision without its number:\n%s", html)
	}
	s := NotesShown(r)
	shownOf, err := NotesShownOf(d, opt)
	if err != nil {
		t.Fatal(err)
	}
	for _, row := range []struct {
		part, local, id, text string
		want                  string
	}{
		{"word/footnotes.xml", "ins", "1", "", "1~2"},
		{"word/footnotes.xml", "ins", "20", "", "20"},
		{"word/footnotes.xml", "del", "9", "", "9~2"},
		{"word/footnotes.xml", "rPrChange", "20", "", "20~2"},
		{"word/footnotes.xml", "ins", "30", " Thirty", "30"},
		{"word/footnotes.xml", "ins", "41", "", "41"},
		{"word/endnotes.xml", "del", "41", "", "41~2"},
		{"word/endnotes.xml", "del", "50", "", "50"},
		{d.Pkg.DocumentPartName(), "ins", "1", "", "1"},
		{"word/header1.xml", "del", "9", "", "9"},
	} {
		n := findElement(t, d, row.part, row.local, func(n *tree.Node) bool {
			return model.AttrOr(n, "id") == row.id && (row.text == "" || strings.Contains(textOf(n), row.text))
		})
		if got := s.Number(n); got != row.want {
			t.Errorf("Number(%s w:%s %s%s) = %q, want %q", row.part, row.local, row.id, row.text, got, row.want)
		}
		if got := shownOf.Number(n); got != row.want {
			t.Errorf("NotesShownOf: Number(%s w:%s %s%s) = %q, want %q", row.part, row.local, row.id, row.text, got, row.want)
		}
	}
	var none *ShownNotes
	if got := none.Number(findElement(t, d, "word/footnotes.xml", "ins", func(*tree.Node) bool { return true })); got != "1" {
		t.Errorf("a nil ShownNotes numbers a revision %q, want its id 1", got)
	}
}

// TestRevisionNumbersOtherViews: the final and original views show no
// revision numbers, and the full (non-agent) markup shows the same
// numbers as the agent markup.
func TestRevisionNumbersOtherViews(t *testing.T) {
	d := collidingNotesDocument(t)
	opt := Options{Equation: math.OMMLToLaTeX}
	r, err := Render(d, Markup, opt)
	if err != nil {
		t.Fatal(err)
	}
	if !strings.Contains(r.HTML, `<ins data-revision="1~2" data-author="A"> One</ins>`) || !strings.Contains(r.HTML, `<ins data-revision="20" data-author="A"> Twenty</ins>`) {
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

// TestRevisionNumbersInBody (ruling B46): one id on five listed
// revisions of the body is shown as 5, 5~2, ... in list order (per
// paragraph its insertions and deletions, its paragraph mark, then its
// property changes), on adjacent insertions too, which stay two
// elements; a filtered render (AffectedMarkup) and StoryRevisionNumbers
// give the same numbers as the whole render, and a document whose ids
// do not repeat shows the stored ids.
func TestRevisionNumbersInBody(t *testing.T) {
	const by = ` w:author="X" w:date="2020-01-01T00:00:00Z"`
	ins := func(id, text string) string {
		return `<w:ins w:id="` + id + `"` + by + `><w:r><w:t>` + text + `</w:t></w:r></w:ins>`
	}
	body := func(ids ...string) string {
		return `<w:p w14:paraId="00000001"><w:r><w:t xml:space="preserve">Text </w:t></w:r>` + ins(ids[0], "alpha") + ins(ids[1], "beta") + `</w:p>` +
			`<w:p w14:paraId="00000002"><w:pPr><w:rPr><w:ins w:id="` + ids[2] + `"` + by + `/></w:rPr></w:pPr>` + ins(ids[3], "gamma") +
			`<w:r><w:rPr><w:b/><w:rPrChange w:id="` + ids[4] + `"` + by + `><w:rPr/></w:rPrChange></w:rPr><w:t>bold</w:t></w:r></w:p>`
	}
	d := build(t, map[string]string{"word/document.xml": docHead + body("5", "5", "5", "5", "5") + `</w:body></w:document>`})
	opt := Options{Equation: latex}
	r, err := RenderAgent(d, Markup, opt)
	if err != nil {
		t.Fatal(err)
	}
	first := `<ins data-revision="5" data-author="X">alpha</ins><ins data-revision="5~2" data-author="X">beta</ins>`
	second := []string{`data-break-ins="5~4"`, `<ins data-revision="5~3" data-author="X">gamma</ins>`,
		`<b data-format-change="true" data-revision="5~5" data-author="X">bold</b>`}
	for _, want := range append([]string{first}, second...) {
		if !strings.Contains(r.HTML, want) {
			t.Errorf("markup lacks %s\n%s", want, r.HTML)
		}
	}
	affected, err := AffectedMarkup(d, []string{"00000002"}, opt)
	if err != nil {
		t.Fatal(err)
	}
	for _, want := range second {
		if !strings.Contains(affected["00000002"], want) {
			t.Errorf("filtered render lacks %s\n%s", want, affected["00000002"])
		}
	}
	nums := StoryRevisionNumbers(d.Pkg, d.XML)
	for _, row := range []struct{ local, text, want string }{
		{"ins", "alpha", "5"}, {"ins", "beta", "5~2"}, {"ins", "gamma", "5~3"}, {"rPrChange", "", "5~5"},
	} {
		n := findElement(t, d, d.Pkg.DocumentPartName(), row.local, func(n *tree.Node) bool { return strings.Contains(textOf(n), row.text) })
		if got := nums.Of(n); got != row.want {
			t.Errorf("StoryRevisionNumbers: %s %s = %q, want %q", row.local, row.text, got, row.want)
		}
	}
	plain := build(t, map[string]string{"word/document.xml": docHead + body("5", "6", "7", "8", "9") + `</w:body></w:document>`})
	if got := StoryRevisionNumbers(plain.Pkg, plain.XML); got != nil {
		t.Errorf("numbers with ids 5 to 9 once each: %v, want none", got)
	}
	pr, err := RenderAgent(plain, Markup, opt)
	if err != nil {
		t.Fatal(err)
	}
	if strings.Contains(pr.HTML, "~") {
		t.Errorf("markup with unique ids shows a ~ number:\n%s", pr.HTML)
	}
}
