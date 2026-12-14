package create

import (
	"regexp"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/ooxml/ctypes"
	"github.com/jhnoel/documentdriver/internal/opc"
)

// createdPart is part name of the created document out.
func createdPart(t *testing.T, out []byte, name string) string {
	t.Helper()
	pkg, err := opc.OpenBytes(out, opc.DefaultLimits())
	if err != nil {
		t.Fatal(err)
	}
	pt, err := pkg.Part(name)
	if err != nil {
		t.Fatalf("%s: %v", name, err)
	}
	b, err := pt.Bytes()
	if err != nil {
		t.Fatalf("%s: %v", name, err)
	}
	return string(b)
}

// noteTag returns s with every <footnote> element written as the
// kind's (kind is "footnote" or "endnote").
func noteTag(kind, s string) string {
	return strings.ReplaceAll(strings.ReplaceAll(s, "<footnote>", "<"+kind+">"), "</footnote>", "</"+kind+">")
}

// TestCreateNotes: footnotes (endnotes) in body paragraphs and a table
// cell are notes 1.. in order in a new footnotes (endnotes) part (the
// separators Word writes as ids -1 and 0, the note properties in
// settings naming them), each a reference run and a note in the
// template's note styles of the kind whose content keeps its formatting
// and links; the document passes the created-file gate, read shows each
// note as it shows existing ones, and a document without a note of the
// kind has no part of the kind.
func TestCreateNotes(t *testing.T) {
	for _, c := range []struct{ kind, upper, ct, other string }{
		{"footnote", "Footnote", ctypes.CTWordprocessingmlFootnotes, "endnote"},
		{"endnote", "Endnote", ctypes.CTWordprocessingmlEndnotes, "footnote"},
	} {
		t.Run(c.kind, func(t *testing.T) { checkCreateNotes(t, c.kind, c.upper, c.ct, c.other) })
	}
}

