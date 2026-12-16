package apply

import (
	"os"
	"regexp"
	"testing"

	"github.com/jhnoel/documentdriver/internal/corpustest"
	"github.com/jhnoel/documentdriver/internal/docx/math"
	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/docx/read"
	"github.com/jhnoel/documentdriver/internal/laws"
)

// trackWordFiles is how many corpus documents TestReplaceTrackWordCorpus
// edits, in walk order.
const trackWordFiles = 100

// trackWordNew is the word TestReplaceTrackWordCorpus writes in place of
// another.
const trackWordNew = "Qzxv"

// longText matches text of at least 30 characters between two tags of
// read's markup; word a word of three letters or more in it.
var (
	longText = regexp.MustCompile(`>([^<]{30,})<`)
	word     = regexp.MustCompile(`\pL{3,}`)
	revTag   = regexp.MustCompile(`<(del|ins) [^>]*>(.*?)</(?:del|ins)>`)
	anyTag   = regexp.MustCompile(`<[^>]*>`)
)

// trackWordCorpus is what TestReplaceTrackWordCorpus found on one
// document: paragraphs edited, those the plan applied to, those whose
// tracked change is the word alone, and the paragraphs whose final view
// differs from direct mode's or whose original view differs from the
// input.
type trackWordCorpus struct {
	Edited, Applied, WordOnly int
	Differ                    []string
}

// oneWordEdit returns paragraph markup m with the middle word of its
// first text of 30 characters or more replaced by trackWordNew, and that
// word; ok is false when m has no such text (a word right after "&" is
// part of a character reference, never one).
func oneWordEdit(m string) (edited, old string, ok bool) {
	loc := longText.FindStringSubmatchIndex(m)
	if loc == nil {
		return "", "", false
	}
	text := m[loc[2]:loc[3]]
	var ws [][]int
	for _, w := range word.FindAllStringIndex(text, -1) {
		if w[0] == 0 || text[w[0]-1] != '&' && text[w[0]-1] != '#' {
			ws = append(ws, w)
		}
	}
	if len(ws) < 3 {
		return "", "", false
	}
	w := ws[len(ws)/2]
	at := loc[2] + w[0]
	return m[:at] + trackWordNew + m[at+w[1]-w[0]:], text[w[0]:w[1]], true
}

// viewMarkup is read's markup of the document at path in view ("" for
// the current one).
func viewMarkup(t *testing.T, path, view string) string {
	t.Helper()
	res, err := read.Read(mustRead(t, path), "document", view, read.Options{Equation: math.OMMLToLaTeX})
	if err != nil {
		t.Fatal(err)
	}
	m, _ := res.Object()["markup"].(string)
	return m
}

// TestReplaceTrackWordCorpus (DOCX_CORPUS) changes one word in the middle
// of a long text of every paragraph of the first corpus documents with
// paragraph.replace, tracked, in one plan per document (dropping the
// operations refused for their target): each changed paragraph's final
// view must read as direct mode's result and its original view as the
// input; it counts the paragraphs whose tracked change is that word
// alone (deleted and inserted, nothing else).
func TestReplaceTrackWordCorpus(t *testing.T) {
	dir := os.Getenv("DOCX_CORPUS")
	if dir == "" {
		t.Skip("DOCX_CORPUS is not set")
	}
	paths := scanCorpus(t, "all", dir, func([]byte) bool { return true })
	paths = paths[:min(len(paths), trackWordFiles)]
	results := corpustest.Run(t, inputFiles(t, paths), func(t *testing.T, f corpustest.File, o *trackWordCorpus) {
		b, err := os.ReadFile(f.Path) //nolint:gosec // G304: the corpus the caller named
		if err != nil {
			t.Fatal(err)
		}
		if _, err := model.OpenDocument(b); err != nil {
			return // not a document read takes (an encrypted file)
		}
		ids := markupIDs(t, f.Path)
		orig := paragraphMarkup(t, f.Path, ids)
		edits, words := map[string]string{}, map[string]string{}
		var sent []string
		for _, id := range ids {
			if e, w, ok := oneWordEdit(orig[id]); ok {
				edits[id], words[id] = e, w
				sent = append(sent, id)
			}
		}
		o.Edited = len(sent)
		track, changed, _ := applyDropping(t, f.Path, laws.Track, sent, edits, true)
		if track == "" {
			return
		}
		var applied []string
		for _, id := range sent {
			if changed[id] {
				applied = append(applied, id)
			}
		}
		o.Applied = len(applied)
		direct, dchanged, _ := applyDropping(t, f.Path, laws.Direct, applied, edits, true)
		if direct == "" || len(dchanged) != len(applied) {
			t.Logf("direct mode applies %d of the %d tracked edits", len(dchanged), len(applied))
			return
		}
		_, cur := paragraphElements(viewMarkup(t, track, ""))
		_, final := paragraphElements(viewMarkup(t, track, "final"))
		_, original := paragraphElements(viewMarkup(t, track, "original"))
		_, want := paragraphElements(viewMarkup(t, direct, ""))
		_, input := paragraphElements(viewMarkup(t, f.Path, "original"))
		for _, id := range applied {
			if final[id] != want[id] {
				o.Differ = append(o.Differ, id+" final")
				t.Errorf("%s: final view\n%s\ndirect mode\n%s", id, final[id], want[id])
			}
			if original[id] != input[id] {
				o.Differ = append(o.Differ, id+" original")
				t.Errorf("%s: original view\n%s\ninput\n%s", id, original[id], input[id])
			}
			var del, ins string
			for _, m := range revTag.FindAllStringSubmatch(cur[id], -1) {
				text := anyTag.ReplaceAllString(m[2], "")
				if m[1] == "del" {
					del += text
				} else {
					ins += text
				}
			}
			if del == words[id] && ins == trackWordNew {
				o.WordOnly++
			} else {
				t.Logf("%s: deleted %q, inserted %q for %q", id, del, ins, words[id])
			}
		}
	})
	files, edited, applied, wordOnly, differ := 0, 0, 0, 0, 0
	for _, r := range results {
		files++
		edited += r.Value.Edited
		applied += r.Value.Applied
		wordOnly += r.Value.WordOnly
		differ += len(r.Value.Differ)
	}
	t.Logf("%d documents, %d paragraphs given a one-word change, %d applied tracked, %d of them recorded as that word alone, %d views differing",
		files, edited, applied, wordOnly, differ)
}
