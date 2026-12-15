package apply

import (
	"bytes"
	"maps"
	"os"
	"path/filepath"
	"regexp"
	"slices"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/corpustest"
	"github.com/jhnoel/documentdriver/internal/docx/create"
	docxedit "github.com/jhnoel/documentdriver/internal/docx/edit"
	"github.com/jhnoel/documentdriver/internal/docx/math"
	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/docx/read"
	"github.com/jhnoel/documentdriver/internal/laws"
	"github.com/jhnoel/documentdriver/internal/ooxml/ctypes"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/opc"
)

// noteBody is the body paragraph the note tests write a note into.
const noteBody = `<w:p w14:paraId="0000000A"><w:r><w:t>Alpha beta</w:t></w:r></w:p>`

// noteKind is a kind of note the tests write, with its names: its
// element (and HTML tag), part, content type and relationship, and the
// German ids of its styles in localizedNotes.
type noteKind struct {
	name, part, ct, rel string
	textStyle, refStyle string
	// para is the paragraph id of localizedNotes' note 3 of the kind.
	para string
}

// noteKinds are footnotes and endnotes: every note test runs on both.
var noteKinds = []noteKind{
	{"footnote", "word/footnotes.xml", ctypes.CTWordprocessingmlFootnotes, ctypes.RelFootnotes, "Funotentext", "Funotenzeichen", "0000000E"},
	{"endnote", "word/endnotes.xml", ctypes.CTWordprocessingmlEndnotes, ctypes.RelEndnotes, "Endnotentext", "Endnotenzeichen", "00000010"},
}

// tag returns s with every <footnote> element of it written as the
// kind's (<endnote> for endnotes).
func (k noteKind) tag(s string) string {
	return strings.ReplaceAll(strings.ReplaceAll(s, "<footnote>", "<"+k.name+">"), "</footnote>", "</"+k.name+">")
}

// noteOps are the three operations that write a new note of the kind,
// each adding the note "Note one." to paragraph 0000000A
// (paragraph.insert into the paragraph it adds).
func (k noteKind) noteOps() map[string]string {
	return map[string]string{
		"text.insert":       k.tag(`[{"op":"text.insert","at":"0000000A","select":"Alpha","position":"after","html":"<footnote>Note <i>one</i>.</footnote>"}]`),
		"paragraph.insert":  k.tag(`[{"op":"paragraph.insert","at":"0000000A","position":"after","html":"<p>New<footnote>Note <i>one</i>.</footnote> para</p>"}]`),
		"paragraph.replace": k.tag(`[{"op":"paragraph.replace","at":"0000000A","html":"Alpha<footnote>Note <i>one</i>.</footnote> beta"}]`),
	}
}