// checkCreateNotes is TestCreateNotes for one kind (upper its style id
// prefix, ct its content type, other the other kind).
func checkCreateNotes(t *testing.T, kind, upper, ct, other string) {
	out := created(t, noteTag(kind, `<p>Claim<footnote>Source, <i>2024</i>, <a href="https://example.com/s">site</a>.</footnote> goes on.</p>`+
		`<table><tr><td>Cell<footnote>Cell note.</footnote></td></tr></table><p>More<footnote>Third.</footnote></p>`))
	notes := createdPart(t, out, "/word/"+kind+"s.xml")
	for _, w := range []string{
		`<w:` + kind + ` w:type="separator" w:id="-1">`, `<w:` + kind + ` w:type="continuationSeparator" w:id="0">`,
		`<w:` + kind + ` w:id="1"><w:p w14:paraId="`, `<w:` + kind + ` w:id="2">`, `<w:` + kind + ` w:id="3">`,
		`<w:pPr><w:pStyle w:val="` + upper + `Text"/></w:pPr><w:r><w:rPr><w:rStyle w:val="` + upper + `Reference"/></w:rPr><w:` + kind + `Ref/></w:r><w:r><w:t xml:space="preserve"> </w:t></w:r>`,
		`<w:rPr><w:i/></w:rPr><w:t>2024</w:t>`, `<w:hyperlink r:id="`,
	} {
		if !strings.Contains(notes, w) {
			t.Errorf("%ss part has no %s:\n%s", kind, w, notes)
		}
	}
	main := createdPart(t, out, "/word/document.xml")
	for i, id := range []string{"1", "2", "3"} {
		if !strings.Contains(main, `<w:r><w:rPr><w:rStyle w:val="`+upper+`Reference"/></w:rPr><w:`+kind+`Reference w:id="`+id+`"/></w:r>`) {
			t.Errorf("no reference %d in\n%s", i+1, main)
		}
	}
	if s := createdPart(t, out, "/word/settings.xml"); !strings.Contains(s, `<w:`+kind+`Pr><w:`+kind+` w:id="-1"/><w:`+kind+` w:id="0"/></w:`+kind+`Pr>`) || strings.Contains(s, other+"Pr") {
		t.Errorf("settings name no separators, or the other kind's:\n%s", s)
	}
	if s := createdPart(t, out, "/word/styles.xml"); !strings.Contains(s, `w:styleId="`+upper+`Text"`) || !strings.Contains(s, `w:styleId="`+upper+`Reference"`) || strings.Contains(s, other+" text") {
		t.Errorf("no %s styles, or the other kind's:\n%s", kind, s)
	}
	if s := createdPart(t, out, "/[Content_Types].xml"); !strings.Contains(s, `<Override PartName="/word/`+kind+`s.xml" ContentType="`+ct+`"/>`) {
		t.Errorf("no %ss content type:\n%s", kind, s)
	}
	if s := createdPart(t, out, "/word/_rels/"+kind+"s.xml.rels"); !strings.Contains(s, `Target="https://example.com/s" TargetMode="External"`) {
		t.Errorf("the note's link has no relationship:\n%s", s)
	}
	m := markupOf(t, out)
	for _, w := range []string{`<sup data-note="` + kind + `" data-note-id="1"`, `<sup data-note="` + kind + `" data-note-id="3"`, `<aside data-notes="` + kind + `">`,
		`data-note-id="1"><p id="`, `Source, <i>2024</i>, <a href="https://example.com/s">site</a>.`, "Cell note.", "Third."} {
		if !strings.Contains(m, w) {
			t.Errorf("read shows no %s:\n%s", w, m)
		}
	}
	pkg, err := opc.OpenBytes(out, opc.DefaultLimits())
	if err != nil {
		t.Fatal(err)
	}
	if pkg.Has("/word/" + other + "s.xml") {
		t.Errorf("a document without %ss has a %ss part", other, other)
	}
	plain := created(t, `<p>No notes.</p>`)
	if pkg, err = opc.OpenBytes(plain, opc.DefaultLimits()); err != nil {
		t.Fatal(err)
	}
	if pkg.Has("/word/" + kind + "s.xml") {
		t.Errorf("a document without a %s has a %ss part", kind, kind)
	}
	if s := createdPart(t, plain, "/word/styles.xml"); strings.Contains(s, upper+"Text") {
		t.Errorf("a document without a %s has the %s styles", kind, kind)
	}
}

// TestCreateFootnotesAndEndnotes: a document with both kinds has both
// parts, each numbered from 1 in its own order, paragraph ids unique
// across the package, and passes the created-file gate (created).
func TestCreateFootnotesAndEndnotes(t *testing.T) {
	out := created(t, `<p>a<footnote>F1</footnote> b<endnote>E1</endnote> c<endnote>E2</endnote> d<footnote>F2</footnote></p>`)
	main := createdPart(t, out, "/word/document.xml")
	order := []string{`<w:footnoteReference w:id="1"/>`, `<w:endnoteReference w:id="1"/>`, `<w:endnoteReference w:id="2"/>`, `<w:footnoteReference w:id="2"/>`}
	at := 0
	for _, w := range order {
		i := strings.Index(main[at:], w)
		if i < 0 {
			t.Fatalf("no %s after byte %d in\n%s", w, at, main)
		}
		at += i
	}
	ids := map[string]bool{}
	for _, part := range []string{"/word/document.xml", "/word/footnotes.xml", "/word/endnotes.xml"} {
		for _, m := range paraID.FindAllStringSubmatch(createdPart(t, out, part), -1) {
			if ids[m[1]] {
				t.Errorf("paragraph id %s twice", m[1])
			}
			ids[m[1]] = true
		}
	}
	if len(ids) != 5 {
		t.Errorf("%d paragraph ids, want 5", len(ids))
	}
	m := markupOf(t, out)
	if !strings.Contains(m, `<aside data-notes="footnote">`) || !strings.Contains(m, `<aside data-notes="endnote">`) || !strings.Contains(m, "E2") {
		t.Errorf("read shows not both kinds:\n%s", m)
	}
}

// paraID matches a paragraph's w14:paraId.
var paraID = regexp.MustCompile(`w14:paraId="([0-9A-F]{8})"`)
