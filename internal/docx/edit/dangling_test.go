package edit

import (
	"strconv"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/ooxml/ctypes"
)

// danglingDoc uses list 1, comment 0, footnote 1, endnote 2 and
// relationships rId2 and rId3 without a definition of any of them;
// rId4 stands in an attribute of another namespace.
const danglingDoc = `<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:document` + nsDecl + `><w:body>` +
	`<w:p><w:pPr><w:numPr><w:ilvl w:val="0"/><w:numId w:val="1"/></w:numPr></w:pPr></w:p>` +
	`<w:p><w:commentRangeStart w:id="0"/><w:r><w:commentReference w:id="0"/><w:footnoteReference w:id="1"/><w:endnoteReference w:id="2"/></w:r>` +
	`<w:hyperlink r:id="rId2"/><w:hyperlink r:id="rId3"/><w:bookmarkStart w:id="1" w:name="rId4"/></w:p>` +
	`</w:body></w:document>`

// TestNewIDsPassOverUsedOnes checks that a new definition takes no id
// the document uses without one: the content that names it would become
// the new list's, comment's, note's or link's.
func TestNewIDsPassOverUsedOnes(t *testing.T) {
	w, _ := openIDs(t, danglingDoc, map[string]string{
		"word/numbering.xml": `<w:numbering` + nsDecl + `><w:abstractNum w:abstractNumId="3"/><w:num w:numId="2"><w:abstractNumId w:val="4"/></w:num></w:numbering>`,
		"word/styles.xml":    `<w:styles` + nsDecl + `><w:style><w:pPr><w:numPr><w:numId w:val="3"/></w:numPr></w:pPr></w:style></w:styles>`,
		"word/footnotes.xml": `<w:footnotes` + nsDecl + `/>`,
		"word/endnotes.xml":  `<w:endnotes` + nsDecl + `><w:endnote w:id="1"/></w:endnotes>`,
		"word/_rels/document.xml.rels": `<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">` +
			`<Relationship Id="rIdN" Type="` + ctypes.RelNumbering + `" Target="numbering.xml"/>` +
			`<Relationship Id="rIdS" Type="` + ctypes.RelStyles + `" Target="styles.xml"/>` +
			`<Relationship Id="rIdF" Type="` + ctypes.RelFootnotes + `" Target="footnotes.xml"/>` +
			`<Relationship Id="rIdE" Type="` + ctypes.RelEndnotes + `" Target="endnotes.xml"/></Relationships>`,
	})
	if got, err := w.NumID("/word/numbering.xml"); err != nil || got != "4" {
		t.Errorf("NumID = %s, %v; want 4, list 3 is a style's", got, err)
	}
	if got, err := w.AbstractNumID("/word/numbering.xml"); err != nil || got != "5" {
		t.Errorf("AbstractNumID = %s, %v; want 5, list 2 names 4", got, err)
	}
	if got, err := w.CommentID(); err != nil || got != "1" {
		t.Errorf("CommentID = %s, %v; want 1, 0 is referenced", got, err)
	}
	for _, c := range []struct {
		rel, part string
		want      uint64
	}{{ctypes.RelFootnotes, "/word/footnotes.xml", 2}, {ctypes.RelEndnotes, "/word/endnotes.xml", 3}} {
		ids, err := w.NoteIDs(c.rel, c.part)
		if err != nil {
			t.Fatal(err)
		}
		if got := ids.Next(); got != c.want {
			t.Errorf("%s: note id %d, want %d", c.part, got, c.want)
		}
		if got := ids.Next(); got != c.want+1 {
			t.Errorf("%s: second note id %d, want %d", c.part, got, c.want+1)
		}
	}
	rels, err := w.Package().Rels(docPart)
	if err != nil {
		t.Fatal(err)
	}
	var got []string
	for _, target := range []string{"https://a.example/", "https://b.example/"} {
		id, err := rels.Add(ctypes.RelHyperlink, target, true)
		if err != nil {
			t.Fatal(err)
		}
		got = append(got, id)
	}
	if s := strings.Join(got, " "); s != "rId1 rId4" {
		t.Errorf("relationship ids %s, want rId1 rId4", s)
	}
}

// TestClaimedIDs checks that an id the plan names is taken once, and
// not when it is below the part's next one or used without a definition.
func TestClaimedIDs(t *testing.T) {
	ids := &IDs{floor: 4, next: 4, dangling: map[uint64]bool{7: true}, given: map[uint64]bool{}}
	if ids.Claim(3) || !ids.Claim(5) || ids.Claim(5) || ids.Claim(7) {
		t.Fatal("Claim took a used id or refused a free one")
	}
	if a, b := ids.Next(), ids.Next(); a != 4 || b != 6 {
		t.Fatalf("Next = %d, %d; want 4, 6", a, b)
	}
}

// TestIDsStayInRange checks that new ids stay in the 32-bit signed
// range: a larger id in the part does not count, and after the largest
// come the smallest unused ones.
func TestIDsStayInRange(t *testing.T) {
	for _, c := range []struct{ defined, want string }{
		{"7", "8 9 10"},
		{"7 2147483648 18446744073709551615", "8 9 10"},
		{"2 2147483646", "2147483647 1 3"},
		{"1 2147483647", "2 3 4"},
	} {
		var nums strings.Builder
		for _, id := range strings.Fields(c.defined) {
			nums.WriteString(`<w:num w:numId="` + id + `"/>`)
		}
		w, _ := openIDs(t, idDoc, map[string]string{"word/numbering.xml": `<w:numbering` + nsDecl + `>` + nums.String() + `</w:numbering>`})
		ids, err := w.NumIDs("/word/numbering.xml")
		if err != nil {
			t.Fatal(err)
		}
		var got []string
		for range 3 {
			got = append(got, strconv.FormatUint(ids.Next(), 10))
		}
		if s := strings.Join(got, " "); s != c.want {
			t.Errorf("beside %s: %s, want %s", c.defined, s, c.want)
		}
	}
}
