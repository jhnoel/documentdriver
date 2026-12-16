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

// addressedNoteParagraphs are the note paragraphs of the document at path
// that have an address (view.StoryParagraphs in a footnotes or endnotes
// part), by address, in order.
func addressedNoteParagraphs(t *testing.T, path string) ([]string, map[string]*tree.Node) {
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
		if strings.HasSuffix(p.Part, "footnotes.xml") || strings.HasSuffix(p.Part, "endnotes.xml") {
			ids = append(ids, p.ID)
			nodes[p.ID] = p.Node
		}
	}
	return ids, nodes
}

// noteFinalTexts are the current texts and alignments of the addressed
// note paragraphs of the document at path.
func noteFinalTexts(t *testing.T, path string) map[string]string {
	t.Helper()
	_, nodes := addressedNoteParagraphs(t, path)
	out := map[string]string{}
	for id, p := range nodes {
		out[id] = model.ParagraphText(p, model.Current) + "|" + jcOf(p)
	}
	return out
}

// noteCorpusOps is what TestNoteOpsCorpus found on one document.
type noteCorpusOps struct {
	Paragraphs              int
	Formatted, FormatRefuse string
	Inserted, InsertRefuse  string
	Settled                 int
}

// commitOrRefusal reviews and commits plan text on path, returning ""
// when it committed and the refusal's code and path otherwise.
func commitOrRefusal(t *testing.T, path string, text []byte) string {
	t.Helper()
	r, err := runText(path, text, Options{View: viewOpt})
	if err != nil {
		t.Fatal(err)
	}
	if r.Outcome == Previewed {
		if r, err = runText(path, text, Options{Commit: r.PreviewKey, Now: "2026-01-01T00:00:00Z", View: viewOpt}); err != nil {
			t.Fatal(err)
		}
	}
	if r.Outcome == Rejected {
		msg := r.Diagnostic.Message
		return r.Diagnostic.Code + " " + r.Diagnostic.Path + " " + msgParaIDs.ReplaceAllString(msg[:min(len(msg), 70)], "P")
	}
	if r.Outcome != Committed {
		t.Fatalf("%s %+v", r.Outcome, r.Diagnostic)
	}
	return ""
}

