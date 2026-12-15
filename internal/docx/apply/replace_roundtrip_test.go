package apply

import (
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/docx/ops"
	"github.com/jhnoel/documentdriver/internal/laws"
	"github.com/jhnoel/documentdriver/internal/ooxml/ctypes"
)

// roundTripBody holds one paragraph per corpus case whose identity
// paragraph.replace read differently: a run underlined and struck
// (fdo76098.docx, read <u><s>) (A), and a link to a file: URL, which
// read shows as href="#" with the target in data-href
// (absolute-link.docx) (B), text followed by a line break in a run of
// another size, which read shows inside the text's formatting
// (FDO73546.docx) (C), text and a page break in a run of its own
// formatting (D), and a page break alone in a run with formatting,
// which read shows on the paragraph (tdf123636_newlinePageBreak2.docx)
// (E), and text before a complex field whose result is a run of its own
// (FDO77715.docx 59D7803E) (F), and a page break alone in a bold run of
// a character style, neither of which read shows on a paragraph
// (FDO77715.docx 2CB63F9F, fdo69649.docx 32BEACCB) (G), and a paragraph
// naming the default paragraph style, which read does not name
// (fdo76098.docx 319AE5E0) (H).
const roundTripBody = `<w:p w14:paraId="0000003A"><w:r><w:rPr><w:strike/><w:u w:val="single"/></w:rPr><w:t>Both lines</w:t></w:r></w:p>` +
	`<w:p w14:paraId="0000003B"><w:r><w:t xml:space="preserve">See </w:t></w:r><w:hyperlink xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" r:id="rId2"><w:r><w:t>the file</w:t></w:r></w:hyperlink></w:p>` +
	`<w:p w14:paraId="0000003C"><w:pPr><w:jc w:val="center"/><w:rPr><w:sz w:val="34"/></w:rPr></w:pPr><w:r><w:rPr><w:i/><w:iCs/><w:sz w:val="28"/><w:szCs w:val="28"/></w:rPr><w:t>Librarian, P.U</w:t></w:r>` +
	`<w:r><w:rPr><w:i/><w:sz w:val="28"/></w:rPr><w:t xml:space="preserve"> Library</w:t></w:r><w:r><w:rPr><w:sz w:val="30"/><w:szCs w:val="30"/></w:rPr><w:br/></w:r></w:p>` +
	`<w:p w14:paraId="0000003D"><w:r><w:rPr><w:b/></w:rPr><w:t>Last line</w:t></w:r><w:r><w:rPr><w:rFonts w:ascii="Arial" w:hAnsi="Arial"/><w:sz w:val="20"/></w:rPr><w:br w:type="page"/></w:r></w:p>` +
	`<w:p w14:paraId="0000003E"><w:pPr><w:spacing w:after="0"/></w:pPr><w:r><w:rPr><w:rFonts w:ascii="Arial" w:hAnsi="Arial"/><w:sz w:val="24"/></w:rPr><w:br w:type="page"/></w:r></w:p>` +
	`<w:p w14:paraId="0000003F"><w:r><w:t xml:space="preserve">Hello world </w:t></w:r><w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText xml:space="preserve"> PAGE </w:instrText></w:r>` +
	`<w:r><w:fldChar w:fldCharType="separate"/></w:r><w:r><w:t>[5]</w:t></w:r><w:r><w:fldChar w:fldCharType="end"/></w:r></w:p>` +
	`<w:p w14:paraId="00000040"><w:r><w:rPr><w:rStyle w:val="Tag"/><w:b/><w:color w:val="486A3B"/><w:sz w:val="14"/></w:rPr><w:br w:type="page"/></w:r></w:p>` +
	`<w:p w14:paraId="00000041"><w:pPr><w:pStyle w:val="Normal"/><w:spacing w:after="120"/></w:pPr><w:r><w:t>Normal named</w:t></w:r></w:p>`

// roundTripStyles are runPropsStyles with the character style Tag.
var roundTripStyles = strings.Replace(runPropsStyles, `</w:styles>`,
	`<w:style w:type="character" w:styleId="Tag"><w:name w:val="Tag"/><w:rPr><w:i/></w:rPr></w:style></w:styles>`, 1)

