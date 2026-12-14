package create

import (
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

// TestCreateFootnotes: footnotes in body paragraphs and a table cell are
// notes 1.. in order in a new footnotes part (the separators Word writes
// as ids -1 and 0, the footnotes properties in settings naming them),
// each a reference run and a note in the template's footnote styles
// whose content keeps its formatting and links; the document passes the
// created-file gate, read shows each note as it shows existing ones, and
// a document without a footnote has no footnotes part.
func TestCreateFootnotes(t *testing.T) {
	out := created(t, `<p>Claim<footnote>Source, <i>2024</i>, <a href="https://example.com/s">site</a>.</footnote> goes on.</p>`+
		`<table><tr><td>Cell<footnote>Cell note.</footnote></td></tr></table><p>More<footnote>Third.</footnote></p>`)
	notes := createdPart(t, out, "/word/footnotes.xml")
	for _, w := range []string{
		`<w:footnote w:type="separator" w:id="-1">`, `<w:footnote w:type="continuationSeparator" w:id="0">`,
		`<w:footnote w:id="1"><w:p w14:paraId="`, `<w:footnote w:id="2">`, `<w:footnote w:id="3">`,
		`<w:pPr><w:pStyle w:val="FootnoteText"/></w:pPr><w:r><w:rPr><w:rStyle w:val="FootnoteReference"/></w:rPr><w:footnoteRef/></w:r><w:r><w:t xml:space="preserve"> </w:t></w:r>`,
		`<w:rPr><w:i/></w:rPr><w:t>2024</w:t>`, `<w:hyperlink r:id="`,
	} {
		if !strings.Contains(notes, w) {
			t.Errorf("footnotes part has no %s:\n%s", w, notes)
		}
	}
	main := createdPart(t, out, "/word/document.xml")
	for i, id := range []string{"1", "2", "3"} {
		if !strings.Contains(main, `<w:r><w:rPr><w:rStyle w:val="FootnoteReference"/></w:rPr><w:footnoteReference w:id="`+id+`"/></w:r>`) {
			t.Errorf("no reference %d in\n%s", i+1, main)
		}
	}
	if s := createdPart(t, out, "/word/settings.xml"); !strings.Contains(s, `<w:footnotePr><w:footnote w:id="-1"/><w:footnote w:id="0"/></w:footnotePr>`) {
		t.Errorf("settings name no separators:\n%s", s)
	}
	if s := createdPart(t, out, "/word/styles.xml"); !strings.Contains(s, `w:styleId="FootnoteText"`) || !strings.Contains(s, `w:styleId="FootnoteReference"`) {
		t.Errorf("no footnote styles:\n%s", s)
	}
	if s := createdPart(t, out, "/[Content_Types].xml"); !strings.Contains(s, `<Override PartName="/word/footnotes.xml" ContentType="`+ctypes.CTWordprocessingmlFootnotes+`"/>`) {
		t.Errorf("no footnotes content type:\n%s", s)
	}
	if s := createdPart(t, out, "/word/_rels/footnotes.xml.rels"); !strings.Contains(s, `Target="https://example.com/s" TargetMode="External"`) {
		t.Errorf("the note's link has no relationship:\n%s", s)
	}
	m := markupOf(t, out)
	for _, w := range []string{`<sup data-note="footnote" data-note-id="1"`, `<sup data-note="footnote" data-note-id="3"`, `<aside data-notes="footnote">`,
		`data-note-id="1"><p id="`, `Source, <i>2024</i>, <a href="https://example.com/s">site</a>.`, "Cell note.", "Third."} {
		if !strings.Contains(m, w) {
			t.Errorf("read shows no %s:\n%s", w, m)
		}
	}
	plain := created(t, `<p>No notes.</p>`)
	pkg, err := opc.OpenBytes(plain, opc.DefaultLimits())
	if err != nil {
		t.Fatal(err)
	}
	if pkg.Has("/word/footnotes.xml") {
		t.Error("a document without a footnote has a footnotes part")
	}
	if s := createdPart(t, plain, "/word/styles.xml"); strings.Contains(s, "FootnoteText") {
		t.Error("a document without a footnote has the footnote styles")
	}
}