// notePara matches a note's paragraph of the kind in read's markup,
// with its id.
func (k noteKind) notePara() *regexp.Regexp {
	return regexp.MustCompile(`<div data-note-body="` + k.name + `" data-note-id="(\d+)"><p id="([0-9A-F]{8})"[^>]*>(.*?)</p></div>`)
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

// TestNoteNewPart: each operation that takes a <footnote> or an
// <endnote>, in both modes, on a document without that notes part, adds
// the part (content type, relationship, the separators Word writes as
// ids -1 and 0, the settings' note properties naming them) and note 1,
// its reference a superscript run (the document has no note reference
// style) inside the author's insertion when tracked. read shows the note
// as it shows existing ones, and its paragraph is addressable by the id
// read shows.
func TestNoteNewPart(t *testing.T) {
	for _, k := range noteKinds {
		for name, opsJSON := range k.noteOps() {
			for _, mode := range []string{"track", "direct"} {
				t.Run(k.name+"/"+name+"/"+mode, func(t *testing.T) { checkNoteNewPart(t, k, opsJSON, mode) })
			}
		}
	}
}

// checkNoteNewPart is TestNoteNewPart's check of one plan in one mode.
func checkNoteNewPart(t *testing.T, k noteKind, opsJSON, mode string) {
	path := writeDocx(t, noteBody)
	if r := commit(t, path, opsText(t, path, mode, opsJSON)); r.Outcome != Committed {
		t.Fatalf("%s %+v", r.Outcome, r.Diagnostic)
	}
	main, notes := mainXML(t, path), partXML(t, path, k.part)
	for _, w := range []string{`<w:` + k.name + ` w:type="separator" w:id="-1">`, `<w:` + k.name + ` w:type="continuationSeparator" w:id="0">`, `<w:` + k.name + ` w:id="1">`, `<w:` + k.name + `Ref/>`} {
		if !strings.Contains(notes, w) {
			t.Errorf("no %s in the %ss part\n%s", w, k.name, notes)
		}
	}
	if !strings.Contains(main, `<w:r><w:rPr><w:vertAlign w:val="superscript"/></w:rPr><w:`+k.name+`Reference w:id="1"/></w:r>`) {
		t.Errorf("no superscript reference to note 1 in\n%s", main)
	}
	if got := insideIns(main, "<w:"+k.name+"Reference"); got != (mode == "track") {
		t.Errorf("reference inside w:ins: %v in %s mode\n%s", got, mode, main)
	}
	if got := insideIns(notes, `Note </w:t>`); got != (mode == "track") {
		t.Errorf("note text inside w:ins: %v in %s mode\n%s", got, mode, notes)
	}
	if ct := partXML(t, path, "[Content_Types].xml"); !strings.Contains(ct, `<Override PartName="/`+k.part+`" ContentType="`+k.ct+`"/>`) {
		t.Errorf("no %ss content type in\n%s", k.name, ct)
	}
	if rels := partXML(t, path, "word/_rels/document.xml.rels"); !strings.Contains(rels, `Type="`+k.rel+`" Target="`+k.name+`s.xml"`) {
		t.Errorf("no %ss relationship in\n%s", k.name, rels)
	}
	if s := partXML(t, path, "word/settings.xml"); s != "" && !strings.Contains(s, `<w:`+k.name+`Pr><w:`+k.name+` w:id="-1"/><w:`+k.name+` w:id="0"/></w:`+k.name+`Pr>`) {
		t.Errorf("settings name no separators:\n%s", s)
	}
	m := readMarkup(t, path)
	if !strings.Contains(m, `<sup data-note="`+k.name+`" data-note-id="1"`) {
		t.Errorf("read shows no reference to note 1:\n%s", m)
	}
	sub := k.notePara().FindStringSubmatch(m)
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
}

// localizedNotes is a package with styles, settings, a header, a text
// box, a footnotes part holding footnote 3 (paragraph 0000000E) and an
// endnotes part holding endnote 3 (paragraph 00000010): the note styles
// have Word's German ids (found by their English names), and paragraph
// 0000000B references both notes 3.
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
			over("/word/endnotes.xml", ctypes.CTWordprocessingmlEndnotes) +
			over("/word/header1.xml", ctypes.CTWordprocessingmlHeader) + `</Types>`},
		opc.ZipMember{Name: "_rels/.rels", Body: decl + `<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">` +
			rel("rId1", ctypes.RelOfficeDocument, "word/document.xml") + `</Relationships>`},
		opc.ZipMember{Name: "word/_rels/document.xml.rels", Body: decl + `<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">` +
			rel("rId1", ctypes.RelStyles, "styles.xml") + rel("rId2", ctypes.RelSettings, "settings.xml") +
			rel("rId3", ctypes.RelFootnotes, "footnotes.xml") + rel("rId4", ctypes.RelHeader, "header1.xml") +
			rel("rId5", ctypes.RelEndnotes, "endnotes.xml") + `</Relationships>`},
		opc.ZipMember{Name: "word/document.xml", Body: decl + `<w:document` + ns + `><w:body>` + noteBody +
			`<w:p w14:paraId="0000000B"><w:r><w:t>Gamma</w:t></w:r><w:r><w:rPr><w:rStyle w:val="Funotenzeichen"/></w:rPr><w:footnoteReference w:id="3"/></w:r>` +
			`<w:r><w:rPr><w:rStyle w:val="Endnotenzeichen"/></w:rPr><w:endnoteReference w:id="3"/></w:r></w:p>` +
			`<w:p w14:paraId="0000000F"><w:r><w:pict><v:shape style="width:100pt;height:50pt"><v:textbox><w:txbxContent>` +
			`<w:p w14:paraId="0000000C"><w:r><w:t>Boxed text</w:t></w:r></w:p></w:txbxContent></v:textbox></v:shape></w:pict></w:r></w:p>` +
			`<w:sectPr><w:headerReference w:type="default" r:id="rId4"/></w:sectPr></w:body></w:document>`},
		opc.ZipMember{Name: "word/styles.xml", Body: decl + `<w:styles` + ns + `>` +
			`<w:style w:type="paragraph" w:default="1" w:styleId="Standard"><w:name w:val="Normal"/></w:style>` +
			`<w:style w:type="paragraph" w:styleId="Funotentext"><w:name w:val="footnote text"/><w:basedOn w:val="Standard"/></w:style>` +
			`<w:style w:type="character" w:styleId="Funotenzeichen"><w:name w:val="footnote reference"/><w:rPr><w:vertAlign w:val="superscript"/></w:rPr></w:style>` +
			`<w:style w:type="paragraph" w:styleId="Endnotentext"><w:name w:val="endnote text"/><w:basedOn w:val="Standard"/></w:style>` +
			`<w:style w:type="character" w:styleId="Endnotenzeichen"><w:name w:val="endnote reference"/><w:rPr><w:vertAlign w:val="superscript"/></w:rPr></w:style>` +
			`</w:styles>`},
		opc.ZipMember{Name: "word/settings.xml", Body: decl + `<w:settings` + ns + `><w:footnotePr><w:footnote w:id="-1"/><w:footnote w:id="0"/></w:footnotePr>` +
			`<w:endnotePr><w:endnote w:id="-1"/><w:endnote w:id="0"/></w:endnotePr></w:settings>`},
		opc.ZipMember{Name: "word/footnotes.xml", Body: decl + `<w:footnotes` + ns + `>` +
			`<w:footnote w:type="separator" w:id="-1"><w:p><w:r><w:separator/></w:r></w:p></w:footnote>` +
			`<w:footnote w:type="continuationSeparator" w:id="0"><w:p><w:r><w:continuationSeparator/></w:r></w:p></w:footnote>` +
			`<w:footnote w:id="3"><w:p w14:paraId="0000000E"><w:pPr><w:pStyle w:val="Funotentext"/></w:pPr><w:r><w:rPr><w:rStyle w:val="Funotenzeichen"/></w:rPr><w:footnoteRef/></w:r>` +
			`<w:r><w:t xml:space="preserve"> Old note.</w:t></w:r></w:p></w:footnote></w:footnotes>`},
		opc.ZipMember{Name: "word/endnotes.xml", Body: decl + `<w:endnotes` + ns + `>` +
			`<w:endnote w:type="separator" w:id="-1"><w:p><w:r><w:separator/></w:r></w:p></w:endnote>` +
			`<w:endnote w:type="continuationSeparator" w:id="0"><w:p><w:r><w:continuationSeparator/></w:r></w:p></w:endnote>` +
			`<w:endnote w:id="3"><w:p w14:paraId="00000010"><w:pPr><w:pStyle w:val="Endnotentext"/></w:pPr><w:r><w:rPr><w:rStyle w:val="Endnotenzeichen"/></w:rPr><w:endnoteRef/></w:r>` +
			`<w:r><w:t xml:space="preserve"> Old endnote.</w:t></w:r></w:p></w:endnote></w:endnotes>`},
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

