package apply

import (
	"bytes"
	"maps"
	"os"
	"slices"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/corpustest"
	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/docx/view"
	"github.com/jhnoel/documentdriver/internal/laws"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// addressedChromeParagraphs are the header and footer paragraphs of the
// document at path that have an address (view.StoryParagraphs in a
// header or footer part), by address, in order.
func addressedChromeParagraphs(t *testing.T, path string) ([]string, map[string]*tree.Node) {
	t.Helper()
	b, err := os.ReadFile(path) //nolint:gosec // G304: the corpus the caller named
	if err != nil {
		t.Fatal(err)
	}
	d, err := model.OpenDocument(b)
	if err != nil {
		return nil, nil
	}
	var ids []string
	nodes := map[string]*tree.Node{}
	for _, p := range view.StoryParagraphs(d) {
		base := p.Part[strings.LastIndexByte(p.Part, '/')+1:]
		if strings.HasPrefix(base, "header") || strings.HasPrefix(base, "footer") {
			ids = append(ids, p.ID)
			nodes[p.ID] = p.Node
		}
	}
	return ids, nodes
}

// chromeCorpusOps is what TestChromeOpsCorpus found on one document.
type chromeCorpusOps struct {
	Paragraphs int
	// Committed counts the plans that committed; Refused the refusals,
	// by code, path and message head.
	Committed int
	Refused   []string
	// Identity counts read's own markup sent back that wrote nothing,
	// by mode; Wrote those that wrote (direct mode writes paragraph CSS
	// a style gave as direct properties: a known round-trip loss).
	Identity, Wrote map[string]int
}

// TestChromeOpsCorpus (DOCX_CORPUS) runs, on every corpus document with
// an addressed header or footer paragraph, in both modes: paragraph.format
// centring them all (one plan), which must read back centred with the
// same text; paragraph.replace of each with read's own markup, which
// in track mode must write nothing whenever it writes nothing directly;
// a paragraph.insert after each and a paragraph.delete of
// all (one plan each), which must commit or be refused for their target.
func TestChromeOpsCorpus(t *testing.T) {
	dir := os.Getenv("DOCX_CORPUS")
	if dir == "" {
		t.Skip("DOCX_CORPUS is not set")
	}
	paths := scanCorpus(t, "chrome", dir, func(b []byte) bool {
		return bytes.Contains(b, []byte("word/header")) || bytes.Contains(b, []byte("word/footer"))
	})
	results := corpustest.Run(t, inputFiles(t, paths), func(t *testing.T, f corpustest.File, o *chromeCorpusOps) {
		ids, _ := addressedChromeParagraphs(t, f.Path)
		if len(ids) == 0 {
			return
		}
		o.Paragraphs = len(ids)
		o.Identity, o.Wrote = map[string]int{}, map[string]int{}
		noop := map[string]bool{}
		list := `"` + strings.Join(ids, `","`) + `"`
		markup := paragraphMarkup(t, f.Path, ids)
		var inserts []string
		for _, id := range ids {
			inserts = append(inserts, `{"op":"paragraph.insert","at":"`+id+`","position":"after","html":"Corpus."}`)
		}
		for _, mode := range []string{"direct", "track"} {
			try := func(ops string) (string, string) {
				path := laws.Private(t, f.Path)
				why := commitOrRefusal(t, path, opsText(t, path, mode, ops))
				if why != "" {
					o.Refused = append(o.Refused, mode+" "+why)
				} else {
					o.Committed++
				}
				return path, why
			}
			_, before := addressedChromeParagraphs(t, f.Path)
			if path, why := try(`[{"op":"paragraph.format","at":[` + list + `],"alignment":"center"}]`); why == "" {
				_, after := addressedChromeParagraphs(t, path)
				for id, p := range after {
					if jcOf(p) != "center" || model.ParagraphText(p, model.Current) != model.ParagraphText(before[id], model.Current) {
						t.Errorf("%s: header or footer paragraph %s reads %q %q after centring", mode, id, model.ParagraphText(p, model.Current), jcOf(p))
					}
				}
			}
			for _, id := range ids {
				m, ok := markup[id]
				if !ok {
					continue
				}
				path := laws.Private(t, f.Path)
				b, err := os.ReadFile(path) //nolint:gosec // G304: the test's own copy
				if err != nil {
					t.Fatal(err)
				}
				r, err := runText(path, opsText(t, path, mode, replaceOp(id, m)), Options{View: viewOpt})
				if err != nil {
					t.Fatal(err)
				}
				switch {
				case r.Outcome == Rejected:
					msg := r.Diagnostic.Message
					o.Refused = append(o.Refused, mode+" replace "+r.Diagnostic.Code+" "+r.Diagnostic.Path+" "+msgParaIDs.ReplaceAllString(msg[:min(len(msg), 70)], "P"))
				case len(r.Parts) == 0:
					o.Identity[mode]++
					noop[mode+" "+id] = true
				default:
					o.Wrote[mode]++
				}
				if after, err := os.ReadFile(path); err != nil || !bytes.Equal(b, after) { //nolint:gosec // G304: the test's own copy
					t.Errorf("%s: a review changed the file (%v)", mode, err)
				}
			}
			try("[" + strings.Join(inserts, ",") + "]")
			try(`[{"op":"paragraph.delete","at":[` + list + `]}]`)
		}
		for _, id := range ids {
			if noop["direct "+id] && !noop["track "+id] {
				t.Errorf("read's markup of %s sent back: a no-op directly, not in track mode: %s", id, markup[id])
			}
		}
	})
	files, paras, committed := 0, 0, 0
	identity, wrote := map[string]int{}, map[string]int{}
	refused := map[string]int{}
	for _, r := range results {
		v := r.Value
		if v.Paragraphs == 0 {
			continue
		}
		files++
		paras += v.Paragraphs
		committed += v.Committed
		for mode, n := range v.Identity {
			identity[mode] += n
		}
		for mode, n := range v.Wrote {
			wrote[mode] += n
		}
		for _, why := range v.Refused {
			refused[why]++
		}
	}
	t.Logf("%d documents scanned, %d with addressed header or footer paragraphs (%d paragraphs): %d plans committed; read's markup sent back: direct %d no-ops, %d wrote; track %d no-ops, %d wrote",
		len(results), files, paras, committed, identity["direct"], wrote["direct"], identity["track"], wrote["track"])
	for _, k := range slices.Sorted(maps.Keys(refused)) {
		t.Logf("  %4d %s", refused[k], k)
	}
	if !corpustest.Sharded() && committed == 0 {
		t.Error("no corpus document had a header or footer paragraph edited")
	}
}