// TestNoteOpsCorpus (DOCX_CORPUS) runs, on every corpus document with an
// addressed footnote or endnote paragraph: paragraph.format centring
// every note paragraph (one plan, a list, in both modes), which must read
// back centred with the same text; and a tracked text.insert at the end
// of every note paragraph, then revision.accept all, which must leave no
// revision in the notes parts and the texts of accepting all of the input
// with the insertions (a paragraph a deleted mark joins holding those of
// the paragraphs joined into it), and revision.reject all, which must leave none and
// the texts of rejecting all of the input.
func TestNoteOpsCorpus(t *testing.T) {
	dir := os.Getenv("DOCX_CORPUS")
	if dir == "" {
		t.Skip("DOCX_CORPUS is not set")
	}
	paths := scanCorpus(t, "notes", dir, func(b []byte) bool {
		return bytes.Contains(b, []byte("footnotes.xml")) || bytes.Contains(b, []byte("endnotes.xml"))
	})
	results := corpustest.Run(t, inputFiles(t, paths), func(t *testing.T, f corpustest.File, o *noteCorpusOps) {
		ids, _ := addressedNoteParagraphs(t, f.Path)
		if len(ids) == 0 {
			return
		}
		o.Paragraphs = len(ids)
		list := `"` + strings.Join(ids, `","`) + `"`
		for _, mode := range []string{"direct", "track"} {
			path := laws.Private(t, f.Path)
			before := noteFinalTexts(t, path)
			if why := commitOrRefusal(t, path, opsText(t, path, mode, `[{"op":"paragraph.format","at":[`+list+`],"alignment":"center"}]`)); why != "" {
				o.FormatRefuse = mode + " " + why
				break
			}
			for id, v := range noteFinalTexts(t, path) {
				text, _, _ := strings.Cut(before[id], "|")
				if v != text+"|center" {
					t.Errorf("%s: note paragraph %s reads %q after centring (was %q)", mode, id, v, before[id])
				}
			}
			o.Formatted = "ok"
		}
		var ops []string
		for _, id := range ids {
			ops = append(ops, `{"op":"text.insert","at":"`+id+`","position":"after","with":" Corpus."}`)
		}
		tracked := laws.Private(t, f.Path)
		if why := commitOrRefusal(t, tracked, opsText(t, tracked, "track", "["+strings.Join(ops, ",")+"]")); why != "" {
			o.InsertRefuse = why
			return
		}
		o.Inserted = "ok"
		for _, action := range []string{"accept", "reject"} {
			settle := `[{"op":"revision.` + action + `","all":true}]`
			ref := laws.Private(t, f.Path)
			if why := commitOrRefusal(t, ref, opsText(t, ref, "direct", settle)); why != "" {
				// The input's own revisions do not settle: nothing to
				// compare the tracked document's settling with.
				t.Logf("%s all of the input refused: %s", action, why)
				continue
			}
			path := laws.Private(t, tracked)
			if why := commitOrRefusal(t, path, opsText(t, path, "direct", settle)); why != "" {
				t.Errorf("%s all after the tracked insertions refused: %s", action, why)
				continue
			}
			if n := noteRevisions(t, path); n != 0 {
				t.Errorf("%s all left %d revisions in the notes", action, n)
			}
			// Accepting a deleted paragraph mark joins note paragraphs, so
			// a survivor may hold several insertions: accepted, each
			// paragraph reads as accepting the input, with the insertions
			// taken out, and every insertion is somewhere.
			want, got := noteFinalTexts(t, ref), noteFinalTexts(t, path)
			wantIDs, _ := addressedNoteParagraphs(t, ref)
			gotIDs, _ := addressedNoteParagraphs(t, path)
			if len(gotIDs) != len(wantIDs) {
				t.Errorf("%s all: %d note paragraphs, want %d", action, len(gotIDs), len(wantIDs))
				continue
			}
			added := 0
			for i, id := range wantIDs {
				// At a join the id follows the content (ruling B37), and an
				// insertion is content: accepted, paragraphs pair by position.
				g := got[gotIDs[i]]
				if action == "accept" {
					added += strings.Count(g, " Corpus.")
					g = strings.ReplaceAll(g, " Corpus.", "")
				} else if gotIDs[i] != id {
					t.Errorf("reject all: note paragraph %d is %s, want %s", i+1, gotIDs[i], id)
				}
				if g != want[id] {
					t.Errorf("%s all: note paragraph %s reads %q, want %q", action, id, g, want[id])
				}
			}
			if action == "accept" && added != len(ids) {
				t.Errorf("accept all: %d insertions read back, want %d", added, len(ids))
			}
			o.Settled++
		}
	})
	files, paras, formatted, inserted, settled := 0, 0, 0, 0, 0
	refused := map[string]int{}
	for _, r := range results {
		v := r.Value
		if v.Paragraphs == 0 {
			continue
		}
		files++
		paras += v.Paragraphs
		if v.Formatted != "" && v.FormatRefuse == "" {
			formatted++
		}
		if v.FormatRefuse != "" {
			refused["paragraph.format "+v.FormatRefuse]++
		}
		if v.Inserted != "" {
			inserted++
		}
		if v.InsertRefuse != "" {
			refused["text.insert "+v.InsertRefuse]++
		}
		settled += v.Settled
	}
	t.Logf("%d documents scanned, %d with addressed note paragraphs (%d paragraphs): paragraph.format committed in both modes on %d; tracked text.insert on %d, settled all %d times (accept and reject)",
		len(results), files, paras, formatted, inserted, settled)
	for _, k := range slices.Sorted(maps.Keys(refused)) {
		t.Logf("  %4d %s", refused[k], k)
	}
	if !corpustest.Sharded() && formatted == 0 {
		t.Error("no corpus document had its note paragraphs formatted")
	}
}