// roundTripRels are the fixture's relationships beyond its styles: the
// file: link of B.
var roundTripRels = `<Relationship Id="rId2" Type="` + ctypes.RelHyperlink + `" Target="file:///B:/Docs/a%23b/test.docx" TargetMode="External"/>`

// TestReplaceRoundTripLaws runs paragraph.replace's value laws (direct
// mode) on the round-trip fixture: read's markup of each paragraph sent
// back writes nothing, a changed letter reads back as sent, and the plan
// is atomic and sequences.
func TestReplaceRoundTripLaws(t *testing.T) {
	var rep laws.Report
	replaceValueSuite().Check(t, runPropsDocx(t, roundTripBody, roundTripStyles, roundTripRels), 1, &rep)
	if rep.IdentityPlans != 1 || rep.InverseOK == 0 {
		t.Errorf("laws exercised too little: %s", rep)
	}
	t.Logf("paragraph.replace: %s", rep)
}

// TestReplaceRoundTrips: each fixture paragraph sent back as read shows
// it writes nothing, and with one letter changed reads back as sent.
func TestReplaceRoundTrips(t *testing.T) {
	path := runPropsDocx(t, roundTripBody, roundTripStyles, roundTripRels)
	m, err := markupOf(mustRead(t, path))
	if err != nil {
		t.Fatal(err)
	}
	ids, els := paragraphElements(m)
	for _, id := range ids {
		c := commit(t, path, planOf(t, path, "direct", &ops.ReplaceParagraph{At: ops.ParagraphAddress(id), HTML: els[id]}))
		if c.Outcome != Committed || len(c.Parts) != 0 {
			t.Errorf("%s identity: %s %v", id, c.Outcome, c.Parts)
		}
		edited := letter.ReplaceAllStringFunc(els[id], func(s string) string { return s[:len(s)-1] + "Q" })
		c = commit(t, path, planOf(t, path, "direct", &ops.ReplaceParagraph{At: ops.ParagraphAddress(id), HTML: edited}))
		if c.Outcome != Committed {
			t.Fatalf("%s: %s %+v", id, c.Outcome, c.Diagnostic)
		}
		after, err := markupOf(mustRead(t, path))
		if err != nil {
			t.Fatal(err)
		}
		if _, now := paragraphElements(after); now[id] != edited {
			t.Errorf("%s: read after write %s, want %s", id, now[id], edited)
		}
	}
}

// TestDataHrefAddsNoTarget: data-href keeps a link the replaced
// paragraph already has, and nothing else: the same markup inserted as
// a new paragraph, or sent to a paragraph without that link, or naming
// a target the document does not link to, links to "#" as before and
// adds no relationship to a file: target.
func TestDataHrefAddsNoTarget(t *testing.T) {
	const evil = "file:///C:/evil.exe"
	for _, c := range []struct {
		name string
		spec func(els map[string]string) ops.Spec
	}{
		{"insert", func(els map[string]string) ops.Spec {
			return &ops.InsertParagraph{At: "0000003A", Position: "after", HTML: ops.ParagraphContent{Items: []string{els["0000003B"][strings.Index(els["0000003B"], "<a "):strings.Index(els["0000003B"], "</p>")]}}}
		}},
		{"replace other", func(els map[string]string) ops.Spec {
			return &ops.ReplaceParagraph{At: "0000003A", HTML: els["0000003B"]}
		}},
		{"replace new target", func(els map[string]string) ops.Spec {
			return &ops.ReplaceParagraph{At: "0000003B", HTML: strings.Replace(els["0000003B"], "file:///B:/Docs/a%23b/test.docx", evil, 1)}
		}},
	} {
		t.Run(c.name, func(t *testing.T) {
			path := runPropsDocx(t, roundTripBody, roundTripStyles, roundTripRels)
			m, err := markupOf(mustRead(t, path))
			if err != nil {
				t.Fatal(err)
			}
			_, els := paragraphElements(m)
			r := commit(t, path, planOf(t, path, "direct", c.spec(els)))
			if r.Outcome != Committed {
				t.Fatalf("%s %+v", r.Outcome, r.Diagnostic)
			}
			rels := partText(t, path, "word/_rels/document.xml.rels")
			if n := strings.Count(rels, "file:"); n != 1 || strings.Contains(rels, evil) {
				t.Errorf("relationships to file: targets: %d, want the original one only: %s", n, rels)
			}
		})
	}
}
