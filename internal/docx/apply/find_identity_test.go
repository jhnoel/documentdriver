package apply

import (
	"errors"
	"os"
	"path/filepath"
	"strconv"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/corpustest"
	"github.com/jhnoel/documentdriver/internal/docx/math"
	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/docx/read"
	"github.com/jhnoel/documentdriver/internal/laws"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/repo"
)

// identityInputs are the documents of TestFindHitIdentityReplace: the
// repository's docx fixtures and, with DOCX_CORPUS set, the corpus
// documents with tracked changes whose views join paragraphs (every
// testTrackChanges* file and the three others B58 names).
func identityInputs(t *testing.T) []corpustest.File {
	t.Helper()
	root, err := repo.Root()
	if err != nil {
		t.Fatal(err)
	}
	var paths []string
	for _, g := range []string{filepath.Join(root, "testdata", "docx", "*.docx"), filepath.Join(root, "tools", "conformance", "docx", "sources", "*.docx")} {
		m, err := filepath.Glob(g)
		if err != nil {
			t.Fatal(err)
		}
		paths = append(paths, m...)
	}
	corpus := corpustest.Dir(t, "DOCX_CORPUS")
	if corpus != "" {
		m, err := filepath.Glob(filepath.Join(corpus, "ooxmlexport", "testTrackChanges*.docx"))
		if err != nil {
			t.Fatal(err)
		}
		paths = append(paths, m...)
		for _, n := range []string{"n830205", "tdf107969", "tdf141660"} {
			paths = append(paths, filepath.Join(corpus, "ooxmlexport", n+".docx"))
		}
	}
	return corpustest.Files(paths, corpus, root)
}

// holdsRevision reports whether paragraph p holds a tracked change: a
// content wrapper, a moved range or a property change, its mark's
// included.
func holdsRevision(p *tree.Node) bool {
	found := false
	p.Walk(func(n *tree.Node) bool {
		switch {
		case found:
			return false
		case model.IsW(n, "ins"), model.IsW(n, "del"), model.IsW(n, "moveFrom"), model.IsW(n, "moveTo"),
			model.IsW(n, "rPrChange"), model.IsW(n, "pPrChange"):
			found = true
			return false
		}
		return true
	})
	return found
}

// TestFindHitIdentityReplace: a find hit without a note, used as at and
// its selectable text (else its text) as select in a text.replace that
// writes the same text, is accepted: in the markup view for every hit,
// and in the final and original views for every hit in a paragraph that
// holds no tracked change (B58). Each document and view is one plan of
// every such hit.
func TestFindHitIdentityReplace(t *testing.T) {
	corpustest.Each(t, identityInputs(t), func(t *testing.T, f corpustest.File) {
		b, err := os.ReadFile(f.Path) //nolint:gosec // G304: a fixture or corpus file
		if err != nil {
			t.Fatal(err)
		}
		d, err := model.OpenDocument(b)
		if err != nil {
			return // a document read refuses has no hits
		}
		nodes := map[string]*tree.Node{}
		for n, id := range d.ParaIDs().IDs {
			nodes[id.ID] = n
		}
		for _, v := range []string{"markup", "final", "original"} {
			r, err := read.Find(b, "", false, v, read.Options{Equation: math.OMMLToLaTeX})
			if err != nil {
				return
			}
			noted := map[string]bool{}
			for _, n := range r.Notes {
				noted[n.At] = true
			}
			var ops []string
			var ats []string
			for _, m := range r.Value["matches"].([]any) {
				o := m.(read.Object)
				id, ok := o["id"].(string)
				if !ok || noted[id] {
					continue
				}
				if _, story := o["story"]; story {
					continue // body paragraphs: their nodes are the ones ParaIDs gives
				}
				sel, ok := o["selectable_text"].(string)
				if !ok {
					sel = o["text"].(string)
				}
				if sel == "" || strings.ContainsAny(sel, "￼\n") {
					continue // select takes text only
				}
				if v != "markup" && holdsRevision(nodes[id]) {
					continue
				}
				q, err := cli.Marshal(sel)
				if err != nil {
					t.Fatal(err)
				}
				ops = append(ops, `{"op":"text.replace","at":"`+id+`","select":`+string(q)+`,"with":`+string(q)+`}`)
				ats = append(ats, id)
			}
			if len(ops) == 0 {
				continue
			}
			out := filepath.Join(t.TempDir(), "out.docx")
			if err := runPlan(laws.Private(t, f.Path), out, laws.Direct, "["+strings.Join(ops, ",")+"]"); err != nil {
				msg := err.Error()
				var rf refusal
				if errors.As(err, &rf) && rf.d.Path != "" {
					msg += " at " + rf.d.Path
					if i, ok := opIndex(rf.d.Path); ok && i < len(ats) {
						msg += " (" + ats[i] + ")"
					}
				}
				t.Errorf("--view %s: identity text.replace of %d hits: %s", v, len(ops), msg)
			}
		}
	})
}

// opIndex returns n of a path "ops[n]..." and whether it has one.
func opIndex(path string) (int, bool) {
	rest, ok := strings.CutPrefix(path, "ops[")
	if !ok {
		return 0, false
	}
	n, _, ok := strings.Cut(rest, "]")
	if !ok {
		return 0, false
	}
	i, err := strconv.Atoi(n)
	return i, err == nil
}
