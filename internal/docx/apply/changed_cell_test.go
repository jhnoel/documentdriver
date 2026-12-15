package apply

import (
	"os"
	"path/filepath"
	"regexp"
	"slices"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/docx/create"
	"github.com/jhnoel/documentdriver/internal/laws"
)

// cellsDoc writes a document create made with a table whose cells hold
// a paragraph, two paragraphs, a list and a nested table, and returns
// its path.
func cellsDoc(t *testing.T) string {
	t.Helper()
	out, err := create.Build(`<p>Intro</p><table><tr><td><p>A1</p></td><td><p>B1 first</p><p>B1 second</p></td></tr>` +
		`<tr><td><ul><li>item one</li><li>item two</li></ul></td><td><table><tr><td><p>inner</p></td></tr></table></td></tr></table><p>Outro</p>`)
	if err != nil {
		t.Fatal(err)
	}
	path := filepath.Join(t.TempDir(), "cells.docx")
	if err := os.WriteFile(path, out, 0o600); err != nil {
		t.Fatal(err)
	}
	return path
}

// idOf is the id of the paragraph read shows with text, in the markup m.
func idOf(t *testing.T, m, text string) string {
	t.Helper()
	g := regexp.MustCompile(`<p id="([0-9A-F]{8})"[^>]*>` + regexp.QuoteMeta(text) + `</p>`).FindStringSubmatch(m)
	if g == nil {
		t.Fatalf("no paragraph %q in\n%s", text, m)
	}
	return g[1]
}

// TestChangedCellParagraph: changed lists a paragraph in a table cell
// with the smallest block read shows that holds it (the paragraph, or
// the list it is an item of), as read shows it, never the whole table;
// a paragraph of a nested table likewise. Only the edited paragraphs are
// listed, in both modes.
func TestChangedCellParagraph(t *testing.T) {
	src := cellsDoc(t)
	m := readMarkup(t, src)
	cases := []struct {
		text, with, open string
	}{
		{"A1", "A1x", "<p "},
		{"B1 second", "B1 secondx", "<p "},
		{"item two", "item twox", "<ul"},
		{"inner", "innerx", "<p "},
		{"Intro", "Introx", "<p "},
	}
	for _, c := range cases {
		id := idOf(t, m, c.text)
		for _, mode := range []string{laws.Direct, laws.Track} {
			path := laws.Private(t, src)
			r := commit(t, path, opsText(t, path, mode, `[{"op":"text.insert","at":"`+id+`","position":"after","with":"x"}]`))
			if r.Outcome != Committed {
				t.Fatalf("%s %s: %s %+v", c.text, mode, r.Outcome, r.Diagnostic)
			}
			if !slices.Equal(r.Changed, []string{id}) {
				t.Errorf("%s %s: changed %v, want [%s]", c.text, mode, r.Changed, id)
			}
			got := r.Markup[id]
			if !strings.HasPrefix(got, c.open) || strings.Contains(got, "<table") || !strings.Contains(got, `id="`+id+`"`) {
				t.Errorf("%s %s: changed markup is not the block holding the paragraph:\n%s", c.text, mode, got)
			}
			if after := readMarkup(t, path); !strings.Contains(after, got) {
				t.Errorf("%s %s: changed markup is not what read shows:\n%s\nread:\n%s", c.text, mode, got, after)
			}
		}
	}
}

// TestChangedLeavesStoredIDsOut: a plan on a document whose paragraphs
// have no stored ids writes them all (section 6), but changed lists only
// the paragraph the plan edited.
func TestChangedLeavesStoredIDsOut(t *testing.T) {
	src := headerDocx(t)
	ids := bodyParagraphIDs(t, src)
	if len(ids) < 2 {
		t.Fatalf("ids %v", ids)
	}
	for _, mode := range []string{laws.Direct, laws.Track} {
		path := laws.Private(t, src)
		r := commit(t, path, opsText(t, path, mode, `[{"op":"text.insert","at":"`+ids[1]+`","position":"after","with":"x"}]`))
		if r.Outcome != Committed {
			t.Fatalf("%s: %s %+v", mode, r.Outcome, r.Diagnostic)
		}
		if !slices.Equal(r.Changed, []string{ids[1]}) {
			t.Errorf("%s: changed %v, want [%s]", mode, r.Changed, ids[1])
		}
		if !strings.Contains(mainXML(t, path), `w14:paraId="`+ids[0]+`"`) {
			t.Errorf("%s: the unedited paragraph's id was not stored", mode)
		}
	}
}
