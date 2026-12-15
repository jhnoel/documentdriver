package html

import (
	"testing"

	"github.com/jhnoel/documentdriver/internal/docx/math"
)

// FuzzParseFragment runs the whole HTML input path (parse, lower, dialect
// state machine), the document split and equations (through the real
// LaTeX converter, so block equations merge) on arbitrary input: it must
// never panic, and must fail only with an error.
func FuzzParseFragment(f *testing.F) {
	for _, s := range []string{
		"<p>a<b>b</b><i>c</i></p>", `<p style="color:#f00"><span style="font-size:12pt">x</span></p>`,
		"<ul><li>a<p>b</p><ol><li>c</ol></li></ul>", "<table><tr><th colspan=2>a<td>b</table>",
		`<p><a href="https://x">l</a><br type="page"><img src="data:x" width=1></p>`,
		"<p><ins>a</ins><del data-revision=\"1\">b</del><mark>c</mark></p>",
		`<p><equation display="inline">\\frac{a}{b}</equation><equation display="block">x</equation></p>`,
		`<p><equation display="block">a \\ b</equation> <equation display="block">\sum_{i}^{n} i</equation></p>`,
		`<p><equation display="inline">\frac{a}{b} &lt; 1</equation><equation display="inline">\bogus</equation></p>`,
		"<p>x<footnote><p>a</p></footnote><comment-start id=\"1\"/>y<comment-end id=\"1\"/></p>",
		`<!DOCTYPE html><html><body><header first><p>h</p></header><p>x</p><section/><p>y</p></body></html>`,
		`<p>Claim<footnote>Source, <i>2024</i>, <a href="https://x">l</a>.</footnote> continues<footnote></footnote></p>`,
		`<p>a<footnote>b<footnote>c</footnote><br><equation display="inline">x</equation></footnote><endnote>e</endnote></p>`,
		`<p>a<sup data-note="footnote" data-note-id="1" data-ref="0A1B2C3D/opaque:1"><a>1</a></sup></p><aside data-notes="footnote"><div data-note-body="footnote" data-note-id="1"><p><opaque data-ref="opaque:1" data-kind="note-mark"></opaque> n</p></div></aside>`,
		`<p>a<sup data-note="endnote" data-note-id="n1"><a>1</a></sup></p><aside data-notes="endnote"><div data-note-body="endnote" data-note-id="n1"><p><opaque data-kind="note-mark"></opaque> n</p><p>m</p></div></aside>`,
	} {
		f.Add(s)
	}
	f.Fuzz(func(t *testing.T, in string) {
		_, err1 := ParseFragment(in, math.LaTeXToOMML)
		_, err2 := ParseDocument(in, math.LaTeXToOMML)
		// Plan HTML with notes in read's form (ruling B11).
		content, asides, err3 := SplitNotes(in)
		var err4, err5 error
		if err3 == nil {
			if content+asides != in {
				t.Fatalf("SplitNotes(%q) = %q + %q", in, content, asides)
			}
			_, err4 = ParseFragmentNoteRefs(content, math.LaTeXToOMML)
			_, err5 = ParseNotes(asides, math.LaTeXToOMML)
		}
		for _, err := range []error{err1, err2, err3, err4, err5} {
			if err != nil && err.Error() == "" {
				t.Fatalf("empty error for %q", in)
			}
		}
	})
}
