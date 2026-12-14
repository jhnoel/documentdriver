package apply

import (
	"bytes"
	"os"
	"path/filepath"
	"regexp"
	"strings"
	"testing"

	docxedit "github.com/jhnoel/documentdriver/internal/docx/edit"
	"github.com/jhnoel/documentdriver/internal/docx/math"
	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/docx/read"
	"github.com/jhnoel/documentdriver/internal/laws"
	"github.com/jhnoel/documentdriver/internal/ooxml/ctypes"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/opc"
)

// noteBody is the body paragraph the footnote tests write a note into.
const noteBody = `<w:p w14:paraId="0000000A"><w:r><w:t>Alpha beta</w:t></w:r></w:p>`

// noteOps are the three operations that write a new footnote, each
// adding the note "Note one." to paragraph 0000000A (paragraph.insert
// into the paragraph it adds).
var noteOps = map[string]string{
	"text.insert":       `[{"op":"text.insert","at":"0000000A","select":"Alpha","position":"after","html":"<footnote>Note <i>one</i>.</footnote>"}]`,
	"paragraph.insert":  `[{"op":"paragraph.insert","at":"0000000A","position":"after","html":"<p>New<footnote>Note <i>one</i>.</footnote> para</p>"}]`,
	"paragraph.replace": `[{"op":"paragraph.replace","at":"0000000A","html":"Alpha<footnote>Note <i>one</i>.</footnote> beta"}]`,
}

// partXML returns part name of the package at path, "" when it has none.
func partXML(t *testing.T, path, name string) string {
	t.Helper()
	parts, err := laws.Parts(path)
	if err != nil {
		t.Fatal(err)
	}
	for n, b := range parts {
		if strings.EqualFold(strings.TrimPrefix(n, "/"), strings.TrimPrefix(name, "/")) {
			return string(b)
		}
	}
	return ""
}

// readMarkup is read's markup of the document at path.
func readMarkup(t *testing.T, path string) string {
	t.Helper()
	b, err := os.ReadFile(path) //nolint:gosec // G304: the test's own copy
	if err != nil {
		t.Fatal(err)
	}
	res, err := read.Read(b, "document", "", read.Options{Equation: math.OMMLToLaTeX})
	if err != nil {
		t.Fatal(err)
	}
	m, _ := res.Object()["markup"].(string)
	return m
}

// insideIns reports whether the first occurrence of needle in s lies
// inside a w:ins.
func insideIns(s, needle string) bool {
	at := strings.Index(s, needle)
	if at < 0 {
		return false
	}
	open := strings.LastIndex(s[:at], "<w:ins ")
	return open >= 0 && !strings.Contains(s[open:at], "</w:ins>")
}

// notePara matches a note's paragraph in read's markup, with its id.
var notePara = regexp.MustCompile(`<div data-note-body="footnote" data-note-id="(\d+)"><p id="([0-9A-F]{8})"[^>]*>(.*?)</p></div>`)

