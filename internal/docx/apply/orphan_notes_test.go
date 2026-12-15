package apply

import (
	"bytes"
	"errors"
	"os"
	"path/filepath"
	"regexp"
	"slices"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/docx/ops"
	"github.com/jhnoel/documentdriver/internal/ooxml/ctypes"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/opc"
)

// referencedNotesDoc writes a package with settings naming the note
// separators and, when withNotes is set, footnotes and endnotes parts.
// With notes, paragraph 0000000A references footnote 3 and endnote 3,
// paragraphs 0000000B and 0000000C both reference footnote 4, the first
// row of table 1 (paragraph 00000011) references footnote 6, and
// paragraph 0000000D and the header both reference footnote 7, and
// footnote 5 and endnote 5 are the input's own orphans: no reference
// names them. Each note's paragraph id is 000000 followed by 2 and the
// note id for footnotes, 3 and the note id for endnotes (footnote 3 is
// 00000023). Without notes the paragraphs hold no reference.
func referencedNotesDoc(t *testing.T, withNotes bool) string {
	t.Helper()
	const ns = ` xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"` +
		` xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"` +
		` xmlns:w14="http://schemas.microsoft.com/office/word/2010/wordml"` +
		` xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006" mc:Ignorable="w14"`
	const decl = `<?xml version="1.0" encoding="UTF-8" standalone="yes"?>` + "\n"
	over := func(part, ct string) string { return `<Override PartName="` + part + `" ContentType="` + ct + `"/>` }
	rel := func(id, typ, target string) string {
		return `<Relationship Id="` + id + `" Type="` + typ + `" Target="` + target + `"/>`
	}
	ref := func(kind, id string) string {
		if !withNotes {
			return ""
		}
		return `<w:r><w:rPr><w:vertAlign w:val="superscript"/></w:rPr><w:` + kind + `Reference w:id="` + id + `"/></w:r>`
	}
	para := func(id, text, refs string) string {
		return `<w:p w14:paraId="` + id + `"><w:r><w:t>` + text + `</w:t></w:r>` + refs + `</w:p>`
	}
	note := func(kind, id, pid, text string) string {
		return `<w:` + kind + ` w:id="` + id + `"><w:p w14:paraId="` + pid + `"><w:r><w:rPr><w:vertAlign w:val="superscript"/></w:rPr><w:` + kind + `Ref/></w:r>` +
			`<w:r><w:t xml:space="preserve"> ` + text + `</w:t></w:r></w:p></w:` + kind + `>`
	}
	seps := func(kind string) string {
		return `<w:` + kind + ` w:type="separator" w:id="-1"><w:p><w:r><w:separator/></w:r></w:p></w:` + kind + `>` +
			`<w:` + kind + ` w:type="continuationSeparator" w:id="0"><w:p><w:r><w:continuationSeparator/></w:r></w:p></w:` + kind + `>`
	}
	types := over("/word/document.xml", ctypes.CTWordprocessingmlDocumentMain) + over("/word/settings.xml", ctypes.CTWordprocessingmlSettings)
	rels := rel("rId1", ctypes.RelSettings, "settings.xml")
	settings := ""
	if withNotes {
		types += over("/word/footnotes.xml", ctypes.CTWordprocessingmlFootnotes) + over("/word/endnotes.xml", ctypes.CTWordprocessingmlEndnotes)
		types += over("/word/header1.xml", ctypes.CTWordprocessingmlHeader)
		rels += rel("rId2", ctypes.RelFootnotes, "footnotes.xml") + rel("rId3", ctypes.RelEndnotes, "endnotes.xml") +
			rel("rId4", ctypes.RelHeader, "header1.xml")
		settings = `<w:footnotePr><w:footnote w:id="-1"/><w:footnote w:id="0"/></w:footnotePr><w:endnotePr><w:endnote w:id="-1"/><w:endnote w:id="0"/></w:endnotePr>`
	}
	cell := func(p string) string { return `<w:tc><w:tcPr><w:tcW w:w="100" w:type="dxa"/></w:tcPr>` + p + `</w:tc>` }
	body := para("0000000A", "Alpha", ref("footnote", "3")+ref("endnote", "3")) +
		para("0000000B", "Beta", ref("footnote", "4")) +
		para("0000000C", "Gamma", ref("footnote", "4")) +
		`<w:tbl><w:tblPr/><w:tblGrid><w:gridCol w:w="100"/></w:tblGrid>` +
		`<w:tr>` + cell(para("00000011", "Cell", ref("footnote", "6"))) + `</w:tr>` +
		`<w:tr>` + cell(para("00000012", "Plain", "")) + `</w:tr></w:tbl>` +
		para("0000000D", "Delta", ref("footnote", "7")) +
		para("0000000E", "End", "")
	sect := `<w:sectPr/>`
	if withNotes {
		sect = `<w:sectPr><w:headerReference w:type="default" r:id="rId4"/></w:sectPr>`
	}
	members := []opc.ZipMember{
		{Name: "[Content_Types].xml", Body: decl + `<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">` +
			`<Default Extension="rels" ContentType="` + ctypes.CTPackageRelationships + `"/><Default Extension="xml" ContentType="application/xml"/>` +
			types + `</Types>`},
		{Name: "_rels/.rels", Body: decl + `<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">` +
			rel("rId1", ctypes.RelOfficeDocument, "word/document.xml") + `</Relationships>`},
		{Name: "word/_rels/document.xml.rels", Body: decl + `<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">` +
			rels + `</Relationships>`},
		{Name: "word/document.xml", Body: decl + `<w:document` + ns + `><w:body>` + body + sect + `</w:body></w:document>`},
		{Name: "word/settings.xml", Body: decl + `<w:settings` + ns + `>` + settings + `</w:settings>`},
	}
	if withNotes {
		members = append(members,
			opc.ZipMember{Name: "word/footnotes.xml", Body: decl + `<w:footnotes` + ns + `>` + seps("footnote") +
				note("footnote", "3", "00000023", "Three.") + note("footnote", "4", "00000024", "Four.") +
				note("footnote", "5", "00000025", "Five, an orphan.") + note("footnote", "6", "00000026", "Six.") +
				note("footnote", "7", "00000027", "Seven.") + `</w:footnotes>`},
			opc.ZipMember{Name: "word/endnotes.xml", Body: decl + `<w:endnotes` + ns + `>` + seps("endnote") +
				note("endnote", "3", "00000033", "Three.") + note("endnote", "5", "00000035", "Five, an orphan.") + `</w:endnotes>`},
			opc.ZipMember{Name: "word/header1.xml", Body: decl + `<w:hdr` + ns + `>` + para("00000040", "Head", ref("footnote", "7")) + `</w:hdr>`})
	}
	b, err := opc.BuildZip(members...)
	if err != nil {
		t.Fatal(err)
	}
	path := filepath.Join(t.TempDir(), "notes.docx")
	if err := os.WriteFile(path, b, 0o600); err != nil {
		t.Fatal(err)
	}
	return path
}

