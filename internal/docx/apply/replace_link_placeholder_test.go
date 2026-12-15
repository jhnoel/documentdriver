package apply

import (
	"bytes"
	"os"
	"path/filepath"
	"strings"
	"testing"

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
// entry whose link holds two fields with text between (3E); a PAGE
// field, then a smart tag holding text and a PAGEREF field (3F); and the
// bookmark _Toc1 (3D).
const linkPlaceholderBody = `<w:p w14:paraId="0000003A"><w:hyperlink w:anchor="_Toc1" w:history="1"><w:r><w:rPr><w:noProof/></w:rPr><w:t>Intro</w:t></w:r>` +
	`<w:r><w:rPr><w:noProof/><w:webHidden/></w:rPr><w:tab/></w:r>` + pagerefRuns + `</w:hyperlink></w:p>` +
	`<w:p w14:paraId="0000003B"><w:hyperlink w:anchor="_Toc1" w:history="1"><w:r><w:rPr><w:noProof/></w:rPr><w:t>Intro</w:t></w:r></w:hyperlink>` +
	`<w:r><w:rPr><w:noProof/><w:webHidden/></w:rPr><w:tab/></w:r>` + pagerefRuns + `</w:p>` +
	`<w:p w14:paraId="0000003C"><w:r><w:t xml:space="preserve">See </w:t></w:r>` + refLinkField + `</w:p>` +
	`<w:p w14:paraId="0000003E"><w:hyperlink w:anchor="_Toc1" w:history="1"><w:r><w:t>Intro</w:t></w:r>` + pagerefRuns +
	`<w:r><w:rPr><w:noProof/><w:webHidden/></w:rPr><w:t>"</w:t></w:r>` + pagerefRuns + `</w:hyperlink></w:p>` +
	`<w:p w14:paraId="0000003F"><w:fldSimple w:instr=" PAGE "><w:r><w:t>1</w:t></w:r></w:fldSimple>` +
	`<w:smartTag w:uri="urn:x" w:element="place"><w:r><w:t>Tag</w:t></w:r>` + pagerefRuns + `</w:smartTag></w:p>` +
	`<w:p w14:paraId="0000003D"><w:bookmarkStart w:id="1" w:name="_Toc1"/><w:r><w:t>Intro</w:t></w:r><w:bookmarkEnd w:id="1"/></w:p>`

// TestReplaceLinkAroundPlaceholder: a kept placeholder stays in the link
// read shows it in unless the html moves it (contract 7, rulings B47).
// Directly, the html may take it out of its link or put it into one:
// the paragraph reads back as sent, the placeholder's runs stay byte for
// byte, and no empty hyperlink is left. As a tracked change that move is
// refused (refused_in_mode at ops[0].html), before anything is written,
// since a hyperlink's extent has no revision form; an html that keeps
// every placeholder's link is applied tracked, accepting reads as sent
// and rejecting gives the input's document.xml byte for byte. read's
// own markup writes nothing in either mode, a hyperlink inside a
// field's result is the field's own and stays, and a placeholder inside
// another wrapper (a smart tag) moved out of its place is refused
// operation_failed in both modes.
func TestReplaceLinkAroundPlaceholder(t *testing.T) {
	src := runPropsDocx(t, linkPlaceholderBody, runPropsStyles)
	_, orig := paragraphElements(readMarkup(t, src))
	inner := func(id string) string {
		return strings.TrimSuffix(strings.TrimPrefix(orig[id], `<p id="`+id+`">`), `</p>`)
	}
	const a = `<a href="#_Toc1">`
	tab := "<span data-tab=\"true\">\t</span>"
	ph := func(id string) string {
		return `<span data-field="PAGEREF _Toc1 \h" data-ref="` + id + `/opaque:1">3</span>`
	}
	ph2 := strings.Replace(ph("0000003E"), "opaque:1", "opaque:2", 1)
	field := `<w:instrText xml:space="preserve"> PAGEREF _Toc1 \h </w:instrText>`
	cases := []struct {
		name, id, html string
		// keep is XML the direct output paragraph must hold as it is.
		keep string
		// moves: the html takes a placeholder out of its link or puts it
		// into one (refused tracked).
		moves bool
		// rejectBytes: rejecting the tracked change gives the input's
		// document.xml byte for byte (the rows that keep every
		// placeholder's link and change linked text beside it).
		rejectBytes bool
	}{
		{"link removed around text, tab and field", "0000003A", `Intro` + tab + ph("0000003A"), field, true, false},
		{"read's markup, field in the link", "0000003A", inner("0000003A"), field, false, true},
		{"linked text changed beside the field in the link", "0000003A", a + `Intro!` + tab + ph("0000003A") + `</a>`, field, false, true},
		{"field moved out of the link, text left in it", "0000003A", a + `Intro` + tab + `</a>` + ph("0000003A"), field, true, false},
		{"field moved out of the link, text changed", "0000003A", a + `Intro!` + tab + `</a>` + ph("0000003A"), field, true, false},
		{"field and tab moved into the neighbouring link", "0000003B", a + `Intro` + tab + ph("0000003B") + `</a>`, field, true, false},
		{"field alone into a new link", "0000003B", a + `Intro</a>` + tab + a + ph("0000003B") + `</a>`, field, true, false},
		{"read's markup, field outside the link", "0000003B", inner("0000003B"), field, false, true},
		{"linked text changed beside the field outside the link", "0000003B", a + `Intro!</a>` + tab + ph("0000003B"), field, false, true},
		{"link removed around two fields and the text between", "0000003E", `Intro` + ph("0000003E") + `"` + ph2, field, true, false},
		{"hyperlink in a field result", "0000003C", `Saw ` + strings.TrimPrefix(inner("0000003C"), "See "),
			`<w:hyperlink w:anchor="_Toc1" w:history="1"><w:r><w:t>Intro</w:t></w:r></w:hyperlink>`, false, false},
	}
	for _, c := range cases {
		want := `<p id="` + c.id + `">` + c.html + `</p>`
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
		text := opsText(t, track, laws.Track, replaceOp(c.id, c.html))
		if c.moves {
			r, err := runText(track, text, Options{View: viewOpt})
			if err != nil {
				t.Fatal(err)
			}
			const msg = "a placeholder cannot be moved out of or into a link as a tracked change; use change_mode direct"
			if r.Outcome != Rejected || r.Diagnostic.Code != "refused_in_mode" || r.Diagnostic.Path != "ops[0].html" || !strings.Contains(r.Diagnostic.Message, msg) {
				t.Errorf("%s track: %s %+v, want refused_in_mode at ops[0].html", c.name, r.Outcome, r.Diagnostic)
			}
			if !bytes.Equal(mustRead(t, track), mustRead(t, src)) {
				t.Errorf("%s track: a refused plan wrote the file", c.name)
			}
			continue
		}
		r = commit(t, track, text)
		if r.Outcome != Committed {
			t.Fatalf("%s track: %s %+v", c.name, r.Outcome, r.Diagnostic)
		}
		if want == orig[c.id] && !bytes.Equal(mustRead(t, track), mustRead(t, src)) {
			t.Errorf("%s track: read's markup sent back wrote the file", c.name)
		}
		accepted := filepath.Join(t.TempDir(), "accepted.docx")
		if err := settleFile(track, accepted, true); err != nil {
			t.Fatal(err)
		}
		if _, els := paragraphElements(readMarkup(t, accepted)); els[c.id] != want {
			t.Errorf("%s track, accepted: reads\n%s\nwant\n%s", c.name, els[c.id], want)
		}
		rejected := filepath.Join(t.TempDir(), "rejected.docx")
		if err := settleFile(track, rejected, false); err != nil {
			t.Fatal(err)
		}
		if _, err := os.Stat(rejected); err == nil && c.rejectBytes {
			if g, w := mainXML(t, rejected), mainXML(t, src); g != w {
				t.Errorf("%s track, rejected: document.xml is not the input's: %s", c.name, bodyParagraph(g, c.id))
			}
		}
	}

	// A placeholder in a smart tag moved before the PAGE field: out of
	// its wrapper, refused in both modes with the existing message.
	moved := strings.Replace(ph("0000003F"), "opaque:1", "opaque:2", 1) + `<span data-field="PAGE" data-ref="0000003F/opaque:1">1</span>Tag`
	for _, mode := range []string{laws.Direct, laws.Track} {
		path := laws.Private(t, src)
		r, err := runText(path, opsText(t, path, mode, replaceOp("0000003F", moved)), Options{View: viewOpt})
		if err != nil {
			t.Fatal(err)
		}
		if r.Outcome != Rejected || r.Diagnostic.Code != "operation_failed" || r.Diagnostic.Path != "ops[0].html" ||
			!strings.Contains(r.Diagnostic.Message, "sits inside a hyperlink or another wrapper and cannot be moved out of its place") {
			t.Errorf("smart tag %s: %s %+v, want operation_failed at ops[0].html", mode, r.Outcome, r.Diagnostic)
		}
	}
}
