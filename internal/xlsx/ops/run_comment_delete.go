package ops

import (
	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/xlsx/model"
)

// CommentDelete is comment.delete.
type CommentDelete struct {
	At CellAddress `json:"at" doc:"The cell whose comment goes: Budget!B2."`
}

// opCommentDelete is comment.delete's entry in the operation table.
var opCommentDelete = OpDef{
	Name: "comment.delete", New: func() Spec { return &CommentDelete{} },
	Summary: "Deletes a cell's comment (a note) and its shape. The sheet's last comment takes the comments part with it, and the VML drawing too when nothing else (a form control) is left in it.",
	Refuses: []string{
		"a cell with a threaded comment",
		"a VML drawing the tool cannot edit safely",
	},
}

// Run deletes the comment: not_found at at for a cell without one;
// operation_failed at at for a threaded one; unreadable_target as
// loadComments, and for a VML drawing that does not read (ReadVML).
//
//   - The comment element goes; so does the last author when only it
//     named that author (AuthorUnused: no authorId shifts). The last
//     comment takes the comments part and its relationship.
//   - Every note shape on the cell goes from the VML drawing the
//     sheet's legacyDrawing names. A drawing left with no shape (other
//     than the shape layout and types) goes with its relationship and
//     the legacyDrawing element.
//   - A comments part or drawing another sheet uses too is refused.
//   - Changed: the cell, as a range unit.
func (o *CommentDelete) Run(env *Env) error {
	a := o.At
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
	if err := st.refuseShared(st.Part, st.VMLPart); err != nil {
		return err
	}
	if st.VMLPart != "" && st.VMLErr != nil {
		return st.vmlUnreadable()
	}
	if len(st.List.Comments) == 1 {
		if err := s.DropRelPart(st.RID, st.Part); err != nil {
			return err
		}
	} else {
		out, err := CommentsDelete(st.XML, st.List, i, AuthorUnused(st.List, i))
		if err != nil {
			return unreadableComments(s, err.Error())
		}
		if err := env.WS.SetPartText(st.Part, out); err != nil {
			return err
		}
	}
	if st.VMLPart != "" {
		if err := dropNoteShapes(env, st, a.Row, a.Col); err != nil {
			return err
		}
	}
	env.ChangedRange(a.Sheet, a.Row, a.Col, a.Row, a.Col)
	return nil
}

// dropNoteShapes removes every note shape on cell (row, col) from the
// sheet's VML drawing, and the drawing when no shape is left.
func dropNoteShapes(env *Env, st *commentState, row, col int) error {
	xml, removed, err := VMLDeleteNotes(st.VMLXML, st.VML, row, col)
	if err != nil || removed == 0 {
		return err
	}
	if removed == len(st.VML.Shapes) {
		if err := st.s.DropRelPart(st.VMLRID, st.VMLPart); err != nil {
			return err
		}
		return st.s.SetElement("legacyDrawing", "")
	}
	return env.WS.SetPartText(st.VMLPart, xml)
}