// noteIDs matches a note element's id in a notes part.
var noteIDs = regexp.MustCompile(`<w:(?:foot|end)note (?:w:type="[^"]*" )?w:id="(-?\d+)"`)

// notesIn returns the ids of the notes in part name of the package at
// path, in part order, joined by spaces.
func notesIn(t *testing.T, path, name string) string {
	t.Helper()
	var ids []string
	for _, m := range noteIDs.FindAllStringSubmatch(partXML(t, path, name), -1) {
		ids = append(ids, m[1])
	}
	return strings.Join(ids, " ")
}

// TestNoteReferenceRemoved: a note whose last reference the plan removed
// goes with it, its paragraphs listed in deleted (docs/contract.md §4:
// a note no reference names is not left behind). A tracked deletion of
// the reference keeps the note (the deleted reference still names it)
// until the deletion is accepted. A note another reference still names
// stays (in the body, or in a header, though Word writes none there), and so do the notes the input already left unreferenced
// (footnote 5 and endnote 5, §10), byte for byte.
//
// Ruling B36 (2026-12-15) rows: tracked, the deletion of the only
// reference is the whole record (the notes parts are byte-identical, the
// reference inside w:del); accepted, the note goes and is listed;
// rejected, the input comes back; and accepting the input's own tracked
// deletion of the reference (a document a tracked plan left) removes the
// note and lists it.
func TestNoteReferenceRemoved(t *testing.T) {
	const allFoot, allEnd = "-1 0 3 4 5 6 7", "-1 0 3 5"
	paras := func(ids ...string) []ops.ParagraphAddress {
		out := make([]ops.ParagraphAddress, len(ids))
		for i, id := range ids {
			out[i] = ops.ParagraphAddress(id)
		}
		return out
	}
	for _, c := range []struct {
		name, mode     string
		specs          []ops.Spec
		foot, end      string
		deletedNotes   []string
		notesUntouched bool
		// pre is a tracked plan committed first: its output is the input.
		pre []ops.Spec
		// refDeleted: the output's main document holds the paragraph's
		// references inside w:del.
		refDeleted bool
		// sameInput: the plan writes nothing.
		sameInput bool
	}{
		{"paragraph.delete", "direct", []ops.Spec{&ops.DeleteParagraphs{At: paras("0000000A")}},
			"-1 0 4 5 6 7", "-1 0 5", []string{"00000023", "00000033"}, false, nil, false, false},
		{"paragraph.delete tracked", "track", []ops.Spec{&ops.DeleteParagraphs{At: paras("0000000A")}},
			allFoot, allEnd, nil, true, nil, true, false},
		{"paragraph.delete tracked, accepted", "track", []ops.Spec{&ops.DeleteParagraphs{At: paras("0000000A")}, settle("all", "accept")},
			"-1 0 4 5 6 7", "-1 0 5", []string{"00000023", "00000033"}, false, nil, false, false},
		{"paragraph.delete tracked, rejected", "track", []ops.Spec{&ops.DeleteParagraphs{At: paras("0000000A")}, settle("all", "reject")},
			// The input's bytes come back (sameInput) only with 4672a17
			// (wt/docx-accept-residue): before it, reject leaves the
			// paragraph mark's emptied <w:pPr><w:rPr/></w:pPr>. Set
			// sameInput when the branches meet.
			allFoot, allEnd, nil, true, nil, false, false},
		{"the input's own tracked deletion, accepted", "direct", []ops.Spec{settle("all", "accept")},
			"-1 0 4 5 6 7", "-1 0 5", []string{"00000023", "00000033"}, false, []ops.Spec{&ops.DeleteParagraphs{At: paras("0000000A")}}, false, false},
		{"the input's own tracked deletion, rejected", "direct", []ops.Spec{settle("all", "reject")},
			allFoot, allEnd, nil, true, []ops.Spec{&ops.DeleteParagraphs{At: paras("0000000A")}}, false, false},
		{"one of two references", "direct", []ops.Spec{&ops.DeleteParagraphs{At: paras("0000000B")}},
			allFoot, allEnd, nil, true, nil, false, false},
		{"both references", "direct", []ops.Spec{&ops.DeleteParagraphs{At: paras("0000000B", "0000000C")}},
			"-1 0 3 5 6 7", allEnd, []string{"00000024"}, false, nil, false, false},
		{"a reference left in the header", "direct", []ops.Spec{&ops.DeleteParagraphs{At: paras("0000000D")}},
			allFoot, allEnd, nil, true, nil, false, false},
		{"no reference", "direct", []ops.Spec{&ops.DeleteParagraphs{At: paras("0000000E")}},
			allFoot, allEnd, nil, true, nil, false, false},
		{"paragraph.replace deleting the references", "direct", []ops.Spec{&ops.ReplaceParagraph{At: "0000000A", HTML: "Alpha", Delete: []string{"0000000A/opaque:1", "0000000A/opaque:2"}}},
			"-1 0 4 5 6 7", "-1 0 5", []string{"00000023", "00000033"}, false, nil, false, false},
		{"row.delete", "direct", []ops.Spec{&ops.DeleteRows{At: "table:1/row:1", Count: 1}},
			"-1 0 3 4 5 7", allEnd, []string{"00000026"}, false, nil, false, false},
		{"row.delete tracked", "track", []ops.Spec{&ops.DeleteRows{At: "table:1/row:1", Count: 1}},
			allFoot, allEnd, nil, true, nil, false, false},
		{"table.delete", "direct", []ops.Spec{&ops.DeleteTable{At: "table:1"}},
			"-1 0 3 4 5 7", allEnd, []string{"00000026"}, false, nil, false, false},
	} {
		t.Run(c.name, func(t *testing.T) {
			src := referencedNotesDoc(t, true)
			if c.pre != nil {
				if r := commit(t, src, planOf(t, src, "track", c.pre...)); r.Outcome != Committed {
					t.Fatalf("first plan: %s %+v", r.Outcome, r.Diagnostic)
				}
			}
			path := filepath.Join(t.TempDir(), "out.docx")
			b, err := os.ReadFile(src) //nolint:gosec // G304: the test's own copy
			if err != nil {
				t.Fatal(err)
			}
			if err := os.WriteFile(path, b, 0o600); err != nil {
				t.Fatal(err)
			}
			r := commit(t, path, planOf(t, path, c.mode, c.specs...))
			if r.Outcome != Committed {
				t.Fatalf("%s %+v", r.Outcome, r.Diagnostic)
			}
			if got := notesIn(t, path, "word/footnotes.xml"); got != c.foot {
				t.Errorf("footnotes %q, want %q", got, c.foot)
			}
			if got := notesIn(t, path, "word/endnotes.xml"); got != c.end {
				t.Errorf("endnotes %q, want %q", got, c.end)
			}
			for _, id := range c.deletedNotes {
				if !slices.Contains(r.Deleted, id) {
					t.Errorf("deleted %v lacks note paragraph %s", r.Deleted, id)
				}
			}
			for _, part := range []string{"word/footnotes.xml", "word/endnotes.xml", "word/settings.xml"} {
				if c.notesUntouched && !bytes.Equal([]byte(partXML(t, src, part)), []byte(partXML(t, path, part))) {
					t.Errorf("%s changed", part)
				}
			}
			if c.refDeleted {
				for _, kind := range []string{"footnote", "endnote"} {
					if n := referencesInDel(t, path, kind); n != 1 {
						t.Errorf("%d %s references inside w:del, want 1", n, kind)
					}
				}
			}
			if c.sameInput {
				if len(r.Parts) != 0 {
					t.Errorf("parts %v, want none", r.Parts)
				}
				if after, err := os.ReadFile(path); err != nil || !bytes.Equal(after, b) { //nolint:gosec // G304: the test's own copy
					t.Errorf("the output is not the input (%v):\n%s\n%s", err, partXML(t, src, "word/document.xml"), partXML(t, path, "word/document.xml"))
				}
			}
			for _, kind := range []string{"footnote", "endnote"} {
				name := "word/" + kind + "s.xml"
				if x, y := notesByID(t, src, name, kind)["5"], notesByID(t, path, name, kind)["5"]; x == "" || x != y {
					t.Errorf("the input's orphan %s 5 changed:\n%s\n%s", kind, x, y)
				}
			}
			for _, h := range r.Hazards {
				if h.New {
					t.Errorf("new hazard %+v", h)
				}
			}
			m := readMarkup(t, path)
			for _, w := range []string{"Five, an orphan."} {
				if !strings.Contains(partXML(t, path, "word/footnotes.xml"), w) || !strings.Contains(partXML(t, path, "word/endnotes.xml"), w) {
					t.Errorf("the input's orphan note %q went", w)
				}
			}
			for _, kind := range []string{"footnote", "endnote"} {
				want := c.foot
				if kind == "endnote" {
					want = c.end
				}
				for _, id := range strings.Fields(want) {
					if id == "-1" || id == "0" || id == "5" {
						continue
					}
					if !strings.Contains(m, `<div data-note-body="`+kind+`" data-note-id="`+id+`">`) {
						t.Errorf("read shows no %s %s:\n%s", kind, id, m)
					}
				}
			}
		})
	}
}