// TestFootnoteNewPart: each operation that takes a <footnote>, in both
// modes, on a document without a footnotes part, adds the part (content
// type, relationship, the separators Word writes as ids -1 and 0) and
// note 1, its reference a superscript run (the document has no footnote
// reference style) inside the author's insertion when tracked. read
// shows the note as it shows existing ones, and its paragraph is
// addressable by the id read shows.
func TestFootnoteNewPart(t *testing.T) {
	for name, opsJSON := range noteOps {
		for _, mode := range []string{"track", "direct"} {
			t.Run(name+"/"+mode, func(t *testing.T) {
				path := writeDocx(t, noteBody)
				if r := commit(t, path, opsText(t, path, mode, opsJSON)); r.Outcome != Committed {
					t.Fatalf("%s %+v", r.Outcome, r.Diagnostic)
				}
				main, notes := mainXML(t, path), partXML(t, path, "word/footnotes.xml")
				for _, w := range []string{`<w:footnote w:type="separator" w:id="-1">`, `<w:footnote w:type="continuationSeparator" w:id="0">`, `<w:footnote w:id="1">`, `<w:footnoteRef/>`} {
					if !strings.Contains(notes, w) {
						t.Errorf("no %s in the footnotes part\n%s", w, notes)
					}
				}
				if !strings.Contains(main, `<w:r><w:rPr><w:vertAlign w:val="superscript"/></w:rPr><w:footnoteReference w:id="1"/></w:r>`) {
					t.Errorf("no superscript reference to note 1 in\n%s", main)
				}
				if got := insideIns(main, "<w:footnoteReference"); got != (mode == "track") {
					t.Errorf("reference inside w:ins: %v in %s mode\n%s", got, mode, main)
				}
				if got := insideIns(notes, `Note </w:t>`); got != (mode == "track") {
					t.Errorf("note text inside w:ins: %v in %s mode\n%s", got, mode, notes)
				}
				if ct := partXML(t, path, "[Content_Types].xml"); !strings.Contains(ct, `<Override PartName="/word/footnotes.xml" ContentType="`+ctypes.CTWordprocessingmlFootnotes+`"/>`) {
					t.Errorf("no footnotes content type in\n%s", ct)
				}
				if rels := partXML(t, path, "word/_rels/document.xml.rels"); !strings.Contains(rels, `Type="`+ctypes.RelFootnotes+`" Target="footnotes.xml"`) {
					t.Errorf("no footnotes relationship in\n%s", rels)
				}
				m := readMarkup(t, path)
				if !strings.Contains(m, `<sup data-note="footnote" data-note-id="1"`) {
					t.Errorf("read shows no reference to note 1:\n%s", m)
				}
				sub := notePara.FindStringSubmatch(m)
				if sub == nil || sub[1] != "1" || !strings.Contains(sub[3], "Note <i>one</i>.") {
					t.Fatalf("read shows no note 1 with its text and paragraph id:\n%s", m)
				}
				// The note's paragraph is addressed by the id read shows.
				ops := `[{"op":"text.replace","at":"` + sub[2] + `","select":"one","with":"two"}]`
				if r := commit(t, path, opsText(t, path, mode, ops)); r.Outcome != Committed {
					t.Fatalf("text.replace in the note: %s %+v", r.Outcome, r.Diagnostic)
				}
				if m := readMarkup(t, path); !strings.Contains(m, "<i>two</i>") {
					t.Errorf("the note's text was not replaced:\n%s", m)
				}
			})
		}
	}
}