// TestNoteExistingPart: a note added to a document with notes of its
// kind takes the next id, the document's note styles of the kind (found
// by name), and changes nothing else: no second separator, settings,
// content types and relationships as they were, the other kind's part
// untouched, every other paragraph and note keeping its bytes.
func TestNoteExistingPart(t *testing.T) {
	for _, k := range noteKinds {
		for name, opsJSON := range k.noteOps() {
			t.Run(k.name+"/"+name, func(t *testing.T) { checkNoteExistingPart(t, k, name, opsJSON) })
		}
	}
}

// checkNoteExistingPart is TestNoteExistingPart's check of one plan.
func checkNoteExistingPart(t *testing.T, k noteKind, name, opsJSON string) {
	src := localizedNotes(t)
	path := laws.Private(t, src)
	if r := commit(t, path, opsText(t, path, "direct", opsJSON)); r.Outcome != Committed {
		t.Fatalf("%s %+v", r.Outcome, r.Diagnostic)
	}
	main, notes := mainXML(t, path), partXML(t, path, k.part)
	if !strings.Contains(main, `<w:r><w:rPr><w:rStyle w:val="`+k.refStyle+`"/></w:rPr><w:`+k.name+`Reference w:id="4"/></w:r>`) {
		t.Errorf("no styled reference to note 4 in\n%s", main)
	}
	if !strings.Contains(notes, `<w:`+k.name+` w:id="4"><w:p w14:paraId="`) || !strings.Contains(notes, `<w:pPr><w:pStyle w:val="`+k.textStyle+`"/></w:pPr><w:r><w:rPr><w:rStyle w:val="`+k.refStyle+`"/></w:rPr><w:`+k.name+`Ref/></w:r>`) {
		t.Errorf("note 4 is not in the %s styles:\n%s", k.name, notes)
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
		if n != "/word/document.xml" && n != "/"+k.part && !bytes.Equal(b, after[n]) {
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
	if err := laws.Kept(src, path, "/"+k.part, docxedit.Units(), func(*tree.Node) bool { return false }); err != nil {
		t.Error(err)
	}
	if m := readMarkup(t, path); !strings.Contains(m, " Old note.") || !strings.Contains(m, " Old endnote.") {
		t.Error("read no longer shows the notes 3")
	}
}

// noteRefusal is a plan a note test expects refused, with the noteRefusal's
// code, path and a piece of its message.
type noteRefusal struct {
	name, ops, code, path string
	msg                   string
}

// noteRefusals are the refusals of notes of kind k: a note is refused,
// naming its element, where Word has none (a header, a note of either
// kind, a text box, a header.set or a table.insert cell) and inside a
// note of either kind.
func (k noteKind) noteRefusals() []noteRefusal {
	at := "ops[0].html<" + k.name + ">"
	return []noteRefusal{
		{"nested", k.tag(`[{"op":"text.insert","at":"0000000A","position":"after","html":"<footnote>a<footnote>b</footnote></footnote>"}]`), "invalid_operation", at, "body cannot hold a footnote or an endnote"},
		{"nested paragraph.insert", k.tag(`[{"op":"paragraph.insert","at":"0000000A","position":"after","html":"x<footnote>a<footnote>b</footnote></footnote>"}]`), "invalid_operation", at, "body cannot hold"},
		{"image in a note", k.tag(`[{"op":"paragraph.insert","at":"0000000A","position":"after","html":"x<footnote>a<img src=\"data:image/png;base64,iVBORw0KGgo=\"/></footnote>"}]`), "invalid_operation", "ops[0].html", "body holds no image"},
		{"header paragraph", k.tag(`[{"op":"text.insert","at":"0000000D","position":"after","html":"<footnote>a</footnote>"}]`), "invalid_operation", at, "header"},
		{"footnote paragraph", k.tag(`[{"op":"text.insert","at":"0000000E","position":"after","html":"<footnote>a</footnote>"}]`), "invalid_operation", at, "note"},
		{"endnote paragraph", k.tag(`[{"op":"text.insert","at":"00000010","position":"after","html":"<footnote>a</footnote>"}]`), "invalid_operation", at, "note"},
		{"text box", k.tag(`[{"op":"text.insert","at":"0000000C","position":"after","html":"<footnote>a</footnote>"}]`), "invalid_operation", at, "text box"},
		{"header.set", k.tag(`[{"op":"header.set","at":"section:1","html":"<p>h<footnote>a</footnote></p>"}]`), "invalid_operation", at, ""},
		{"table.insert cell", k.tag(`[{"op":"table.insert","at":"0000000A","position":"after","rows":1,"columns":1,"cells":[["c<footnote>a</footnote>"]]}]`), "invalid_operation", "ops[0].cells[0][0]<" + k.name + ">", ""},
		{"atomic", k.tag(`[{"op":"text.insert","at":"0000000A","position":"after","html":"<footnote>a</footnote>"},{"op":"text.replace","at":"0000000A","select":"nowhere","with":"x"}]`), "not_found", "ops[1].select", ""},
	}
}

// TestNoteRefusals: footnotes and endnotes are refused where Word has
// none and inside a note (noteRefusals); a footnote inside an endnote
// and an endnote inside a footnote are refused at the inner note; and
// text.insert's html takes text, <footnote> and <endnote> only (an
// <aside> is read's form of notes in paragraph.insert, ruling B11, and is
// refused there for its own faults). A refused plan writes nothing.
func TestNoteRefusals(t *testing.T) {
	cases := []noteRefusal{
		{"footnote in an endnote", `[{"op":"text.insert","at":"0000000A","position":"after","html":"<endnote>a<footnote>b</footnote></endnote>"}]`, "invalid_operation", "ops[0].html<footnote>", "an endnote's body cannot hold a footnote"},
		{"endnote in a footnote", `[{"op":"paragraph.insert","at":"0000000A","position":"after","html":"x<footnote>a<endnote>b</endnote></footnote>"}]`, "invalid_operation", "ops[0].html<endnote>", "a footnote's body cannot hold a footnote or an endnote"},
		{"endnote in a footnote, paragraph.replace", `[{"op":"paragraph.replace","at":"0000000A","html":"x<footnote>a<endnote>b</endnote></footnote>"}]`, "invalid_operation", "ops[0].html<endnote>", "a footnote's body cannot hold"},
		{"formatted text.insert", `[{"op":"text.insert","at":"0000000A","position":"after","html":"<b>x</b>"}]`, "invalid_operation", "ops[0].html", ""},
		{"link in text.insert", `[{"op":"text.insert","at":"0000000A","position":"after","html":"<a href=\"https://e.com/\">x</a>"}]`, "invalid_operation", "ops[0].html<a>", ""},
		{"paragraph in text.insert", `[{"op":"text.insert","at":"0000000A","position":"after","html":"<p>x</p>"}]`, "invalid_operation", "ops[0].html", ""},
		{"aside in paragraph.insert", `[{"op":"paragraph.insert","at":"0000000A","position":"after","html":"<aside data-notes=\"footnote\"><div data-note-body=\"footnote\" data-note-id=\"1\"><p>x</p></div></aside>"}]`, "invalid_operation", "ops[0].html<aside>", "its first paragraph must open with its note mark"},
		{"aside in text.insert", `[{"op":"text.insert","at":"0000000A","position":"after","html":"<aside>x</aside>"}]`, "invalid_operation", "ops[0].html", "unsupported HTML element <aside>"},
		{"with and html", `[{"op":"text.insert","at":"0000000A","position":"after","with":"x","html":"y"}]`, "invalid_operation", "ops[0].html", ""},
		{"neither", `[{"op":"text.insert","at":"0000000A","position":"after"}]`, "invalid_operation", "ops[0].with", ""},
	}
	for _, k := range noteKinds {
		for _, c := range k.noteRefusals() {
			c.name = k.name + " " + c.name
			cases = append(cases, c)
		}
	}
	for _, c := range cases {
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

// TestNoteSequencing: two notes added in one plan (two footnotes, two
// endnotes, or one of each) give the package that adding them in two
// plans gives, part for part; read shows them (in order, for one kind:
// read lists footnotes before endnotes).
func TestNoteSequencing(t *testing.T) {
	for _, kinds := range [][2]string{{"footnote", "footnote"}, {"endnote", "endnote"}, {"footnote", "endnote"}, {"endnote", "footnote"}} {
		a := `{"op":"text.insert","at":"0000000A","select":"Alpha","position":"after","html":"<` + kinds[0] + `>First.</` + kinds[0] + `>"}`
		b := `{"op":"text.insert","at":"0000000A","select":"beta","position":"after","html":"<` + kinds[1] + `>Second.</` + kinds[1] + `>"}`
		t.Run(kinds[0]+"+"+kinds[1], func(t *testing.T) { checkNoteSequencing(t, a, b, kinds[0] == kinds[1]) })
	}
}

// checkNoteSequencing is TestNoteSequencing's check of operations a and
// b, on a document without notes and on one with both kinds; ordered
// checks that read shows a's note first.
func checkNoteSequencing(t *testing.T, a, b string, ordered bool) {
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
		if i, j := strings.Index(m, "First."), strings.Index(m, "Second."); i < 0 || j < 0 || ordered && j < i {
			t.Errorf("read does not show both notes in order:\n%s", m)
		}
	}
}

// noteModeSuite is the change-mode law of a plan that adds a note.
func noteModeSuite(name, ops string) *laws.ModeSuite {
	s := spanSuite(name, ops, laws.AcceptAuthored)
	s.AcceptAuthored = acceptAuthoredJoined
	return s
}

// TestNoteModeLaws runs the change-mode law (direct is track with its
// authored revisions accepted; rejecting every revision of the tracked
// output reads as rejecting every revision of the input) for a footnote
// and an endnote added by each operation, on the fixtures and the law
// inputs.
func TestNoteModeLaws(t *testing.T) {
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
		for _, k := range noteKinds {
			for name, ops := range plans {
				noteModeSuite(name+" "+k.name, k.tag(ops)).Check(t, in)
			}
		}
	})
}

// TestNoteReadMarkupNoNewNote: read's markup of a paragraph with a
// footnote and an endnote, sent back by paragraph.replace, keeps the
// notes (each <sup data-note> is a placeholder) and adds none: the notes
// parts are not written.
func TestNoteReadMarkupNoNewNote(t *testing.T) {
	path := laws.Private(t, localizedNotes(t))
	m := paragraphMarkup(t, path, []string{"0000000B"})["0000000B"]
	if !strings.Contains(m, `data-note="footnote"`) || !strings.Contains(m, `data-note="endnote"`) {
		t.Fatalf("no notes in %s", m)
	}
	r := commit(t, path, opsText(t, path, "direct", replaceOp("0000000B", m)))
	if r.Outcome != Committed {
		t.Fatalf("%s %+v", r.Outcome, r.Diagnostic)
	}
	for _, p := range r.Parts {
		if strings.Contains(p, "footnotes") || strings.Contains(p, "endnotes") {
			t.Errorf("a notes part was written: %v", r.Parts)
		}
	}
	for _, k := range noteKinds {
		if got := strings.Count(mainXML(t, path), "<w:"+k.name+"Reference "); got != 1 {
			t.Errorf("%d %s references, want 1", got, k.name)
		}
	}
}

// authoredStory reports whether the law author may have revised doc: a
// unit part (the main document, a header or footer) or a notes part,
// where a plan's new footnote or endnote is the author's insertion.
func authoredStory(doc *tree.Document) bool {
	r := doc.Root()
	return docxedit.Units().HasUnits(doc) || r != nil && (model.IsW(r, "footnotes") || model.IsW(r, "endnotes"))
}

// TestNoteSettings: on a document with a settings part (one create
// made), the first note of a kind adds the settings' note properties
// naming its separators, as Word writes them, after the other kind's
// when that is there, and a second note of the kind adds nothing more.
func TestNoteSettings(t *testing.T) {
	for _, c := range []struct{ in, add, want string }{
		{`<p>Alpha beta</p>`, "endnote", `<w:endnotePr><w:endnote w:id="-1"/><w:endnote w:id="0"/></w:endnotePr>`},
		{`<p>Alpha beta</p>`, "footnote", `<w:footnotePr><w:footnote w:id="-1"/><w:footnote w:id="0"/></w:footnotePr>`},
		{`<p>Alpha beta<footnote>f</footnote></p>`, "endnote", `<w:footnotePr><w:footnote w:id="-1"/><w:footnote w:id="0"/></w:footnotePr><w:endnotePr><w:endnote w:id="-1"/><w:endnote w:id="0"/></w:endnotePr>`},
		{`<p>Alpha beta<endnote>e</endnote></p>`, "footnote", `<w:footnotePr><w:footnote w:id="-1"/><w:footnote w:id="0"/></w:footnotePr><w:endnotePr><w:endnote w:id="-1"/><w:endnote w:id="0"/></w:endnotePr>`},
	} {
		t.Run(c.in+"+"+c.add, func(t *testing.T) {
			out, err := create.Build(c.in)
			if err != nil {
				t.Fatal(err)
			}
			path := filepath.Join(t.TempDir(), "created.docx")
			if err := os.WriteFile(path, out, 0o600); err != nil {
				t.Fatal(err)
			}
			pid := bodyParagraphIDs(t, path)[0]
			op := `{"op":"text.insert","at":"` + pid + `","select":"Alpha","position":"after","html":"<` + c.add + `>New.</` + c.add + `>"}`
			if r := commit(t, path, opsText(t, path, "direct", "["+op+","+op+"]")); r.Outcome != Committed {
				t.Fatalf("%s %+v", r.Outcome, r.Diagnostic)
			}
			s := partXML(t, path, "word/settings.xml")
			if !strings.Contains(s, c.want) || strings.Count(s, "<w:"+c.add+"Pr>") != 1 {
				t.Errorf("settings have no %s once:\n%s", c.want, s)
			}
			if got := strings.Count(partXML(t, path, "word/"+c.add+"s.xml"), `w:type="separator"`); got != 1 {
				t.Errorf("%d separators", got)
			}
		})
	}
}

// noteCorpusOutcome is what TestNoteCorpus found for one document.
type noteCorpusOutcome struct {
	// Tried is set for a document with a body paragraph to insert at.
	Tried bool
	// Committed is set when the note was written and read shows it.
	Committed bool
	// HadPart is set when the document already had a notes part of the
	// kind.
	HadPart bool
	// Refused is the refusal's code, path and the start of its message.
	Refused string
}

// TestNoteCorpus inserts an endnote and a footnote with text.insert
// (tracked) after the first body paragraph's text of every corpus
// document: each plan commits (through the gate) and read shows the new
// note with its text, or is refused with a code and a path. It logs the
// counts and the refusals by reason. Needs DOCX_CORPUS.
func TestNoteCorpus(t *testing.T) {
	dir := os.Getenv("DOCX_CORPUS")
	if dir == "" {
		t.Skip("DOCX_CORPUS is not set")
	}
	paths := scanCorpus(t, "all", dir, func([]byte) bool { return true })
	for _, k := range noteKinds {
		t.Run(k.name, func(t *testing.T) {
			results := corpustest.Run(t, inputFiles(t, paths), func(t *testing.T, f corpustest.File, o *noteCorpusOutcome) {
				ids := bodyParagraphIDs(t, f.Path)
				if len(ids) == 0 {
					return
				}
				o.Tried = true
				path := laws.Private(t, f.Path)
				o.HadPart = partXML(t, path, k.part) != ""
				ops := k.tag(`[{"op":"text.insert","at":"` + ids[0] + `","position":"after","html":"<footnote>Corpus <i>note</i> text.</footnote>"}]`)
				text := opsText(t, path, "track", ops)
				r, err := runText(path, text, Options{View: viewOpt})
				if err != nil {
					t.Fatal(err)
				}
				if r.Outcome == Previewed {
					if r, err = runText(path, text, Options{Commit: r.PreviewKey, Now: "2026-01-01T00:00:00Z", View: viewOpt}); err != nil {
						t.Fatal(err)
					}
				}
				switch {
				case r.Outcome == Rejected && r.Diagnostic != nil && r.Diagnostic.Code != "" && r.Diagnostic.Path != "":
					msg := r.Diagnostic.Message
					o.Refused = r.Diagnostic.Code + " " + r.Diagnostic.Path + " " + msgParaIDs.ReplaceAllString(msg[:min(len(msg), 70)], "P")
				case r.Outcome != Committed:
					t.Fatalf("%s %+v", r.Outcome, r.Diagnostic)
				default:
					// read shows the note's text with the formatting its
					// style gives it (spans), so its tags are dropped.
					m := readMarkup(t, path)
					if !strings.Contains(m, `<sup data-note="`+k.name+`"`) || !strings.Contains(markupTags.ReplaceAllString(m, ""), "Corpus note text.") {
						t.Fatalf("read shows no new %s", k.name)
					}
					o.Committed = true
				}
			})
			tried, committed, had, nrefused := 0, 0, 0, 0
			refused := map[string]int{}
			for _, r := range results {
				if r.Value.Tried {
					tried++
				}
				if r.Value.Committed {
					committed++
					if r.Value.HadPart {
						had++
					}
				}
				if r.Value.Refused != "" {
					refused[r.Value.Refused]++
					nrefused++
				}
			}
			t.Logf("%s: %d files, %d with a body paragraph: %d committed (%d into an existing %ss part), %d refused",
				k.name, len(results), tried, committed, had, k.name, nrefused)
			for _, key := range slices.Sorted(maps.Keys(refused)) {
				t.Logf("  %4d %s", refused[key], key)
			}
			if !corpustest.Sharded() && committed == 0 {
				t.Errorf("no corpus document took a new %s", k.name)
			}
		})
	}
}

// markupTags matches a tag of read's markup.
var markupTags = regexp.MustCompile(`<[^>]*>`)

// msgParaIDs matches a paragraph address in a message.
var msgParaIDs = regexp.MustCompile(`\b[0-9A-F]{8}\b`)
