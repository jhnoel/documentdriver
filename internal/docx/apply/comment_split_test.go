package apply

import (
	"bytes"
	"os"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/docx/ops"
)

// splitBody is a document whose paragraphs comment.add has to split
// runs in: several runs, runs of different formatting, and a run that
// holds a w:lastRenderedPageBreak before its text (as Word saves the
// first run of a page), with a last paragraph that takes the comment
// making the comment parts.
const splitBody = `<w:p w14:paraId="0000000A"><w:r><w:t xml:space="preserve">Alpha one </w:t></w:r><w:r><w:rPr><w:b/></w:rPr><w:t>two</w:t></w:r><w:r><w:t xml:space="preserve"> three</w:t></w:r></w:p>` +
	`<w:p w14:paraId="0000000B"><w:r><w:t>Plain words here</w:t></w:r></w:p>` +
	`<w:p w14:paraId="0000000C"><w:r><w:lastRenderedPageBreak/><w:t>Page start text</w:t></w:r><w:r><w:rPr><w:i/></w:rPr><w:t xml:space="preserve"> more</w:t></w:r></w:p>` +
	`<w:p w14:paraId="0000000D"><w:r><w:t>Seed</w:t></w:r></w:p>`

// commentedFixture writes splitBody with one comment already on the
// last paragraph, so all four comment parts exist and a comment added
// and deleted again needs no part made.
func commentedFixture(t *testing.T) string {
	t.Helper()
	path := writeDocx(t, splitBody)
	r := commit(t, path, planOf(t, path, "direct", &ops.CommentAdd{At: "0000000D", Text: "seed"}))
	if r.Outcome != Committed {
		t.Fatalf("seed comment: %s %+v", r.Outcome, r.Diagnostic)
	}
	return path
}

// splitRows are the anchors comment.add is asked for: the whole of a
// paragraph of several runs, a word inside one run, a range across runs
// of different formatting, and ranges touching a run that holds a
// w:lastRenderedPageBreak.
var splitRows = []struct {
	name string
	add  ops.CommentAdd
}{
	{"whole paragraph", ops.CommentAdd{At: "0000000A", Text: "c"}},
	{"word", ops.CommentAdd{At: "0000000B", Select: new("words"), Text: "c"}},
	{"across formatting", ops.CommentAdd{At: "0000000A", Select: new("one two th"), Text: "c"}},
	{"page break whole", ops.CommentAdd{At: "0000000C", Text: "c"}},
	{"page break word", ops.CommentAdd{At: "0000000C", Select: new("start"), Text: "c"}},
	{"page break across", ops.CommentAdd{At: "0000000C", Select: new("text mo"), Text: "c"}},
}

// TestCommentAddDeleteWritesNothing: comment.add then comment.delete of
// that comment in one plan is a no-op (rulings R2): the runs comment.add
// split are put back as the input had them, parts is [] and the file is
// not written. Both change modes; comments are not tracked.
func TestCommentAddDeleteWritesNothing(t *testing.T) {
	for _, c := range splitRows {
		for _, mode := range []string{"track", "direct"} {
			path := commentedFixture(t)
			before, err := os.ReadFile(path) //nolint:gosec // G304: the test's own copy
			if err != nil {
				t.Fatal(err)
			}
			add := c.add
			r := commit(t, path, planOf(t, path, mode, &add, &ops.CommentDelete{At: "comment:1"}))
			if r.Outcome != Committed {
				t.Errorf("%s %s: %s %+v", c.name, mode, r.Outcome, r.Diagnostic)
				continue
			}
			if len(r.Parts) != 0 || len(r.Changed) != 0 || len(r.Deleted) != 0 {
				t.Errorf("%s %s: not a no-op: parts %v changed %v deleted %v", c.name, mode, r.Parts, r.Changed, r.Deleted)
			}
			after, err := os.ReadFile(path) //nolint:gosec // G304: the test's own copy
			if err != nil {
				t.Fatal(err)
			}
			if !bytes.Equal(before, after) {
				t.Errorf("%s %s: the file was written; document.xml now %s", c.name, mode, partOf(t, path, "word/document.xml"))
			}
		}
	}
}

