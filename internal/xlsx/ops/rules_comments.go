package ops

import (
	"unicode/utf16"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/xlsx/model"
)

// comment.add's rules. An author is a non-empty text without control
// characters (linkText). A comment's text is any text of at most
// model.MaxText UTF-16 units (Excel's limit on a cell's text; checked
// when the op runs, checkCommentText, so that help does not print a
// 32,768-character example); characters XML cannot carry are stored with
// the _xHHHH_ escape.
var addCommentRules = []Rule{
	rule("author must be a non-empty text without control characters", "author",
		func(o *CommentAdd) bool { return !linkText(o.Author) },
		`{"op":"comment.add","at":"Budget!A1","text":"Check","author":""}`),
}

// checkCommentText refuses a text longer than model.MaxText UTF-16
// units: invalid_operation at text.
func checkCommentText(s string) error {
	if len(s) > model.MaxText && len(utf16.Encode([]rune(s))) > model.MaxText {
		return Refuse(cli.CodeInvalidOperation, "text", "text must be at most %d UTF-16 units", model.MaxText)
	}
	return nil
}
