package ops

import (
	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/xlsx/model"
)

// CommentSet is comment.set.
type CommentSet struct {
	At   CellAddress `json:"at" doc:"The cell whose comment changes: Budget!B2."`
	Text string      `json:"text" doc:"The comment's new text, as read --kind comments shows it."`
}

// opCommentSet is comment.set's entry in the operation table.
var opCommentSet = OpDef{
	Name: "comment.set", New: func() Spec { return &CommentSet{} },
	Summary: "Replaces the text of a cell's comment (a note). The author, the note's shape and the cell are not changed; the new text is plain (runs of bold or other formatting go). Sending back the text read --kind comments shows writes nothing.",
	Refuses: []string{"a cell with a threaded comment"},
}

// Run replaces the text: not_found at at for a cell without a comment;
// operation_failed at at for a threaded one; unreadable_target as
// loadComments; invalid_operation at text past model.MaxText. A text
// equal to the comment's plain text (as read shows it) is a no-op,
// whatever runs store it. Otherwise the comment's <text> becomes one
// <t> (CommentsSetText); its other children and attributes stay.
// Changed: the cell, as a range unit.
func (o *CommentSet) Run(env *Env) error {
	a := o.At
	if err := checkCommentText(o.Text); err != nil {
		return err
	}
	s, err := env.Sheet(a.Sheet, "at")
	if err != nil {
		return err
	}
	st, err := loadComments(env, s)
	if err != nil {
		return err
	}
	if err := st.refuseThreaded(a.Row, a.Col); err != nil {
		return err
	}
	i, err := st.find(a.Row, a.Col)
	if err != nil {
		return err
	}
	if i < 0 {
		return Refuse(cli.CodeNotFound, "at", "%s has no comment", model.Cell(s.Name(), a.Row, a.Col))
	}
	if st.List.Comments[i].Text == o.Text {
		return nil
	}
	if err := st.refuseShared(st.Part); err != nil {
		return err
	}
	out, err := CommentsSetText(st.XML, st.List, i, o.Text)
	if err != nil {
		return unreadableComments(s, err.Error())
	}
	if err := env.WS.SetPartText(st.Part, out); err != nil {
		return err
	}
	env.ChangedRange(a.Sheet, a.Row, a.Col, a.Row, a.Col)
	return nil
}
