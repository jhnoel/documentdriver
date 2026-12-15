package apply

import (
	"os"
	"path/filepath"
	"slices"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/docx/create"
	"github.com/jhnoel/documentdriver/internal/docx/math"
	"github.com/jhnoel/documentdriver/internal/docx/read"
	"github.com/jhnoel/documentdriver/internal/laws"
)

// findMatch is one match of docx find as the tests check it.
type findMatch struct {
	story, id, text, selectable string
	hasSelectable, hasIndex     bool
}

// findIn runs docx find on the document at path.
func findIn(t *testing.T, path, query, view string) []findMatch {
	t.Helper()
	b, err := os.ReadFile(path) //nolint:gosec // G304: the test's own copy
	if err != nil {
		t.Fatal(err)
	}
	r, err := read.Find(b, query, false, view, read.Options{Equation: math.OMMLToLaTeX})
	if err != nil {
		t.Fatal(err)
	}
	var out []findMatch
	for _, m := range r.Value["matches"].([]any) {
		o := m.(read.Object)
		f := findMatch{}
		f.story, _ = o["story"].(string)
		f.id, _ = o["id"].(string)
		f.text, _ = o["text"].(string)
		f.selectable, f.hasSelectable = o["selectable_text"].(string)
		_, f.hasIndex = o["index"]
		out = append(out, f)
	}
	return out
}

// storyNotesDoc writes a document create made from read's markup: a body
// paragraph, a footnote of a paragraph, a table and a paragraph, and an
// endnote, each holding "needle"; it returns its path.
func storyNotesDoc(t *testing.T) string {
	t.Helper()
	mark := func(n string) string { return `<opaque data-ref="opaque:` + n + `" data-kind="note-mark"></opaque>` }
	out, err := create.Build(`<p>Body needle here<sup data-note="footnote" data-note-id="1"><a>1</a></sup> and<sup data-note="endnote" data-note-id="1"><a>i</a></sup>.</p>` +
		`<aside data-notes="footnote"><div data-note-body="footnote" data-note-id="1"><p data-style="FootnoteText">` + mark("1") + ` Foot needle one.</p>` +
		`<table><tr><td>Cell needle</td></tr></table><p>Foot needle after.</p></div></aside>` +
		`<aside data-notes="endnote"><div data-note-body="endnote" data-note-id="1"><p data-style="EndnoteText">` + mark("2") + ` End needle.</p></div></aside>`)
	if err != nil {
		t.Fatal(err)
	}
	path := filepath.Join(t.TempDir(), "notes.docx")
	if err := os.WriteFile(path, out, 0o600); err != nil {
		t.Fatal(err)
	}
	return path
}

// TestFindStories: find searches the paragraphs read shows with
// addresses in headers, footers, footnotes and endnotes (note tables
// included), after the body's matches: the body first, then the headers
// and footers in section order, then the footnotes and endnotes. A story
// match has its story and id and no body index, and text.replace applies
// at its id in both modes, after which find shows the new text there.
func TestFindStories(t *testing.T) {
	notes := storyNotesDoc(t)
	sections := writeFixture(t, "sections.docx")
	for _, c := range []struct {
		name, path, query string
		want              []string // story and text of each match
	}{
		{"notes", notes, "needle", []string{
			"|Body needle here\uFFFC and\uFFFC.",
			"footnote|\uFFFC Foot needle one.", "footnote|Cell needle", "footnote|Foot needle after.",
			"endnote|\uFFFC End needle.",
		}},
		{"headers", sections, "header", []string{
			"header|Default header one (revised)", "header|First page header",
			"header|Section three header", "header|Even header",
		}},
		{"footer", sections, "Page", []string{"footer|Page 1"}},
	} {
		got := findIn(t, c.path, c.query, "")
		var shown []string
		for _, m := range got {
			shown = append(shown, m.story+"|"+m.text)
			if (m.story == "") != m.hasIndex {
				t.Errorf("%s: match %+v: a body match has an index, a story match none", c.name, m)
			}
		}
		if !slices.Equal(shown, c.want) {
			t.Errorf("%s: find %q gives\n%q\nwant\n%q", c.name, c.query, shown, c.want)
			continue
		}
		for _, m := range got {
			if m.id == "" {
				t.Errorf("%s: match %+v has no id", c.name, m)
				continue
			}
			sel := m.text
			if m.hasSelectable {
				sel = m.selectable
			}
			word := c.query
			if !strings.Contains(sel, word) {
				t.Fatalf("%s: selectable text %q holds no %q", c.name, sel, word)
			}
			for _, mode := range []string{laws.Direct, laws.Track} {
				out := filepath.Join(t.TempDir(), "out.docx")
				if err := runPlan(laws.Private(t, c.path), out, mode, `[{"op":"text.replace","at":"`+m.id+`","select":"`+word+`","with":"ZQX"}]`); err != nil {
					t.Errorf("%s %s: text.replace at %s: %v", c.name, mode, m.id, err)
					continue
				}
				after := findIn(t, out, "ZQX", "final")
				if len(after) != 1 || after[0].id != m.id || after[0].story != m.story {
					t.Errorf("%s %s: after text.replace at %s find ZQX gives %+v", c.name, mode, m.id, after)
				}
			}
		}
	}
}

// TestFindStoryViews: a tracked change in a note paragraph is searched
// in each view as the same change in a body paragraph is: the text in
// the view matched, the selectable (final) text given where it differs.
func TestFindStoryViews(t *testing.T) {
	src := storyNotesDoc(t)
	body := findIn(t, src, "Body", "")
	note := findIn(t, src, "Foot needle after", "")
	if len(body) != 1 || len(note) != 1 {
		t.Fatalf("body %+v note %+v", body, note)
	}
	tracked := filepath.Join(t.TempDir(), "tracked.docx")
	if err := runPlan(src, tracked, laws.Track, `[{"op":"text.replace","at":"`+body[0].id+`","select":"needle","with":"pin"},`+
		`{"op":"text.replace","at":"`+note[0].id+`","select":"needle","with":"pin"}]`); err != nil {
		t.Fatal(err)
	}
	for _, view := range []string{"markup", "final", "original"} {
		for _, q := range []string{"needle", "pin"} {
			var b, n *findMatch
			for _, m := range findIn(t, tracked, q, view) {
				switch m.id {
				case body[0].id:
					b = &m
				case note[0].id:
					n = &m
				}
			}
			if (b == nil) != (n == nil) {
				t.Errorf("%s %q: body match %+v, note match %+v", view, q, b, n)
				continue
			}
			if b == nil {
				continue
			}
			if b.hasSelectable != n.hasSelectable || !strings.Contains(n.text, "Foot") || n.hasSelectable && !strings.Contains(n.selectable, "Foot pin after") {
				t.Errorf("%s %q: note match %+v is not the body's %+v", view, q, n, b)
			}
		}
	}
}
