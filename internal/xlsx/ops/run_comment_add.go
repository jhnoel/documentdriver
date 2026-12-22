package ops

import (
	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/ooxml/ctypes"
	"github.com/jhnoel/documentdriver/internal/ooxml/splice"
	"github.com/jhnoel/documentdriver/internal/xlsx/model"
)

// CommentAdd is comment.add.
type CommentAdd struct {
	At     CellAddress `json:"at" doc:"The cell the comment is on: Budget!B2."`
	Text   string      `json:"text" doc:"The comment's text, as read --kind comments shows it; new lines are kept."`
	Author string      `json:"author" doc:"The name the comment is by, as read --kind comments shows it."`
}

// opCommentAdd is comment.add's entry in the operation table.
var opCommentAdd = OpDef{
	Name: "comment.add", New: func() Spec { return &CommentAdd{} },
	Summary: "Adds a comment (a note, Excel's legacy comment) to a cell that has none. The note is hidden until the pointer rests on the cell, as Excel adds one; the cell's value and format are not changed.",
	Rules:   addCommentRules,
	Refuses: []string{
		"a cell that already has a comment (use comment.set)",
		"a cell with a threaded comment",
		"a new comments part on a Strict workbook",
		"a VML drawing the tool cannot edit safely (not well-formed, no free shape id in its id blocks, or a note shape already on the cell)",
	},
}

// Run adds the comment:
//
//   - not_found, unreadable_target: the sheet, its comments
//     (loadComments) or, when it must change, its VML drawing (path at);
//     invalid_operation at text past model.MaxText.
//   - operation_failed at at: the cell has a comment (threaded or not),
//     or a note shape without one; a Strict workbook without a comments
//     part or VML drawing for the sheet; a VML drawing with no free
//     shape id or without the VML prefixes on its root.
//   - The comments part gets a <comment ref authorId> in row-major
//     order with one <t> (CommentElement), and the author (matched
//     exactly) is appended to its authors when it is new; a sheet
//     without one gets a new part (NewComments, edit.AddCommentsPart).
//   - The VML drawing the sheet's legacyDrawing names gets a hidden
//     note shape for the cell (VMLAddNote), every other shape kept
//     (form controls); a sheet without one gets a new drawing
//     (NewVML, edit.AddVMLPart, its id block one past every block the
//     package's VML drawings use) and a legacyDrawing element.
//   - Changed: the cell, as a range unit.
func (o *CommentAdd) Run(env *Env) error {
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
	at := model.Cell(s.Name(), a.Row, a.Col)
	if i >= 0 {
		return &Rejection{Code: cli.CodeOperationFailed, Field: "at", Msg: at + " already has a comment; use comment.set to change its text", Detail: "comment " + at}
	}
	if (st.Part == "" || st.VMLPart == "") && s.Strict() {
		return Refuse(cli.CodeOperationFailed, "at", "the tool does not add comments parts or VML drawings to a Strict workbook")
	}
	if err := st.refuseShared(st.Part, st.VMLPart); err != nil {
		return err
	}
	// The VML first: everything that can refuse is checked before a
	// part changes (the plan rolls back regardless).
	var vml string
	if st.VMLPart != "" {
		if st.VMLErr != nil {
			return st.vmlUnreadable()
		}
		if _, n := st.VML.Note(a.Row, a.Col); n > 0 {
			return &Rejection{Code: cli.CodeOperationFailed, Field: "at", Msg: "the VML drawing already has a note shape on " + at + " without a comment", Detail: "note shape " + at}
		}
		fresh := 0
		if len(st.VML.IDMap) == 0 {
			block, err := nextIDBlock(env)
			if err != nil {
				return err
			}
			fresh = block*1024 + 1
		}
		if vml, err = VMLAddNote(st.VMLXML, st.VML, a.Row, a.Col, fresh); err != nil {
			return &Rejection{Code: cli.CodeOperationFailed, Field: "at", Msg: err.Error(), Detail: "VML drawing " + st.VMLPart}
		}
	} else {
		block, err := nextIDBlock(env)
		if err != nil {
			return err
		}
		if vml, err = NewVML(block, a.Row, a.Col); err != nil {
			return err
		}
	}
	ref := CommentRef(a.Row, a.Col)
	if st.Part == "" {
		text, err := NewComments(s.Namespace(), o.Author, ref, o.Text)
		if err != nil {
			return err
		}
		if _, _, err := s.AddCommentsPart(text); err != nil {
			return err
		}
	} else {
		if err := addToComments(env, st, ref, o); err != nil {
			return err
		}
	}
	if st.VMLPart != "" {
		if err := env.WS.SetPartText(st.VMLPart, vml); err != nil {
			return err
		}
	} else {
		_, rid, err := s.AddVMLPart(vml)
		if err != nil {
			return err
		}
		elem, err := legacyElement(s.Prefix(), "<w"+s.RootDeclarations()+">", rid)
		if err != nil {
			return err
		}
		if err := s.SetElement("legacyDrawing", elem); err != nil {
			return err
		}
	}
	env.ChangedRange(a.Sheet, a.Row, a.Col, a.Row, a.Col)
	return nil
}