// localizedNotes is a package with styles, settings, a header, a text
// box and a footnotes part holding note 3: the footnote styles have
// Word's German ids (found by their English names), and paragraph
// 0000000B references note 3.
func localizedNotes(t *testing.T) string {
	t.Helper()
	const ns = ` xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"` +
		` xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"` +
		` xmlns:v="urn:schemas-microsoft-com:vml"` +
		` xmlns:w14="http://schemas.microsoft.com/office/word/2010/wordml"` +
		` xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006" mc:Ignorable="w14"`
	const decl = `<?xml version="1.0" encoding="UTF-8" standalone="yes"?>` + "\n"
	over := func(part, ct string) string { return `<Override PartName="` + part + `" ContentType="` + ct + `"/>` }
	rel := func(id, typ, target string) string {
		return `<Relationship Id="` + id + `" Type="` + typ + `" Target="` + target + `"/>`
	}
	b, err := opc.BuildZip(
		opc.ZipMember{Name: "[Content_Types].xml", Body: decl + `<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">` +
			`<Default Extension="rels" ContentType="` + ctypes.CTPackageRelationships + `"/><Default Extension="xml" ContentType="application/xml"/>` +
			over("/word/document.xml", ctypes.CTWordprocessingmlDocumentMain) + over("/word/styles.xml", ctypes.CTWordprocessingmlStyles) +
			over("/word/settings.xml", ctypes.CTWordprocessingmlSettings) + over("/word/footnotes.xml", ctypes.CTWordprocessingmlFootnotes) +
			over("/word/header1.xml", ctypes.CTWordprocessingmlHeader) + `</Types>`},
		opc.ZipMember{Name: "_rels/.rels", Body: decl + `<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">` +
			rel("rId1", ctypes.RelOfficeDocument, "word/document.xml") + `</Relationships>`},
		opc.ZipMember{Name: "word/_rels/document.xml.rels", Body: decl + `<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">` +
			rel("rId1", ctypes.RelStyles, "styles.xml") + rel("rId2", ctypes.RelSettings, "settings.xml") +
			rel("rId3", ctypes.RelFootnotes, "footnotes.xml") + rel("rId4", ctypes.RelHeader, "header1.xml") + `</Relationships>`},
		opc.ZipMember{Name: "word/document.xml", Body: decl + `<w:document` + ns + `><w:body>` + noteBody +
			`<w:p w14:paraId="0000000B"><w:r><w:t>Gamma</w:t></w:r><w:r><w:rPr><w:rStyle w:val="Funotenzeichen"/></w:rPr><w:footnoteReference w:id="3"/></w:r></w:p>` +
			`<w:p w14:paraId="0000000F"><w:r><w:pict><v:shape style="width:100pt;height:50pt"><v:textbox><w:txbxContent>` +
			`<w:p w14:paraId="0000000C"><w:r><w:t>Boxed text</w:t></w:r></w:p></w:txbxContent></v:textbox></v:shape></w:pict></w:r></w:p>` +
			`<w:sectPr><w:headerReference w:type="default" r:id="rId4"/></w:sectPr></w:body></w:document>`},
		opc.ZipMember{Name: "word/styles.xml", Body: decl + `<w:styles` + ns + `>` +
			`<w:style w:type="paragraph" w:default="1" w:styleId="Standard"><w:name w:val="Normal"/></w:style>` +
			`<w:style w:type="paragraph" w:styleId="Funotentext"><w:name w:val="footnote text"/><w:basedOn w:val="Standard"/></w:style>` +
			`<w:style w:type="character" w:styleId="Funotenzeichen"><w:name w:val="footnote reference"/><w:rPr><w:vertAlign w:val="superscript"/></w:rPr></w:style>` +
			`</w:styles>`},
		opc.ZipMember{Name: "word/settings.xml", Body: decl + `<w:settings` + ns + `><w:footnotePr><w:footnote w:id="-1"/><w:footnote w:id="0"/></w:footnotePr></w:settings>`},
		opc.ZipMember{Name: "word/footnotes.xml", Body: decl + `<w:footnotes` + ns + `>` +
			`<w:footnote w:type="separator" w:id="-1"><w:p><w:r><w:separator/></w:r></w:p></w:footnote>` +
			`<w:footnote w:type="continuationSeparator" w:id="0"><w:p><w:r><w:continuationSeparator/></w:r></w:p></w:footnote>` +
			`<w:footnote w:id="3"><w:p w14:paraId="0000000E"><w:pPr><w:pStyle w:val="Funotentext"/></w:pPr><w:r><w:rPr><w:rStyle w:val="Funotenzeichen"/></w:rPr><w:footnoteRef/></w:r>` +
			`<w:r><w:t xml:space="preserve"> Old note.</w:t></w:r></w:p></w:footnote></w:footnotes>`},
		opc.ZipMember{Name: "word/header1.xml", Body: decl + `<w:hdr` + ns + `><w:p w14:paraId="0000000D"><w:r><w:t>Head text</w:t></w:r></w:p></w:hdr>`},
	)
	if err != nil {
		t.Fatal(err)
	}
	path := filepath.Join(t.TempDir(), "notes.docx")
	if err := os.WriteFile(path, b, 0o600); err != nil {
		t.Fatal(err)
	}
	return path
}

