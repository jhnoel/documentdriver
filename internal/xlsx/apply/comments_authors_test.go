package apply

import (
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
	"github.com/jhnoel/documentdriver/internal/xlsx/xlsxtest"
)

// TestCommentAuthorPastList: a new author is not appended to a list that
// a comment's author index is past the end of; a listed author is used.
func TestCommentAuthorPastList(t *testing.T) {
	xlsxtest.Skip(t, func() {
		b := cmBook()
		b.Parts[0].Body = strings.Replace(cmComments1, `ref="C3" authorId="1"`, `ref="C3" authorId="2"`, 1)
		add := func(author string) error {
			_, _, _, err := tbRun(t, b, &ops.CommentAdd{At: ops.AtCell("Budget!B2"), Text: "x", Author: author})
			return err
		}
		if code, path := errCodePath(add("Cy")); code != cli.CodeUnreadableTarget || path != "ops[0].at" {
			t.Errorf("new author: %s at %s", code, path)
		}
		if err := add("Bob"); err != nil {
			t.Errorf("listed author: %v", err)
		}
	})
}