// addToComments puts the comment into the sheet's comments part,
// appending its author when the part does not list it: unreadable_target
// at at when a comment there names an author past the end of the list,
// since it would take the new author's name.
func addToComments(env *Env, st *commentState, ref string, o *CommentAdd) error {
	id, author := -1, ""
	for k, name := range st.List.Authors {
		if name == o.Author {
			id = k
			break
		}
	}
	if id < 0 {
		id = len(st.List.Authors)
		for _, c := range st.List.Comments {
			if c.AuthorOK && c.AuthorID >= id {
				return unreadableComments(st.s, "the comment on "+c.Ref+" names an author the comments part does not list")
			}
		}
		var err error
		if author, err = AuthorElement(st.List.Prefix, o.Author); err != nil {
			return err
		}
	}
	elem, err := CommentElement(st.List.Prefix, ref, id, o.Text)
	if err != nil {
		return err
	}
	out, err := CommentsAdd(st.XML, st.List, o.At.Row, o.At.Col, elem, author)
	if err != nil {
		return err
	}
	return env.WS.SetPartText(st.Part, out)
}

// nextIDBlock is the o:idmap block of a new VML drawing: one past the
// largest block any VML drawing of the package uses (1 when none). A
// drawing whose blocks cannot be read is unreadable_target at at (a
// shape id the new drawing gave could clash with one of its own).
func nextIDBlock(env *Env) (int, error) {
	parts, err := env.WS.PartsOfType(ctypes.CTVmlDrawing)
	if err != nil {
		return 0, err
	}
	block := 0
	for _, p := range parts {
		x, err := env.WS.PartText(p)
		var ids []int
		if err == nil {
			ids, err = VMLIDBlocks(x)
		}
		if err != nil {
			return 0, &Rejection{Code: cli.CodeUnreadableTarget, Field: "at", Msg: "the VML drawing " + p + " cannot be read, so a free shape id block is unknown", Detail: err.Error()}
		}
		for _, b := range ids {
			block = max(block, b)
		}
	}
	return block + 1, nil
}

// legacyElement returns a <legacyDrawing r:id=rid/> in prefix p, with
// the relationships prefix root (the worksheet's start tag) binds, or
// declaring one when it binds none.
func legacyElement(p, root, rid string) (string, error) {
	relPrefix, relNS := RelPrefix(root)
	var w splice.Writer
	w.Start(p + "legacyDrawing")
	if relPrefix == "" {
		relPrefix = "r"
		w.Attr("xmlns:r", relNS)
	}
	w.Attr(relPrefix+":id", rid)
	w.End()
	return w.String()
}
