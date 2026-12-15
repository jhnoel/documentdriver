package apply

import (
	"maps"
	"os"
	"path/filepath"
	"slices"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/corpustest"
	docxedit "github.com/jhnoel/documentdriver/internal/docx/edit"
	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/docx/ops"
	"github.com/jhnoel/documentdriver/internal/docx/view"
	"github.com/jhnoel/documentdriver/internal/laws"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// deleteLastFiles is how many corpus files (in walk order) the
// last-paragraph sweep reads.
const deleteLastFiles = 60

// deleteLastStory is one story's last paragraph L and the paragraph P
// before it, with their addresses.
type deleteLastStory struct {
	story, pID, lID string
	p, l            *tree.Node
}

// deleteLastStories returns the body's and every header's and footer's
// last top-level paragraph with its previous sibling, where both are
// addressed paragraphs (stories with one paragraph, or whose last block
// is not a paragraph, are left out).
func deleteLastStories(d *model.Document) []deleteLastStory {
	var out []deleteLastStory
	pair := func(story string, root *tree.Node, id func(*tree.Node) string) {
		var l *tree.Node
		for c := range root.ElementsSeq() {
			if !model.IsW(c, "sectPr") {
				l = c
			}
		}
		if l == nil || !model.IsW(l, "p") {
			return
		}
		p := model.PrevElement(l)
		if p == nil || !model.IsW(p, "p") || id(p) == "" || id(l) == "" {
			return
		}
		out = append(out, deleteLastStory{story, id(p), id(l), p, l})
	}
	if body := d.XML.Body(); body != nil {
		ids := d.ParaIDs().IDs
		pair("body", body, func(n *tree.Node) string { return ids[n].ID })
	}
	byNode := map[*tree.Node]string{}
	roots := map[*tree.Node]string{}
	for _, sp := range view.StoryParagraphs(d) {
		byNode[sp.Node] = sp.ID
		if r := sp.Node.Parent(); r != nil && (model.IsW(r, "hdr") || model.IsW(r, "ftr")) {
			roots[r] = r.Local() + " " + sp.Part
		}
	}
	for _, r := range slices.SortedFunc(maps.Keys(roots), func(a, b *tree.Node) int { return strings.Compare(roots[a], roots[b]) }) {
		pair(roots[r], r, func(n *tree.Node) string { return byNode[n] })
	}
	return out
}

// deleteLastOutcome counts, for one file, the cases of the sweep.
type deleteLastOutcome struct {
	Cases    map[string]int
	Failures []string
}

// TestDeleteLastCorpus is ruling B37's sweep: paragraph.delete of the
// last paragraph L of every body, header and footer story of the first
// deleteLastFiles corpus documents: every one with a header or footer
// of two or more addressed paragraphs, then the first others in walk
// order. Each delete passes paragraph.delete's
// change-mode law (deleteSuite: direct equals the tracked form with its
// own revisions accepted), and the result keeps the id rule, decided on
// the tracked form before the join moves content: when P's mark is
// deleted, the id that remains is P's when the join moves the identity
// (docxedit.IdentityMoves: P has content, L none left) and L's otherwise
// (P empty, or both with content), and the other id is in deleted; when
// no previous paragraph can join, neither id is deleted. Counts are
// logged by case; a case that breaks the rule fails. Needs DOCX_CORPUS.
func TestDeleteLastCorpus(t *testing.T) {
	dir := os.Getenv("DOCX_CORPUS")
	if dir == "" {
		t.Skip("DOCX_CORPUS is not set")
	}
	paths := scanCorpus(t, "chrome-pairs", dir, func(b []byte) bool {
		d, err := model.OpenDocument(b)
		return err == nil && slices.ContainsFunc(deleteLastStories(d), func(s deleteLastStory) bool { return s.story != "body" })
	})
	// The few documents with addressed header or footer pairs first,
	// then the rest in walk order.
	for _, p := range scanCorpus(t, "all", dir, func([]byte) bool { return true }) {
		if len(paths) >= deleteLastFiles {
			break
		}
		if !slices.Contains(paths, p) {
			paths = append(paths, p)
		}
	}
	paths = paths[:min(len(paths), deleteLastFiles)]
	results := corpustest.Run(t, inputFiles(t, paths), func(t *testing.T, f corpustest.File, o *deleteLastOutcome) {
		o.Cases = map[string]int{}
		b, err := os.ReadFile(f.Path)
		if err != nil {
			t.Fatal(err)
		}
		d, err := model.OpenDocument(b)
		if err != nil {
			o.Cases["unreadable"]++
			return
		}
		for _, s := range deleteLastStories(d) {
			kind := strings.Fields(s.story)[0]
			o.Cases[kind+": stories"]++
			del := &ops.DeleteParagraphs{At: []ops.ParagraphAddress{ops.ParagraphAddress(s.lID)}}
			r, err := commitPlan(t, f.Path, filepath.Join(t.TempDir(), "out.docx"), laws.Direct, del)
			if err != nil {
				o.Cases[kind+": refused: "+firstWords(err.Error(), 6)]++
				continue
			}
			deleteSuite(s.story+" last "+s.lID, atJSON(s.lID)).Check(t, f.Path)
			// The rule is decided on the tracked form, before the join
			// moves content: IdentityMoves of P into L.
			track := filepath.Join(t.TempDir(), "track.docx")
			if err := applySpecs(t, f.Path, track, laws.Track, del); err != nil {
				t.Fatalf("%s: track refused what direct did: %v", s.story, err)
			}
			tb := mustRead(t, track)
			td, err := model.OpenDocument(tb)
			if err != nil {
				t.Fatal(err)
			}
			nodes := addressedParagraphs(td)
			tp, tl := nodes[s.pID], nodes[s.lID]
			if tp == nil || tl == nil {
				t.Fatalf("%s: the tracked output lost %s or %s", s.story, s.pID, s.lID)
			}
			joins := model.ParagraphMarkDel(tp) != nil
			var keep, gone, c string
			switch {
			case !joins:
				c = "no previous paragraph joins: L stays"
			case docxedit.IdentityMoves(tp, tl):
				keep, gone, c = s.pID, s.lID, "P has content, L none left: P's id"
			case docxedit.HasContent(tp):
				keep, gone, c = s.lID, s.pID, "both have content: L's id"
			default:
				keep, gone, c = s.lID, s.pID, "P empty: L's id"
			}
			o.Cases[kind+": "+c]++
			var ok bool
			if gone != "" {
				ok = slices.Contains(r.Deleted, gone) && !slices.Contains(r.Deleted, keep)
			} else {
				ok = !slices.Contains(r.Deleted, s.pID) && !slices.Contains(r.Deleted, s.lID)
			}
			if !ok {
				o.Failures = append(o.Failures, f.Name+" "+s.story+" "+s.pID+"/"+s.lID+" ("+c+"): deleted "+strings.Join(r.Deleted, ","))
			}
		}
	})
	cases := map[string]int{}
	var failures []string
	for _, r := range results {
		for k, n := range r.Value.Cases {
			cases[k] += n
		}
		failures = append(failures, r.Value.Failures...)
	}
	t.Logf("%d files", len(results))
	for _, k := range slices.Sorted(maps.Keys(cases)) {
		t.Logf("  %5d %s", cases[k], k)
	}
	for _, f := range failures {
		t.Errorf("id rule broken: %s", f)
	}
}

// firstWords returns the first n words of s.
func firstWords(s string, n int) string {
	w := strings.Fields(s)
	return strings.Join(w[:min(n, len(w))], " ")
}

// addressedParagraphs maps every address of d's paragraphs, the body's
// and the other stories' (view.StoryParagraphs), to its paragraph.
func addressedParagraphs(d *model.Document) map[string]*tree.Node {
	out := map[string]*tree.Node{}
	for n, id := range d.ParaIDs().IDs {
		out[id.ID] = n
	}
	for _, sp := range view.StoryParagraphs(d) {
		out[sp.ID] = sp.Node
	}
	return out
}

// TestDeleteLastStories: the sweep finds a header's and a footer's last
// two paragraphs by their addresses.
func TestDeleteLastStories(t *testing.T) {
	for _, story := range []string{"header", "footer"} {
		d, err := model.OpenDocument(mustRead(t, joinDoc(t, story, joinPara(joinPID, "", "a")+joinPara(joinLID, "", "b"))))
		if err != nil {
			t.Fatal(err)
		}
		got := deleteLastStories(d)
		if len(got) != 1 || !strings.HasPrefix(got[0].story, map[string]string{"header": "hdr", "footer": "ftr"}[story]) || got[0].pID != joinPID || got[0].lID != joinLID {
			t.Errorf("%s: stories %+v", story, got)
		}
	}
}
