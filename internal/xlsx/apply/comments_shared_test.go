package apply

import (
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
	"github.com/jhnoel/documentdriver/internal/xlsx/xlsxtest"
)

// TestCommentsPartOfTwoSheets: an edit of comments or a drawing another
// sheet uses too is refused; a set to the text the comment has is still
// nothing to do, and a set leaves a drawing alone.
func TestCommentsPartOfTwoSheets(t *testing.T) {
	xlsxtest.Skip(t, func() {
		both := cmBook()
		both.Sheets[1].End, both.Sheets[1].Rels = both.Sheets[0].End, both.Sheets[0].Rels
		drawing := cmBook()
		drawing.Sheets[1].End, drawing.Sheets[1].Rels = drawing.Sheets[0].End, drawing.Sheets[0].Rels[1:]
		add := &ops.CommentAdd{At: ops.AtCell("Budget!B2"), Text: "x", Author: "Ada"}
		set := &ops.CommentSet{At: ops.AtCell("Budget!C3"), Text: "x"}
		del := &ops.CommentDelete{At: ops.AtCell("Budget!C3")}
		for _, c := range []struct {
			name string
			book xlsxtest.Book
			ops  []ops.Spec
			code string
		}{
			{"add", both, []ops.Spec{add}, cli.CodeUnreadableTarget},
			{"set", both, []ops.Spec{set}, cli.CodeUnreadableTarget},
			{"delete", both, []ops.Spec{del}, cli.CodeUnreadableTarget},
			{"same text", both, []ops.Spec{&ops.CommentSet{At: ops.AtCell("Budget!C3"), Text: "Plain note"}}, ""},
			{"drawing add", drawing, []ops.Spec{add}, cli.CodeUnreadableTarget},
			{"drawing set", drawing, []ops.Spec{set}, ""},
			{"drawing delete", drawing, []ops.Spec{del}, cli.CodeUnreadableTarget},
			{"not shared", cmBook(), []ops.Spec{add, set, del}, ""},
		} {
			_, _, _, err := tbRun(t, c.book, c.ops...)
			if code, _ := errCodePath(err); code != c.code || (err != nil) != (c.code != "") {
				t.Errorf("%s: %v, want code %q", c.name, err, c.code)
			}
		}
	})
}
