package read

import (
	"encoding/json"
	"os"
	"testing"

	"github.com/jhnoel/documentdriver/internal/vsdx/vsdxtest"
)

// commentsXML is a Comments element as the pinned visio.xsd defines it
// (Comments_Type: AuthorList, CommentList), placed last in
// document.xml.
const commentsXML = `<Comments><AuthorList><AuthorEntry ID='0' Name='A' Initials='A'/></AuthorList>` +
	`<CommentList><CommentEntry IX='0' AuthorID='0' PageID='0' ShapeID='1' Date='2020-01-01T00:00:00'>Hi</CommentEntry></CommentList></Comments>`

// commentNotes returns the notes of the summary and of page0's read of
// the drawing at path that are at "document".
func commentNotes(t *testing.T, path string) (summary, page []Note) {
	t.Helper()
	data, err := os.ReadFile(path)
	if err != nil {
		t.Fatal(err)
	}
	sum, err := Document(data, "B")
	if err != nil {
		t.Fatalf("Document: %v", err)
	}
	for _, n := range sum.Notes {
		if n.At == "document" {
			summary = append(summary, n)
		}
	}
	out, err := Page(data, "B", "page0", Options{})
	if err != nil {
		t.Fatalf("Page: %v", err)
	}
	var v struct {
		Notes []Note `json:"notes"`
	}
	if err := json.Unmarshal(out, &v); err != nil {
		t.Fatal(err)
	}
	for _, n := range v.Notes {
		if n.At == "document" {
			page = append(page, n)
		}
	}
	return summary, page
}

// TestCommentsNote checks the D5 row: a drawing whose document.xml
// holds a Comments element reads with one note at document saying
// comments are not shown, in the summary and on a page; a drawing
// without one has no such note.
func TestCommentsNote(t *testing.T) {
	with := vsdxtest.Patched(t, "v1-minimal", map[string][2]string{"visio/document.xml": {`</VisioDocument>`, commentsXML + `</VisioDocument>`}})
	want := Note{At: "document", Reason: "comments not read"}
	sum, page := commentNotes(t, with)
	if len(sum) != 1 || sum[0] != want {
		t.Errorf("summary notes at document = %v, want [%v]", sum, want)
	}
	if len(page) != 1 || page[0] != want {
		t.Errorf("page notes at document = %v, want [%v]", page, want)
	}
	sum, page = commentNotes(t, vsdxtest.Fixture(t, "v1-minimal"))
	if len(sum) != 0 || len(page) != 0 {
		t.Errorf("without Comments: notes at document %v, %v, want none", sum, page)
	}
}