// TestCommentAddStillSplits: comment.add alone still splits the runs
// its anchor needs, so its markers stand at the selection's edges; and
// a later op of the plan that changes the paragraph keeps the split
// (only a paragraph back to what comment.add left is restored).
func TestCommentAddStillSplits(t *testing.T) {
	for _, c := range []struct {
		name string
		add  ops.CommentAdd
		want string
	}{
		{"word", ops.CommentAdd{At: "0000000B", Select: new("words"), Text: "c"},
			`<w:r><w:t xml:space="preserve">Plain </w:t></w:r><w:commentRangeStart w:id="1"/><w:r><w:t>words</w:t></w:r><w:commentRangeEnd w:id="1"/>`},
		{"page break word", ops.CommentAdd{At: "0000000C", Select: new("start"), Text: "c"},
			`<w:commentRangeStart w:id="1"/><w:r><w:t>start</w:t></w:r><w:commentRangeEnd w:id="1"/>`},
	} {
		for _, mode := range []string{"track", "direct"} {
			path := commentedFixture(t)
			add := c.add
			r := commit(t, path, planOf(t, path, mode, &add))
			if r.Outcome != Committed {
				t.Fatalf("%s %s: %s %+v", c.name, mode, r.Outcome, r.Diagnostic)
			}
			if doc := partOf(t, path, "word/document.xml"); !strings.Contains(doc, c.want) {
				t.Errorf("%s %s: anchor not split as needed; document.xml %s", c.name, mode, doc)
			}
		}
	}
}

// TestCommentAddDeleteThenEditKeeps: when an op after the add changes
// the paragraph, or one before the add did, the plan writes that change:
// only a paragraph the plan had not changed before the add, and finds
// as the add's split left it, is restored.
func TestCommentAddDeleteThenEditKeeps(t *testing.T) {
	add := func() ops.Spec { return &ops.CommentAdd{At: "0000000B", Select: new("words"), Text: "c"} }
	insert := func() ops.Spec { return &ops.InsertText{At: "0000000B", Position: "after", With: new("!")} }
	del := func() ops.Spec { return &ops.CommentDelete{At: "comment:1"} }
	for _, c := range []struct {
		name  string
		specs []ops.Spec
	}{
		{"edit between", []ops.Spec{add(), insert(), del()}},
		{"edit before", []ops.Spec{insert(), add(), del()}},
	} {
		for _, mode := range []string{"track", "direct"} {
			path := commentedFixture(t)
			r := commit(t, path, planOf(t, path, mode, c.specs...))
			if r.Outcome != Committed {
				t.Fatalf("%s %s: %s %+v", c.name, mode, r.Outcome, r.Diagnostic)
			}
			if len(r.Parts) == 0 {
				t.Errorf("%s %s: an edit was dropped: parts []", c.name, mode)
			}
			if doc := partOf(t, path, "word/document.xml"); !strings.Contains(doc, "<w:t>!</w:t>") || strings.Contains(doc, `w:id="1"/>`) {
				t.Errorf("%s %s: document.xml %s", c.name, mode, doc)
			}
		}
	}
}

// TestCommentUnsplitKeepsTextBox: a split run that holds a text box is
// not restored, since its paragraphs are addressed by node: an edit of
// the text box paragraph after the comment is added and deleted again
// still lands.
func TestCommentUnsplitKeepsTextBox(t *testing.T) {
	const box = `<w:p w14:paraId="0000000A"><w:r><w:t xml:space="preserve">box </w:t>` +
		`<w:pict xmlns:v="urn:schemas-microsoft-com:vml"><v:shape><v:textbox><w:txbxContent>` +
		`<w:p w14:paraId="0000000E"><w:r><w:t>inner</w:t></w:r></w:p>` +
		`</w:txbxContent></v:textbox></v:shape></w:pict><w:t>tail</w:t></w:r></w:p>` +
		`<w:p w14:paraId="0000000D"><w:r><w:t>Seed</w:t></w:r></w:p>`
	for _, mode := range []string{"track", "direct"} {
		path := writeDocx(t, box)
		r := commit(t, path, planOf(t, path, "direct", &ops.CommentAdd{At: "0000000D", Text: "seed"}))
		if r.Outcome != Committed {
			t.Fatalf("seed comment: %s %+v", r.Outcome, r.Diagnostic)
		}
		r = commit(t, path, planOf(t, path, mode,
			&ops.CommentAdd{At: "0000000A", Select: new("box"), Text: "c"},
			&ops.CommentDelete{At: "comment:1"},
			&ops.ReplaceText{At: "0000000E", Select: "inner", With: "outer"}))
		if r.Outcome != Committed {
			t.Fatalf("%s: %s %+v", mode, r.Outcome, r.Diagnostic)
		}
		if doc := partOf(t, path, "word/document.xml"); !strings.Contains(doc, "outer") {
			t.Errorf("%s: the text box edit was lost: %s", mode, doc)
		}
	}
}
