package apply

import (
	"bytes"
	"path/filepath"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/docx/math"
	"github.com/jhnoel/documentdriver/internal/docx/read"
	"github.com/jhnoel/documentdriver/internal/laws"
)

// pagerefRuns are the runs of a table-of-contents entry's PAGEREF field
// to _Toc1, its result 3, as Word writes them.
const pagerefRuns = `<w:r><w:rPr><w:noProof/><w:webHidden/></w:rPr><w:fldChar w:fldCharType="begin"/></w:r>` +
	`<w:r><w:rPr><w:noProof/><w:webHidden/></w:rPr><w:instrText xml:space="preserve"> PAGEREF _Toc1 \h </w:instrText></w:r>` +
	`<w:r><w:rPr><w:noProof/><w:webHidden/></w:rPr><w:fldChar w:fldCharType="separate"/></w:r>` +
	`<w:r><w:rPr><w:noProof/><w:webHidden/></w:rPr><w:t>3</w:t></w:r>` +
	`<w:r><w:rPr><w:noProof/><w:webHidden/></w:rPr><w:fldChar w:fldCharType="end"/></w:r>`

// refLinkField is a REF field whose result is a hyperlink to _Toc1
// holding "Intro": the hyperlink is the field's own content.
const refLinkField = `<w:r><w:fldChar w:fldCharType="begin"/></w:r>` +
	`<w:r><w:instrText xml:space="preserve"> REF _Toc1 \h </w:instrText></w:r>` +
	`<w:r><w:fldChar w:fldCharType="separate"/></w:r>` +
	`<w:hyperlink w:anchor="_Toc1" w:history="1"><w:r><w:t>Intro</w:t></w:r></w:hyperlink>` +
	`<w:r><w:fldChar w:fldCharType="end"/></w:r>`

// linkPlaceholderBody is the fixture of kept placeholders and links: a
// table-of-contents entry, its text, tab and PAGEREF field all in one
// link to _Toc1 (3A); the same entry with only its text linked (3B); a
// REF field whose result is a hyperlink, after plain text (3C); an
// entry whose link holds two fields with text between (3E); and the
// bookmark _Toc1 (3D).
const linkPlaceholderBody = `<w:p w14:paraId="0000003A"><w:hyperlink w:anchor="_Toc1" w:history="1"><w:r><w:rPr><w:noProof/></w:rPr><w:t>Intro</w:t></w:r>` +
	`<w:r><w:rPr><w:noProof/><w:webHidden/></w:rPr><w:tab/></w:r>` + pagerefRuns + `</w:hyperlink></w:p>` +
	`<w:p w14:paraId="0000003B"><w:hyperlink w:anchor="_Toc1" w:history="1"><w:r><w:rPr><w:noProof/></w:rPr><w:t>Intro</w:t></w:r></w:hyperlink>` +
	`<w:r><w:rPr><w:noProof/><w:webHidden/></w:rPr><w:tab/></w:r>` + pagerefRuns + `</w:p>` +
	`<w:p w14:paraId="0000003C"><w:r><w:t xml:space="preserve">See </w:t></w:r>` + refLinkField + `</w:p>` +
	`<w:p w14:paraId="0000003E"><w:hyperlink w:anchor="_Toc1" w:history="1"><w:r><w:t>Intro</w:t></w:r>` + pagerefRuns +
	`<w:r><w:rPr><w:noProof/><w:webHidden/></w:rPr><w:t>"</w:t></w:r>` + pagerefRuns + `</w:hyperlink></w:p>` +
	`<w:p w14:paraId="0000003D"><w:bookmarkStart w:id="1" w:name="_Toc1"/><w:r><w:t>Intro</w:t></w:r><w:bookmarkEnd w:id="1"/></w:p>`

