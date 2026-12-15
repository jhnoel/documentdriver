package read

import (
	"os"
	"testing"

	"github.com/jhnoel/documentdriver/internal/corpustest"
	"github.com/jhnoel/documentdriver/internal/docx/math"
	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/docx/span"
	"github.com/jhnoel/documentdriver/internal/docx/view"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// selectCounts are one document's counts of TestFindSelectResolvesCorpus.
type selectCounts struct {
	// Hits are the find hits with an address and a non-empty select
	// text; Empty those whose select text is empty (no select can name
	// it).
	Hits, Empty int
}

// TestFindSelectResolvesCorpus is ruling B89's law, on the docx fixtures
// and, with DOCX_CORPUS set, every corpus document, in all three views:
// for every hit of find "" with an address, its select text (text, or
// selectable_text where present) matches in the paragraph at that
// address as select resolves it (span.Read(p).Find in the final view,
// as the text operations do), and span's final text of every addressed
// paragraph is model.ParagraphText's. The counts are logged.
func TestFindSelectResolvesCorpus(t *testing.T) {
	results := corpustest.Run(t, fixtureFiles(t), func(t *testing.T, f corpustest.File, c *selectCounts) {
		b, err := os.ReadFile(f.Path) //nolint:gosec // G304: a fixture or corpus file
		if err != nil {
			t.Fatal(err)
		}
		st, _ := parse(b)
		if st == nil {
			return // a package find refuses has no hits
		}
		nodes := map[string]*tree.Node{}
		for p, id := range st.ParaIDs().IDs {
			nodes[id.ID] = p
		}
		for _, p := range view.StoryParagraphs(st) {
			nodes[p.ID] = p.Node
		}
		for id, p := range nodes {
			if got, want := span.Read(p).Text(model.Current), model.ParagraphText(p, model.Current); got != want {
				t.Errorf("%s: span's final text %q, model.ParagraphText %q", id, got, want)
			}
		}
		for _, v := range []string{"markup", "final", "original"} {
			r, err := Find(b, "", false, v, Options{Equation: math.OMMLToLaTeX})
			if err != nil {
				t.Fatalf("find --view %s: %v", v, err)
			}
			for _, m := range r.Value["matches"].([]any) {
				o := m.(Object)
				id, ok := o["id"].(string)
				if !ok {
					continue
				}
				sel, ok := o["selectable_text"].(string)
				if !ok {
					sel = o["text"].(string)
				}
				if sel == "" {
					c.Empty++
					continue
				}
				c.Hits++
				p := nodes[id]
				if p == nil {
					t.Errorf("--view %s: find lists %s, which addresses no paragraph", v, id)
					continue
				}
				if len(span.Read(p).Find(model.Current, sel)) == 0 {
					t.Errorf("--view %s: %s: select %q does not resolve in the paragraph's text %q", v, id, sel, model.ParagraphText(p, model.Current))
				}
			}
		}
	})
	var sum selectCounts
	for _, r := range results {
		sum.Hits += r.Value.Hits
		sum.Empty += r.Value.Empty
	}
	t.Logf("%d files: %d hits resolve as select, %d with empty select text", len(results), sum.Hits, sum.Empty)
}