// referencesInDel counts the references of kind (footnote, endnote) in
// the main document of the package at path that sit inside a w:del.
func referencesInDel(t *testing.T, path, kind string) int {
	t.Helper()
	doc, err := tree.Parse([]byte(partXML(t, path, "word/document.xml")))
	if err != nil || doc.Root() == nil {
		t.Fatalf("document.xml: %v", err)
	}
	n := 0
	doc.Root().Walk(func(e *tree.Node) bool {
		if model.IsW(e, kind+"Reference") {
			for a := e.Parent(); a != nil; a = a.Parent() {
				if model.IsW(a, "del") {
					n++
					break
				}
			}
		}
		return true
	})
	return n
}

// TestNoteMadeAndDeleted: a plan that writes a note and deletes the
// paragraph holding its reference changes nothing (docs/contract.md
// §4), in both modes: in a document without notes parts or settings
// (the part, relationship and content type it added go), one with
// settings (the w:footnotePr or w:endnotePr it added goes too), and one
// with notes parts of both kinds (the note goes, the part stays as it
// was).
func TestNoteMadeAndDeleted(t *testing.T) {
	for _, k := range noteKinds {
		for _, doc := range []struct {
			name string
			path func(t *testing.T) string
		}{
			{"no settings", func(t *testing.T) string { return writeDocx(t, noteBody) }},
			{"settings", func(t *testing.T) string { return referencedNotesDoc(t, false) }},
			{"notes parts", func(t *testing.T) string { return referencedNotesDoc(t, true) }},
		} {
			for _, mode := range []string{"track", "direct"} {
				t.Run(k.name+"/"+doc.name+"/"+mode, func(t *testing.T) {
					path := doc.path(t)
					before, err := os.ReadFile(path) //nolint:gosec // G304: the test's own copy
					if err != nil {
						t.Fatal(err)
					}
					r := commit(t, path, planOf(t, path, mode,
						&ops.InsertParagraph{At: "0000000A", Position: "after", HTML: ops.ParagraphContent{Items: []string{k.tag("New<footnote>Note.</footnote>")}}, Alias: new("n")},
						&ops.DeleteParagraphs{At: []ops.ParagraphAddress{"$n"}}))
					if r.Outcome != Committed {
						t.Fatalf("%s %+v", r.Outcome, r.Diagnostic)
					}
					if len(r.Parts) != 0 || len(r.Changed) != 0 || len(r.Deleted) != 0 {
						t.Errorf("not a no-op: parts %v changed %v deleted %v", r.Parts, r.Changed, r.Deleted)
					}
					after, err := os.ReadFile(path) //nolint:gosec // G304: the test's own copy
					if err != nil {
						t.Fatal(err)
					}
					if !bytes.Equal(before, after) {
						t.Error("the file was written")
					}
				})
			}
		}
	}
}

