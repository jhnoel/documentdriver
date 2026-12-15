package apply

import (
	"slices"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/docx/math"
	"github.com/jhnoel/documentdriver/internal/docx/ops"
	"github.com/jhnoel/documentdriver/internal/docx/read"
	"github.com/jhnoel/documentdriver/internal/laws"
)

// selectionPairs returns the document read's selections.paragraphs of
// the docx at path in view, as "at|selectable text".
func selectionPairs(t *testing.T, path, view string) []string {
	t.Helper()
	r, err := read.Read(mustRead(t, path), "document", view, read.Options{Equation: math.OMMLToLaTeX})
	if err != nil {
		t.Fatal(err)
	}
	sel, _ := r.Value["selections"].(read.Object)
	var out []string
	ps, _ := sel["paragraphs"].([]any)
	for _, p := range ps {
		pair := p.([]any)
		out = append(out, pair[0].(string)+"|"+pair[1].(string))
	}
	return out
}

// TestSelectionsStories (hunt 4, finding 7): read's selections.paragraphs
// lists the ambiguous paragraphs of the footnotes, endnotes, headers and
// footers read shows with addresses, after the body's and in find's
// order, with the same selectable text find gives: a note's first
// paragraph (its mark a placeholder) and a story paragraph holding a
// revision are listed, a plain one is not. A pair taken from the list
// selects in text.replace (in track mode: direct mode refuses a select
// over pending tracked changes).
func TestSelectionsStories(t *testing.T) {
	notes := storyNotesDoc(t)
	sections := writeFixture(t, "sections.docx")
	for _, c := range []struct {
		name, path string
		query      string // find's query for the story paragraphs expected
		stories    []string
	}{
		{"notes", notes, "needle", []string{"footnote|￼ Foot needle one.", "endnote|￼ End needle."}},
		{"headers", sections, "header", []string{"header|Default header one (revised)"}},
	} {
		want := map[string]string{} // id -> story|text of the expected story pairs
		var order []string
		for _, m := range findIn(t, c.path, c.query, "") {
			text := m.text
			if m.hasSelectable {
				text = m.selectable
			}
			if slices.Contains(c.stories, m.story+"|"+text) {
				want[m.id] = text
				order = append(order, m.id+"|"+text)
			}
		}
		if len(order) != len(c.stories) {
			t.Fatalf("%s: find gives %v of %v", c.name, order, c.stories)
		}
		got := selectionPairs(t, c.path, "")
		var stories []string
		for _, g := range got {
			for id := range want {
				if strings.HasPrefix(g, id+"|") {
					stories = append(stories, g)
				}
			}
		}
		if !slices.Equal(stories, order) {
			t.Errorf("%s: selections\n%q\nwant the story pairs\n%q", c.name, got, order)
		}
		body := map[string]bool{}
		for _, m := range findIn(t, c.path, "", "") {
			if m.story == "" {
				body[m.id] = true
			}
		}
		story := false
		for _, g := range got {
			id, _, _ := strings.Cut(g, "|")
			if body[id] && story {
				t.Errorf("%s: body pair %q after a story pair: %q", c.name, g, got)
			}
			story = story || !body[id]
		}
		for _, pair := range order {
			id, text, _ := strings.Cut(pair, "|")
			path := laws.Private(t, c.path)
			r := commit(t, path, planOf(t, path, laws.Track, &ops.ReplaceText{At: ops.ParagraphAddress(id), Select: text, With: text + "!"}))
			if r.Outcome != Committed {
				t.Errorf("%s: select %q at %s: %s %+v", c.name, text, id, r.Outcome, r.Diagnostic)
			}
		}
	}
}