// TestFootnoteExistingPart: a note added to a document with footnotes
// takes the next id, the document's footnote styles (found by name), and
// changes nothing else: no second separator, settings, content types and
// relationships as they were, every other paragraph and note keeping
// its bytes.
func TestFootnoteExistingPart(t *testing.T) {
	for name, opsJSON := range noteOps {
		t.Run(name, func(t *testing.T) {
			src := localizedNotes(t)
			path := laws.Private(t, src)
			if r := commit(t, path, opsText(t, path, "direct", opsJSON)); r.Outcome != Committed {
				t.Fatalf("%s %+v", r.Outcome, r.Diagnostic)
			}
			main, notes := mainXML(t, path), partXML(t, path, "word/footnotes.xml")
			if !strings.Contains(main, `<w:r><w:rPr><w:rStyle w:val="Funotenzeichen"/></w:rPr><w:footnoteReference w:id="4"/></w:r>`) {
				t.Errorf("no styled reference to note 4 in\n%s", main)
			}
			if !strings.Contains(notes, `<w:footnote w:id="4"><w:p w14:paraId="`) || !strings.Contains(notes, `<w:pPr><w:pStyle w:val="Funotentext"/></w:pPr><w:r><w:rPr><w:rStyle w:val="Funotenzeichen"/></w:rPr><w:footnoteRef/></w:r>`) {
				t.Errorf("note 4 is not in the footnote styles:\n%s", notes)
			}
			if n := strings.Count(notes, `w:type="separator"`); n != 1 {
				t.Errorf("%d separators", n)
			}
			before, err := laws.Parts(src)
			if err != nil {
				t.Fatal(err)
			}
			after, err := laws.Parts(path)
			if err != nil {
				t.Fatal(err)
			}
			for n, b := range before {
				if n != "/word/document.xml" && n != "/word/footnotes.xml" && !bytes.Equal(b, after[n]) {
					t.Errorf("%s changed", n)
				}
			}
			if len(after) != len(before) {
				t.Errorf("%d parts became %d", len(before), len(after))
			}
			owns := func(e *tree.Node) bool {
				v, _ := model.Attr(e, "paraId")
				return model.IsW(e, "p") && (v == "0000000A" || name == "paragraph.insert" && v == "")
			}
			if err := laws.Kept(src, path, "/word/document.xml", docxedit.Units(), owns); err != nil {
				t.Error(err)
			}
			if err := laws.Kept(src, path, "/word/footnotes.xml", docxedit.Units(), func(*tree.Node) bool { return false }); err != nil {
				t.Error(err)
			}
			if !strings.Contains(readMarkup(t, path), " Old note.") {
				t.Error("read no longer shows note 3")
			}
		})
	}
}

