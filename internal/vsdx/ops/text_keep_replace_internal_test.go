package ops

import (
	"math/rand/v2"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/vsdx/text"
	"github.com/jhnoel/documentdriver/internal/vsdx/vsd"
)

// TestReplaceInStoredMatchesEmitted is the equivalence of the fast and
// the naive text.replace: over random stored Text elements built from
// text spelled with CR LF, character references and CDATA, comments,
// cp, tp and pp markers, breaks and paragraphs, and every selection of
// one to four bytes of the plain text, whenever replaceInStored edits
// the stored element in place, the result parses to the body
// applyReplace builds, up to what no stored Text can hold (an empty
// run, a last paragraph with no runs: storedForm); and both paths are
// exercised (a crossing that would move a later run's cp falls back).
func TestReplaceInStoredMatchesEmitted(t *testing.T) {
	pieces := []string{
		"ab", "b\r\nc", "a&#98;c", "<![CDATA[ba]]>", "<!--x-->", "<cp IX='1'/>", "<cp IX='0'/>",
		"<tp IX='0'/>", "<pp IX='1'/>", " ", "c", "&amp;b", "\n", "<?p q?>",
	}
	rng := rand.New(rand.NewPCG(7, 11))
	edited, emitted := 0, 0
	for range 400 {
		var b strings.Builder
		for range 2 + rng.IntN(7) {
			b.WriteString(pieces[rng.IntN(len(pieces))])
		}
		src := "<Text xmlns='" + vsd.NSMain2012 + "'>" + b.String() + "</Text>"
		d, err := tree.ParseString(src)
		if err != nil {
			t.Fatalf("%q: %v", src, err)
		}
		stored := d.Root()
		body, _ := text.Parse(stored)
		plain := text.Plain(body)
		for n := 1; n <= 4; n++ {
			for i := 0; i+n <= len(plain); i++ {
				sel := plain[i : i+n]
				matches, err := replaceMatches(body, sel)
				if err != nil || len(matches) == 0 {
					continue
				}
				for _, with := range []string{"", "Q<&", sel + "z"} {
					got, ok := replaceInStored(stored, body, matches, with)
					if !ok {
						emitted++
						continue
					}
					edited++
					out, err := tree.ParseString(string(got))
					if err != nil {
						t.Fatalf("%q sel %q with %q: result %q does not parse: %v", src, sel, with, got, err)
					}
					gb, _ := text.Parse(out.Root())
					if want := applyReplace(body, matches, with); !sameRunsFormat(gb, want) {
						t.Errorf("%q sel %q with %q: in place %q reads %+v, emitted reads %+v", src, sel, with, got, gb, want)
					}
				}
			}
		}
	}
	t.Logf("edited in place %d, emitted %d", edited, emitted)
	if edited == 0 || emitted == 0 {
		t.Errorf("edited %d, emitted %d: want both paths exercised", edited, emitted)
	}
}

// sameRunsFormat reports whether a and b hold the same paragraphs, pp
// markers and runs as stored text reads them back (storedForm), after
// joining adjacent text runs of one cp in each.
func sameRunsFormat(a, b text.Body) bool {
	return sameBody(mergeRuns(storedForm(a)), mergeRuns(storedForm(b)))
}

// mergeRuns returns body with adjacent text runs of the same cp in a
// paragraph joined into one.
func mergeRuns(body text.Body) text.Body {
	out := text.Body{Terminated: body.Terminated}
	for _, p := range body.Paras {
		q := text.Para{PP: p.PP}
		for _, r := range p.Runs {
			if n := len(q.Runs); n > 0 && !r.Br && r.Field < 0 && !q.Runs[n-1].Br && q.Runs[n-1].Field < 0 && q.Runs[n-1].CP == r.CP {
				q.Runs[n-1].Text += r.Text
				continue
			}
			q.Runs = append(q.Runs, r)
		}
		out.Paras = append(out.Paras, q)
	}
	return out
}
