package apply

import (
	"os"
	"path/filepath"
	"testing"

	"github.com/jhnoel/documentdriver/internal/docx/create"
	"github.com/jhnoel/documentdriver/internal/docx/read"
	"github.com/jhnoel/documentdriver/internal/laws"
)

// foldText is the paragraph of the case-folding rows (ruling B51): a
// Greek word ending in a capital sigma, a capital I with a dot above, an
// i, a sharp s and a capitalised ASCII word.
const foldText = "ΟΔΟΣ … İi ß Word"

// TestFindIgnoreCaseFolds: find --ignore-case uses simple Unicode case
// folding (casefold.Simple), the rule xlsx and vsdx find use (ruling
// B51, contract §8): "οδοσ" finds ΟΔΟΣ (σ, ς and Σ fold together); an i
// with a combining dot does not match İ (which folds only with itself);
// "ss" does not match ß; without the flag the match is exact; and the
// text a hit reports is the stored text, so text.replace with it as
// select applies.
func TestFindIgnoreCaseFolds(t *testing.T) {
	doc, err := create.Build(`<p>` + foldText + `</p>`)
	if err != nil {
		t.Fatal(err)
	}
	src := filepath.Join(t.TempDir(), "fold.docx")
	if err := os.WriteFile(src, doc, 0o600); err != nil {
		t.Fatal(err)
	}
	find := func(query string, ignore bool) []read.Object {
		t.Helper()
		r, err := read.Find(doc, query, ignore, "markup", read.Options{})
		if err != nil {
			t.Fatalf("find %q: %v", query, err)
		}
		var out []read.Object
		for _, m := range r.Value["matches"].([]any) {
			out = append(out, m.(read.Object))
		}
		return out
	}
	for _, c := range []struct {
		query  string
		ignore bool
		want   int
	}{
		{"οδοσ", true, 1},
		{"οδος", true, 1},
		{"i\u0307", true, 0}, // i and a combining dot above: U+0130 folds only with itself
		{"ss", true, 0},
		{"SS", true, 0},
		{"ẞ", true, 1}, // capital sharp s folds with ß (one rune to one rune)
		{"I", true, 1},
		{"wORD", true, 1}, // the text is folded too, not only the query
		{"word", false, 0},
		{"ΟΔΟΣ", false, 1},
		{"οδος", false, 0},
		{"οδοσ", false, 0},
	} {
		if got := len(find(c.query, c.ignore)); got != c.want {
			t.Errorf("find %q ignore=%v: %d matches, want %d", c.query, c.ignore, got, c.want)
		}
	}
	hits := find("οδοσ", true)
	if len(hits) != 1 {
		t.Fatalf("find οδοσ --ignore-case: %v", hits)
	}
	text, _ := hits[0]["text"].(string)
	id, _ := hits[0]["id"].(string)
	if text != foldText {
		t.Fatalf("hit text %q, want the stored text %q", text, foldText)
	}
	for _, mode := range []string{laws.Direct, laws.Track} {
		out := filepath.Join(t.TempDir(), "out.docx")
		if err := runPlan(laws.Private(t, src), out, mode, `[{"op":"text.replace","at":"`+id+`","select":"`+text+`","with":"ZQX"}]`); err != nil {
			t.Errorf("%s: text.replace with the hit's text as select: %v", mode, err)
			continue
		}
		if after := findIn(t, out, "ZQX", "final"); len(after) != 1 || after[0].id != id {
			t.Errorf("%s: after text.replace find ZQX gives %+v", mode, after)
		}
	}
}