// TestFootnoteRefusals: a footnote is refused, naming the element, where
// Word has none (a header, a note, a text box, a header.set or a
// table.insert cell) and inside a footnote; an endnote is refused; and
// text.insert's html takes text and <footnote> only. A refused plan
// writes nothing.
func TestFootnoteRefusals(t *testing.T) {
	for _, c := range []struct {
		name, ops, code, path string
		msg                   string
	}{
		{"nested", `[{"op":"text.insert","at":"0000000A","position":"after","html":"<footnote>a<footnote>b</footnote></footnote>"}]`, "invalid_operation", "ops[0].html<footnote>", "cannot hold a footnote"},
		{"nested paragraph.insert", `[{"op":"paragraph.insert","at":"0000000A","position":"after","html":"x<footnote>a<footnote>b</footnote></footnote>"}]`, "invalid_operation", "ops[0].html<footnote>", "cannot hold a footnote"},
		{"image in a note", `[{"op":"paragraph.insert","at":"0000000A","position":"after","html":"x<footnote>a<img src=\"data:image/png;base64,iVBORw0KGgo=\"/></footnote>"}]`, "invalid_operation", "ops[0].html", "holds no image"},
		{"header paragraph", `[{"op":"text.insert","at":"0000000D","position":"after","html":"<footnote>a</footnote>"}]`, "invalid_operation", "ops[0].html<footnote>", ""},
		{"note paragraph", `[{"op":"text.insert","at":"0000000E","position":"after","html":"<footnote>a</footnote>"}]`, "invalid_operation", "ops[0].html<footnote>", ""},
		{"text box", `[{"op":"text.insert","at":"0000000C","position":"after","html":"<footnote>a</footnote>"}]`, "invalid_operation", "ops[0].html<footnote>", ""},
		{"header.set", `[{"op":"header.set","at":"section:1","html":"<p>h<footnote>a</footnote></p>"}]`, "invalid_operation", "ops[0].html<footnote>", ""},
		{"table.insert cell", `[{"op":"table.insert","at":"0000000A","position":"after","rows":1,"columns":1,"cells":[["c<footnote>a</footnote>"]]}]`, "invalid_operation", "ops[0].cells[0][0]<footnote>", ""},
		{"endnote", `[{"op":"paragraph.insert","at":"0000000A","position":"after","html":"x<endnote>a</endnote>"}]`, "invalid_operation", "ops[0].html<endnote>", ""},
		{"formatted text.insert", `[{"op":"text.insert","at":"0000000A","position":"after","html":"<b>x</b>"}]`, "invalid_operation", "ops[0].html", ""},
		{"link in text.insert", `[{"op":"text.insert","at":"0000000A","position":"after","html":"<a href=\"https://e.com/\">x</a>"}]`, "invalid_operation", "ops[0].html<a>", ""},
		{"paragraph in text.insert", `[{"op":"text.insert","at":"0000000A","position":"after","html":"<p>x</p>"}]`, "invalid_operation", "ops[0].html", ""},
		{"aside in paragraph.insert", `[{"op":"paragraph.insert","at":"0000000A","position":"after","html":"<aside data-notes=\"footnote\"><div data-note-body=\"footnote\" data-note-id=\"1\"><p>x</p></div></aside>"}]`, "invalid_operation", "ops[0].html", "unsupported HTML element <aside>"},
		{"aside in text.insert", `[{"op":"text.insert","at":"0000000A","position":"after","html":"<aside>x</aside>"}]`, "invalid_operation", "ops[0].html", "unsupported HTML element <aside>"},
		{"with and html", `[{"op":"text.insert","at":"0000000A","position":"after","with":"x","html":"y"}]`, "invalid_operation", "ops[0].html", ""},
		{"neither", `[{"op":"text.insert","at":"0000000A","position":"after"}]`, "invalid_operation", "ops[0].with", ""},
		{"atomic", `[{"op":"text.insert","at":"0000000A","position":"after","html":"<footnote>a</footnote>"},{"op":"text.replace","at":"0000000A","select":"nowhere","with":"x"}]`, "not_found", "ops[1].select", ""},
	} {
		t.Run(c.name, func(t *testing.T) {
			path := laws.Private(t, localizedNotes(t))
			before, err := os.ReadFile(path) //nolint:gosec // G304: the test's own copy
			if err != nil {
				t.Fatal(err)
			}
			r, err := runText(path, opsText(t, path, "track", c.ops), Options{View: viewOpt})
			if err != nil {
				t.Fatal(err)
			}
			if r.Outcome != Rejected || r.Diagnostic.Code != c.code || r.Diagnostic.Path != c.path {
				t.Errorf("%s %+v, want %s at %s", r.Outcome, r.Diagnostic, c.code, c.path)
			} else if !strings.Contains(r.Diagnostic.Message, c.msg) {
				t.Errorf("message %q, want %q in it", r.Diagnostic.Message, c.msg)
			}
			after, err := os.ReadFile(path) //nolint:gosec // G304: the test's own copy
			if err != nil {
				t.Fatal(err)
			}
			if !bytes.Equal(before, after) {
				t.Error("a refused plan changed the file")
			}
		})
	}
}

// TestFootnoteSequencing: two notes added in one plan give the package
// that adding them in two plans gives, part for part; read shows them in
// order.
func TestFootnoteSequencing(t *testing.T) {
	a := `{"op":"text.insert","at":"0000000A","select":"Alpha","position":"after","html":"<footnote>First.</footnote>"}`
	b := `{"op":"text.insert","at":"0000000A","select":"beta","position":"after","html":"<footnote>Second.</footnote>"}`
	for _, src := range map[string]string{"new part": writeDocx(t, noteBody), "existing part": localizedNotes(t)} {
		one, two := laws.Private(t, src), laws.Private(t, src)
		if r := commit(t, one, opsText(t, one, "direct", "["+a+","+b+"]")); r.Outcome != Committed {
			t.Fatalf("%s %+v", r.Outcome, r.Diagnostic)
		}
		for _, op := range []string{a, b} {
			if r := commit(t, two, opsText(t, two, "direct", "["+op+"]")); r.Outcome != Committed {
				t.Fatalf("%s %+v", r.Outcome, r.Diagnostic)
			}
		}
		p1, err := laws.Parts(one)
		if err != nil {
			t.Fatal(err)
		}
		p2, err := laws.Parts(two)
		if err != nil {
			t.Fatal(err)
		}
		for n, b := range p1 {
			if !bytes.Equal(b, p2[n]) {
				t.Errorf("%s differs:\n%s\n%s", n, b, p2[n])
			}
		}
		if len(p1) != len(p2) {
			t.Errorf("%d parts and %d", len(p1), len(p2))
		}
		m := readMarkup(t, one)
		if i, j := strings.Index(m, "First."), strings.Index(m, "Second."); i < 0 || j < i {
			t.Errorf("read does not show both notes in order:\n%s", m)
		}
	}
}

