package apply

import (
	"os"
	"path/filepath"
	"slices"
	"testing"

	"github.com/jhnoel/documentdriver/internal/corpustest"
	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/docx/ops"
	"github.com/jhnoel/documentdriver/internal/docx/read"
)

// selectableBody is testTrackChangesDeletedParagraphMark in small: 11's
// mark is a tracked deletion, so the final view joins it into 12; 21 has
// no revision.
const selectableBody = `<w:p w14:paraId="00000011"><w:pPr><w:rPr><w:del w:id="1" w:author="A" w:date="2020-01-01T00:00:00Z"/></w:rPr></w:pPr><w:r><w:t>The monkey is the master.</w:t></w:r></w:p>` +
	`<w:p w14:paraId="00000012"><w:r><w:t>Basketball is a nice sport.</w:t></w:r></w:p>` +
	`<w:p w14:paraId="00000021"><w:r><w:t>tail</w:t></w:r></w:p>`

// findOne runs find and returns its only hit and its notes.
func findOne(t *testing.T, b []byte, query, v string) (read.Object, []model.Note) {
	t.Helper()
	f, err := read.Find(b, query, false, v, read.Options{})
	if err != nil {
		t.Fatalf("find %q --view %s: %v", query, v, err)
	}
	hits := f.Value["matches"].([]any)
	if len(hits) != 1 {
		t.Fatalf("find %q --view %s: %d hits, want 1", query, v, len(hits))
	}
	return hits[0].(read.Object), f.Notes
}

// TestFindSelectableText is ruling B77's rows: find gives
// selectable_text whenever the text it shows differs from the
// paragraph's own current text, in any view. A final hit whose text the
// view joins in from a paragraph with a deleted mark has the surviving
// paragraph's own text there (without the joined text) and the note
// naming the other paragraph, also when the query matches only the
// survivor's own text; that selectable_text, as select at the hit's id,
// matches; a paragraph with no revision has none in any view. With
// DOCX_CORPUS set, the same on testTrackChangesDeletedParagraphMark.
func TestFindSelectableText(t *testing.T) {
	path := writeDocx(t, selectableBody)
	b, err := os.ReadFile(path) //nolint:gosec // the test's own copy
	if err != nil {
		t.Fatal(err)
	}
	checkJoined(t, path, b, "00000012", "00000011")
	for _, v := range []string{"markup", "final", "original"} {
		hit, _ := findOne(t, b, "tail", v)
		if _, ok := hit["selectable_text"]; ok {
			t.Errorf("find tail --view %s: selectable_text %q on a paragraph with no revision", v, hit["selectable_text"])
		}
	}
	corpus := corpustest.Dir(t, "DOCX_CORPUS")
	if corpus == "" {
		return
	}
	src := filepath.Join(corpus, "ooxmlexport", "testTrackChangesDeletedParagraphMark.docx")
	b, err = os.ReadFile(src) //nolint:gosec // a corpus file
	if err != nil {
		t.Fatal(err)
	}
	dst := filepath.Join(t.TempDir(), "in.docx")
	if err := os.WriteFile(dst, b, 0o600); err != nil {
		t.Fatal(err)
	}
	checkJoined(t, dst, b, "192C2452", "65728061")
}

// checkJoined checks B77's rows on the document b (at path): its final
// view joins paragraph from, "The monkey is the master.", into at,
// "Basketball is a nice sport.".
func checkJoined(t *testing.T, path string, b []byte, at, from string) {
	t.Helper()
	const own = "Basketball is a nice sport."
	note := model.Note{At: at, Reason: "part of this text is in paragraph " + from + " in the document as plans address it (its paragraph mark is a tracked deletion)"}
	for _, c := range []struct {
		query string
		notes []model.Note
	}{
		{"monkey", []model.Note{note}},
		{"Basketball", nil},
	} {
		hit, notes := findOne(t, b, c.query, "final")
		if hit["id"] != at || hit["text"] != "The monkey is the master."+own || hit["selectable_text"] != own {
			t.Errorf("find %q --view final: %v, want id %s, the joined text and selectable_text %q", c.query, hit, at, own)
		}
		if !slices.Equal(notes, c.notes) {
			t.Errorf("find %q --view final: notes %v, want %v", c.query, notes, c.notes)
		}
	}
	hit, _ := findOne(t, b, "Basketball", "final")
	sel, _ := hit["selectable_text"].(string)
	c := commit(t, path, planOf(t, path, "direct", &ops.ReplaceText{At: ops.ParagraphAddress(at), Select: sel, With: "Football is a nice sport."}))
	if c.Outcome != Committed || len(c.Parts) == 0 {
		t.Errorf("text.replace with selectable_text %q as select at %s: %s %+v", sel, at, c.Outcome, c.Diagnostic)
	}
}