// TestReplaceLinkAroundPlaceholder: a kept placeholder lands where the
// html puts it, inside a link only when the html has it inside one, and
// its own runs stay byte for byte: a link removed around a TOC entry's
// text, tab and PAGEREF field leaves none; the placeholder moved out of
// the link, or into it, reads back so; read's markup sent back writes
// nothing; and a hyperlink inside a field's result is the field's own
// and stays. Directly the paragraph reads back as sent; tracked,
// accepting reads as sent and as the direct output does, and neither
// accepting nor rejecting leaves an empty hyperlink. Rejecting gives the
// input back but for the placeholder's link: WordprocessingML records
// no revision of a hyperlink's extent, so the placeholder stays in or
// out of a link as the html put it (and deleted content moved into a
// link with it, so the order stays, reads linked).
func TestReplaceLinkAroundPlaceholder(t *testing.T) {
	src := runPropsDocx(t, linkPlaceholderBody, runPropsStyles)
	_, orig := paragraphElements(readMarkup(t, src))
	const a = `<a href="#_Toc1">`
	tab := "<span data-tab=\"true\">\t</span>"
	ph := func(id string) string {
		return `<span data-field="PAGEREF _Toc1 \h" data-ref="` + id + `/opaque:1">3</span>`
	}
	field := `<w:instrText xml:space="preserve"> PAGEREF _Toc1 \h </w:instrText>`
	cases := []struct {
		name, id, html string
		// keep is XML the output paragraph must hold as it is.
		keep string
		// reject is what rejecting the tracked change reads as ("": the
		// input).
		reject string
	}{
		{"link removed around text, tab and field", "0000003A", `Intro` + tab + ph("0000003A"), field, a + `Intro` + tab + `</a>` + ph("0000003A")},
		{"link kept", "0000003A", a + `Intro` + tab + ph("0000003A") + `</a>`, field, ""},
		{"field moved out of the link, text left in it", "0000003A", a + `Intro` + tab + `</a>` + ph("0000003A"), field, a + `Intro` + tab + `</a>` + ph("0000003A")},
		{"field moved out of the link, text changed", "0000003A", a + `Intro!` + tab + `</a>` + ph("0000003A"), field, a + `Intro` + tab + `</a>` + ph("0000003A")},
		{"field and tab moved into the link", "0000003B", a + `Intro` + tab + ph("0000003B") + `</a>`, field, a + `Intro` + tab + ph("0000003B") + `</a>`},
		{"field alone into a link", "0000003B", a + `Intro</a>` + tab + a + ph("0000003B") + `</a>`, field, a + `Intro</a>` + tab + a + ph("0000003B") + `</a>`},
		{"link around text, tab and field added", "0000003B", a + `Intro</a>` + tab + ph("0000003B"), field, ""},
		{"link removed around two fields and the text between", "0000003E", `Intro` + ph("0000003E") + `"` + strings.Replace(ph("0000003E"), "opaque:1", "opaque:2", 1), field,
			a + `Intro` + `</a>` + ph("0000003E") + a + `"</a>` + strings.Replace(ph("0000003E"), "opaque:1", "opaque:2", 1)},
		{"hyperlink in a field result", "0000003C", `Saw ` + strings.TrimPrefix(orig["0000003C"][strings.Index(orig["0000003C"], ">")+1:len(orig["0000003C"])-len("</p>")], "See "),
			`<w:hyperlink w:anchor="_Toc1" w:history="1"><w:r><w:t>Intro</w:t></w:r></w:hyperlink>`, ""},
	}
	for _, c := range cases {
		want := `<p id="` + c.id + `">` + c.html + `</p>`
		if c.name == "link around text, tab and field added" {
			// read's markup of 3B, sent back unchanged.
			want = orig[c.id]
			c.html = strings.TrimSuffix(strings.TrimPrefix(want, `<p id="`+c.id+`">`), `</p>`)
		}
		direct := laws.Private(t, src)
		r := commit(t, direct, opsText(t, direct, laws.Direct, replaceOp(c.id, c.html)))
		if r.Outcome != Committed {
			t.Fatalf("%s direct: %s %+v", c.name, r.Outcome, r.Diagnostic)
		}
		if want == orig[c.id] && !bytes.Equal(mustRead(t, direct), mustRead(t, src)) {
			t.Errorf("%s direct: read's markup sent back wrote the file", c.name)
		}
		got := bodyParagraph(mainXML(t, direct), c.id)
		if _, els := paragraphElements(readMarkup(t, direct)); els[c.id] != want {
			t.Errorf("%s direct: reads\n%s\nwant\n%s\nxml %s", c.name, els[c.id], want, got)
		}
		if !strings.Contains(got, c.keep) {
			t.Errorf("%s direct: %s lost: %s", c.name, c.keep, got)
		}
		if emptyLink.MatchString(got) {
			t.Errorf("%s direct: an empty hyperlink is left: %s", c.name, got)
		}

		track := laws.Private(t, src)
		r = commit(t, track, opsText(t, track, laws.Track, replaceOp(c.id, c.html)))
		if r.Outcome != Committed {
			t.Fatalf("%s track: %s %+v", c.name, r.Outcome, r.Diagnostic)
		}
		if p := bodyParagraph(mainXML(t, track), c.id); !strings.Contains(p, c.keep) {
			t.Errorf("%s track: %s lost: %s", c.name, c.keep, p)
		}
		rejected := orig[c.id]
		if c.reject != "" {
			rejected = `<p id="` + c.id + `">` + c.reject + `</p>`
		}
		for _, s := range []struct {
			accept bool
			want   string
		}{{true, want}, {false, rejected}} {
			out := filepath.Join(t.TempDir(), "settled.docx")
			if err := settleFile(track, out, s.accept); err != nil {
				t.Fatal(err)
			}
			x := bodyParagraph(mainXML(t, out), c.id)
			if _, els := paragraphElements(readMarkup(t, out)); els[c.id] != s.want {
				t.Errorf("%s track, accept %v: reads\n%s\nwant\n%s\nxml %s", c.name, s.accept, els[c.id], s.want, x)
			}
			if emptyLink.MatchString(x) {
				t.Errorf("%s track, accept %v: an empty hyperlink is left: %s", c.name, s.accept, x)
			}
		}
		res, err := read.Read(mustRead(t, track), "document", "final", read.Options{Equation: math.OMMLToLaTeX})
		if err != nil {
			t.Fatal(err)
		}
		m, _ := res.Object()["markup"].(string)
		if _, els := paragraphElements(m); els[c.id] != want {
			t.Errorf("%s track, final view: reads\n%s\nwant\n%s", c.name, els[c.id], want)
		}
	}
}