// footnoteModeSuite is the change-mode law of a plan that adds a note.
func footnoteModeSuite(name, ops string) *laws.ModeSuite {
	s := spanSuite(name, ops, laws.AcceptAuthored)
	s.AcceptAuthored = acceptAuthoredJoined
	return s
}

// TestFootnoteModeLaws runs the change-mode law (direct is track with
// its authored revisions accepted; rejecting every revision of the
// tracked output reads as rejecting every revision of the input) for a
// note added by each operation, on the fixtures and the law inputs.
func TestFootnoteModeLaws(t *testing.T) {
	ins := append([]string{writeDocx(t, noteBody), localizedNotes(t)}, lawInputs(t)...)
	eachInput(t, ins, func(t *testing.T, in string, _ int) {
		in = storedIDs(t, in)
		ids := bodyParagraphIDs(t, in)
		if len(ids) == 0 {
			return
		}
		pid := ids[0]
		plans := map[string]string{
			"text.insert":      `[{"op":"text.insert","at":"` + pid + `","position":"after","html":" see<footnote>Law <i>note</i>.</footnote>"}]`,
			"paragraph.insert": `[{"op":"paragraph.insert","at":"` + pid + `","position":"after","html":"New<footnote>Law note.</footnote> paragraph"}]`,
		}
		if m, ok := paragraphMarkup(t, in, []string{pid})[pid]; ok && !strings.Contains(m, "<ins") && !strings.Contains(m, "<del") {
			var refs []string
			for _, r := range contentRef.FindAllStringSubmatch(m, -1) {
				refs = append(refs, r[1])
			}
			plans["paragraph.replace"] = replaceOp(pid, "Replaced<footnote>Law note.</footnote>", refs...)
		}
		for name, ops := range plans {
			footnoteModeSuite(name+" footnote", ops).Check(t, in)
		}
	})
}

// TestFootnoteReadMarkupNoNewNote: read's markup of a paragraph with a
// note, sent back by paragraph.replace, keeps the note (its <sup
// data-note> is the placeholder) and adds none: the footnotes part is
// not written.
func TestFootnoteReadMarkupNoNewNote(t *testing.T) {
	path := laws.Private(t, localizedNotes(t))
	m := paragraphMarkup(t, path, []string{"0000000B"})["0000000B"]
	if !strings.Contains(m, `data-note="footnote"`) {
		t.Fatalf("no note in %s", m)
	}
	r := commit(t, path, opsText(t, path, "direct", replaceOp("0000000B", m)))
	if r.Outcome != Committed {
		t.Fatalf("%s %+v", r.Outcome, r.Diagnostic)
	}
	for _, p := range r.Parts {
		if strings.Contains(p, "footnotes") {
			t.Errorf("the footnotes part was written: %v", r.Parts)
		}
	}
	if got := strings.Count(mainXML(t, path), "<w:footnoteReference "); got != 1 {
		t.Errorf("%d references, want 1", got)
	}
}

// authoredStory reports whether the law author may have revised doc: a
// unit part (the main document, a header or footer) or a notes part,
// where a plan's new footnote is the author's insertion.
func authoredStory(doc *tree.Document) bool {
	r := doc.Root()
	return docxedit.Units().HasUnits(doc) || r != nil && model.IsW(r, "footnotes")
}
