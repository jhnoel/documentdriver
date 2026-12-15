package apply

import (
	"path/filepath"
	"regexp"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/docx/math"
	"github.com/jhnoel/documentdriver/internal/docx/read"
	"github.com/jhnoel/documentdriver/internal/laws"
)

// trackUnitsBody is the fixture of tracked word changes: a long run with
// properties read does not show (A), and a bold word between plain runs
// (B).
const trackUnitsBody = `<w:p w14:paraId="0000005A"><w:r><w:rPr><w:lang w:val="en-GB"/></w:rPr><w:t>The quick brown fox jumps over the lazy dog</w:t></w:r></w:p>` +
	`<w:p w14:paraId="0000005B"><w:r><w:t xml:space="preserve">Hello </w:t></w:r><w:r><w:rPr><w:b/></w:rPr><w:t>world</w:t></w:r><w:r><w:t xml:space="preserve"> again</w:t></w:r></w:p>`

// revText matches the text of a w:del's w:delText or a w:ins's w:t.
var (
	delTextRE = regexp.MustCompile(`<w:delText[^>]*>([^<]*)</w:delText>`)
	insRE     = regexp.MustCompile(`<w:ins [^>]*>.*?</w:ins>`)
	tTextRE   = regexp.MustCompile(`<w:t(?: [^>]*)?>([^<]*)</w:t>`)
)

// revised returns the deleted and the inserted text of a paragraph's
// XML, each concatenated in document order.
func revised(p string) (del, ins string) {
	for _, m := range delTextRE.FindAllStringSubmatch(p, -1) {
		del += m[1]
	}
	for _, w := range insRE.FindAllString(p, -1) {
		for _, m := range tTextRE.FindAllStringSubmatch(w, -1) {
			ins += m[1]
		}
	}
	return del, ins
}

// TestReplaceTrackUnits: a tracked paragraph.replace that changes one
// word records a deletion and an insertion of that word alone (whole
// words: a change inside a word takes the word), the rest of the run
// stays as it was; accepting reads as the html, rejecting as the input,
// the final and original views show the same, and the change-mode law
// holds.
func TestReplaceTrackUnits(t *testing.T) {
	src := runPropsDocx(t, trackUnitsBody, runPropsStyles)
	_, els := paragraphElements(readMarkup(t, src))
	for _, c := range []struct {
		name, at, old, new string
		del, ins           string
	}{
		{"one word", "0000005A", "fox", "cat", "fox", "cat"},
		{"inside a word", "0000005A", "fox", "far", "fox", "far"},
		{"word added", "0000005A", "quick brown", "quick red brown", "", "red "},
		{"word removed", "0000005A", "the lazy dog", "the dog", "lazy ", ""},
		{"last word", "0000005A", "dog", "cat", "dog", "cat"},
		{"first word", "0000005A", "The quick", "A quick", "The", "A"},
		{"bold word", "0000005B", "world", "earth", "world", "earth"},
	} {
		orig := els[c.at]
		if !strings.Contains(orig, c.old) {
			t.Fatalf("%s: %q not in %s", c.name, c.old, orig)
		}
		want := strings.Replace(orig, c.old, c.new, 1)
		html := strings.TrimSuffix(strings.SplitN(want, ">", 2)[1], "</p>")
		op := replaceOp(c.at, html)
		path := laws.Private(t, src)
		r := commit(t, path, opsText(t, path, laws.Track, op))
		if r.Outcome != Committed {
			t.Fatalf("%s: %s %+v", c.name, r.Outcome, r.Diagnostic)
		}
		p := bodyParagraph(mainXML(t, path), c.at)
		if del, ins := revised(p); del != c.del || ins != c.ins {
			t.Errorf("%s: deleted %q and inserted %q, want %q and %q: %s", c.name, del, ins, c.del, c.ins, p)
		}
		for _, s := range []struct {
			accept bool
			want   string
		}{{true, want}, {false, orig}} {
			view := map[bool]string{true: "final", false: "original"}[s.accept]
			res, err := read.Read(mustRead(t, path), "document", view, read.Options{Equation: math.OMMLToLaTeX})
			if err != nil {
				t.Fatal(err)
			}
			m, _ := res.Object()["markup"].(string)
			if _, got := paragraphElements(m); got[c.at] != s.want {
				t.Errorf("%s, %s view: reads\n%s\nwant\n%s", c.name, view, got[c.at], s.want)
			}
			out := filepath.Join(t.TempDir(), "settled.docx")
			if err := settleFile(path, out, s.accept); err != nil {
				t.Fatal(err)
			}
			if _, got := paragraphElements(readMarkup(t, out)); got[c.at] != s.want {
				t.Errorf("%s, accept %v: reads\n%s\nwant\n%s\nxml %s", c.name, s.accept, got[c.at], s.want, bodyParagraph(mainXML(t, out), c.at))
			}
		}
		replaceSuite(c.name, op).Check(t, src)
	}
}