// notesKept checks the notes parts of dst against src's: each note of
// src is in dst byte for byte, but those whose every reference src held
// in the owned paragraphs (by stored paragraph id) and dst no longer
// holds, which are gone. The notes parts are word/footnotes.xml and
// word/endnotes.xml.
func notesKept(t *testing.T, src, dst string, owned map[string]bool) error {
	t.Helper()
	b, err := os.ReadFile(src) //nolint:gosec // G304: the test's own copy
	if err != nil {
		return err
	}
	d, err := model.OpenDocument(b)
	if err != nil {
		return err
	}
	inOwned := map[string]bool{}
	ids := d.ParaIDs().IDs
	for _, p := range d.XML.AllParagraphs() {
		if id, ok := ids[p]; !ok || !owned[id.ID] {
			continue
		}
		p.Walk(func(n *tree.Node) bool {
			for _, kind := range []string{"footnote", "endnote"} {
				if model.IsW(n, kind+"Reference") {
					inOwned[kind+":"+model.AttrOr(n, "id")] = true
				}
			}
			return true
		})
	}
	after := notesOf(t, dst)
	var errs []error
	for _, kind := range []string{"footnote", "endnote"} {
		name := "word/" + kind + "s.xml"
		before, now := notesByID(t, src, name, kind), notesByID(t, dst, name, kind)
		for id, x := range before {
			key := kind + ":" + id
			y, ok := now[id]
			switch {
			case !ok && !(inOwned[key] && !after.refs[kind][id]):
				errs = append(errs, errors.New(key+" went, though settling did not remove its reference"))
			case ok && x != y:
				errs = append(errs, errors.New(key+" changed"))
			}
		}
		if len(now) > len(before) {
			errs = append(errs, errors.New(name+" gained a note"))
		}
		if len(before) == 0 && partXML(t, src, name) != partXML(t, dst, name) {
			errs = append(errs, errors.New(name+" changed"))
		}
	}
	return errors.Join(errs...)
}

// notesByID returns the bytes of each note element (of kind) of part
// name of the package at path, by id.
func notesByID(t *testing.T, path, name, kind string) map[string]string {
	t.Helper()
	out := map[string]string{}
	x := partXML(t, path, name)
	if x == "" {
		return out
	}
	doc, err := tree.Parse([]byte(x))
	if err != nil || doc.Root() == nil {
		return out
	}
	for e := range doc.Root().ElementsSeq() {
		if model.IsW(e, kind) {
			out[model.AttrOr(e, "id")] = string(e.Bytes())
		}
	}
	return out
}
