package apply

import (
	"maps"
	"os"
	"slices"
	"strconv"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/corpustest"
	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/laws"
)

// identityCorpusFiles is how many corpus documents
// TestReplaceIdentityTrackCorpus sends back, in walk order.
const identityCorpusFiles = 200

// identityCorpus is what TestReplaceIdentityTrackCorpus found on one
// document: paragraphs sent back, refused (by code, path and message
// head), and those each mode reported changed.
type identityCorpus struct {
	Paragraphs, Refused int
	Why                 []string
	Direct, Track       map[string]bool
	Markup              map[string]string
}

// changedBy reviews one plan of a paragraph.replace of each of ids with
// read's own markup in mode on a copy of path, dropping the operations
// refused for their target until the rest apply; it returns the
// paragraphs the result lists as changed and the refusals.
func changedBy(t *testing.T, path, mode string, ids []string, markup map[string]string) (map[string]bool, []string) {
	t.Helper()
	_, changed, why := applyDropping(t, path, mode, ids, markup, false)
	return changed, why
}

// applyDropping applies one plan of a paragraph.replace of each of ids
// with markup[id] in mode to a copy of path, dropping the operations
// refused for their target until the rest apply, and commits it when
// write is set (else reviews it only); it returns the copy ("" when
// every operation was refused or the plan failed), the paragraphs the
// result lists as changed and the refusals.
func applyDropping(t *testing.T, path, mode string, ids []string, markup map[string]string, write bool) (string, map[string]bool, []string) {
	t.Helper()
	return applyOpsDropping(t, path, mode, ids, func(id string) string {
		op := replaceOp(id, markup[id])
		return op[1 : len(op)-1]
	}, write)
}

// applyOpsDropping is applyDropping of the operation opOf gives each of
// ids (one JSON object).
func applyOpsDropping(t *testing.T, path, mode string, ids []string, opOf func(id string) string, write bool) (string, map[string]bool, []string) {
	t.Helper()
	var why []string
	for len(ids) > 0 {
		var ops []string
		for _, id := range ids {
			ops = append(ops, opOf(id))
		}
		p := laws.Private(t, path)
		r, err := runText(p, opsText(t, p, mode, "["+strings.Join(ops, ",")+"]"), Options{View: viewOpt})
		if err != nil {
			t.Fatal(err)
		}
		if r.Outcome == Previewed && write {
			text := opsText(t, p, mode, "["+strings.Join(ops, ",")+"]")
			if r, err = runText(p, text, Options{Commit: r.PreviewKey, Now: "2026-01-01T00:00:00Z", View: viewOpt}); err != nil {
				t.Fatal(err)
			}
		}
		if r.Outcome != Rejected {
			out := map[string]bool{}
			for _, id := range r.Changed {
				out[id] = true
			}
			return p, out, why
		}
		k := -1
		if rest, ok := strings.CutPrefix(r.Diagnostic.Path, "ops["); ok {
			if n, _, ok := strings.Cut(rest, "]"); ok {
				k, _ = strconv.Atoi(n) //nolint:errcheck // -1 below when it is no index
			}
		}
		if k < 0 || k >= len(ids) {
			t.Errorf("%s: a refusal not at one operation: %+v", mode, r.Diagnostic)
			return "", nil, why
		}
		msg := r.Diagnostic.Message
		why = append(why, r.Diagnostic.Code+" "+strings.TrimPrefix(r.Diagnostic.Path, "ops["+strconv.Itoa(k)+"]")+" "+msgParaIDs.ReplaceAllString(msg[:min(len(msg), 60)], "P"))
		ids = slices.Delete(slices.Clone(ids), k, k+1)
	}
	return "", map[string]bool{}, why
}

// TestReplaceIdentityTrackCorpus (DOCX_CORPUS) sends every paragraph read
// shows (body, cells, headers, footers) of the first corpus documents
// back with paragraph.replace and read's own markup, in both modes: a
// paragraph track mode reports changed must be one direct mode reports
// changed too (direct mode's own writes are a known round-trip loss of
// read's markup, counted, not judged here).
func TestReplaceIdentityTrackCorpus(t *testing.T) {
	dir := os.Getenv("DOCX_CORPUS")
	if dir == "" {
		t.Skip("DOCX_CORPUS is not set")
	}
	paths := scanCorpus(t, "all", dir, func([]byte) bool { return true })
	paths = paths[:min(len(paths), identityCorpusFiles)]
	results := corpustest.Run(t, inputFiles(t, paths), func(t *testing.T, f corpustest.File, o *identityCorpus) {
		b, err := os.ReadFile(f.Path) //nolint:gosec // G304: the corpus the caller named
		if err != nil {
			t.Fatal(err)
		}
		if _, err := model.OpenDocument(b); err != nil {
			return // not a document read takes (an encrypted file)
		}
		ids := markupIDs(t, f.Path)
		markup := paragraphMarkup(t, f.Path, ids)
		var sent []string
		for _, id := range ids {
			if _, ok := markup[id]; ok {
				sent = append(sent, id)
			}
		}
		o.Paragraphs = len(sent)
		var why []string
		o.Direct, why = changedBy(t, f.Path, laws.Direct, sent, markup)
		o.Track, o.Why = changedBy(t, f.Path, laws.Track, sent, markup)
		o.Refused = len(o.Why)
		if len(why) != len(o.Why) {
			t.Logf("refusals differ: direct %v, track %v", why, o.Why)
		}
		o.Markup = map[string]string{}
		for id := range o.Track {
			if !o.Direct[id] {
				o.Markup[id] = markup[id]
				t.Errorf("%s: a no-op directly, changed in track mode: %s", id, markup[id])
			}
		}
	})
	files, paras, refused, direct, track, trackOnly := 0, 0, 0, 0, 0, 0
	why := map[string]int{}
	for _, r := range results {
		v := r.Value
		files++
		paras += v.Paragraphs
		refused += v.Refused
		direct += len(v.Direct)
		track += len(v.Track)
		trackOnly += len(v.Markup)
		for _, w := range v.Why {
			why[w]++
		}
	}
	t.Logf("%d documents, %d paragraphs sent back as read shows them, %d refused for their target; changed: direct %d, track %d, track only %d; no-op in track %d",
		files, paras, refused, direct, track, trackOnly, paras-refused-track)
	for _, k := range slices.Sorted(maps.Keys(why)) {
		t.Logf("  %4d %s", why[k], k)
	}
}
