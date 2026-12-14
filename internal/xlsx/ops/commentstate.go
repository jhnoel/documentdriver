package ops

import (
	"errors"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/ooxml/ctypes"
	"github.com/jhnoel/documentdriver/internal/ooxml/xmlscan"
	"github.com/jhnoel/documentdriver/internal/xlsx/edit"
	"github.com/jhnoel/documentdriver/internal/xlsx/model"
	"github.com/jhnoel/documentdriver/internal/xlsx/sheet"
)

// commentState is a sheet's legacy comments as comment.add, comment.set
// and comment.delete find them: the comments part (Part "" for none)
// and its read, the cells with a threaded comment, and the legacy VML
// drawing the sheet's legacyDrawing names (VMLPart "" for none).
type commentState struct {
	s *edit.Sheet
	// RID, Part and XML are the comments relationship, part and text;
	// List its read.
	RID, Part, XML string
	List           sheet.CommentsPart
	// Threaded holds each cell with a threaded comment.
	Threaded map[[2]int]bool
	// Legacy is the sheet's legacyDrawing element ("" for none);
	// VMLRID, VMLPart and VMLXML its relationship, part and text; VML
	// its read and VMLErr why it cannot be read (nil when it can).
	Legacy                  string
	VMLRID, VMLPart, VMLXML string
	VML                     sheet.VML
	VMLErr                  error
}

// unreadableComments is the sheet's comments failing to read: the op's
// target cannot be edited safely (unreadable_target at at, detail why).
func unreadableComments(s *edit.Sheet, detail string) error {
	return &Rejection{Code: cli.CodeUnreadableTarget, Field: "at", Msg: model.SheetID(s.Name()) + " comments cannot be edited safely", Detail: detail}
}

// loadComments reads sheet s's comments. unreadable_target at at: the
// sheet's relationships, its comments part (two comments relationships,
// a missing or malformed part) or a threaded comments part cannot be
// read, or its legacyDrawing names no VML drawing of the sheet. A VML
// drawing that does not read is VMLErr, for the op that must edit it.
func loadComments(env *Env, s *edit.Sheet) (*commentState, error) {
	st := &commentState{s: s, Threaded: map[[2]int]bool{}}
	rels, err := s.RelParts(ctypes.RelComments)
	if err != nil {
		return nil, linkRelsErr(err)
	}
	switch {
	case len(rels) > 1:
		return nil, unreadableComments(s, "the sheet has two comments parts")
	case len(rels) == 1:
		st.RID, st.Part = rels[0].RID, rels[0].Part
		if st.XML, err = partText(env, st.Part); err != nil {
			return nil, unreadableComments(s, "the comments part "+st.Part+" cannot be read: "+err.Error())
		}
		if st.List, err = sheet.ReadComments(st.XML); err != nil {
			return nil, unreadableComments(s, "the comments part "+st.Part+" cannot be read: "+err.Error())
		}
	}
	threaded, err := s.RelTypeSuffix("/threadedComment")
	if err != nil {
		return nil, linkRelsErr(err)
	}
	for _, t := range threaded {
		x, err := partText(env, t.Part)
		var list []sheet.ThreadedComment
		if err == nil {
			list, err = sheet.ReadThreaded(x)
		}
		if err != nil {
			return nil, unreadableComments(s, "the threaded comments part "+t.Part+" cannot be read, so which comments are threaded is unknown: "+err.Error())
		}
		for _, c := range list {
			if c.CellOK {
				st.Threaded[[2]int{c.Row, c.Col}] = true
			}
		}
	}
	legacy, ok, err := s.Element("legacyDrawing")
	if err != nil {
		return nil, FromEdit(err, "at")
	}
	if !ok || legacy == "" {
		return st, nil
	}
	st.Legacy = legacy
	rid := legacyRID(s, legacy)
	vmls, err := s.RelParts(ctypes.RelVmlDrawing)
	if err != nil {
		return nil, linkRelsErr(err)
	}
	for _, v := range vmls {
		if v.RID == rid {
			st.VMLRID, st.VMLPart = v.RID, v.Part
		}
	}
	if st.VMLPart == "" {
		return nil, unreadableComments(s, "the sheet's legacyDrawing names no VML drawing of the sheet")
	}
	if st.VMLXML, err = partText(env, st.VMLPart); err != nil {
		st.VMLErr = err
	} else if st.VML, err = sheet.ReadVML(st.VMLXML); err != nil {
		st.VMLErr = err
	}
	return st, nil
}

// partText is a small part's text; a part the package does not have is
// an error.
func partText(env *Env, part string) (string, error) {
	if !env.WS.Package().Has(part) {
		return "", errMissingPart
	}
	return env.WS.PartText(part)
}

// errMissingPart is a relationship's target part that is not in the
// package.
var errMissingPart = errors.New("the part is missing")

// legacyRID is the r:id of a legacyDrawing element (decoded), in the
// scope of the sheet's root declarations; "" when it has none.
func legacyRID(s *edit.Sheet, legacy string) string {
	t, err := xmlscan.Next(legacy, 0)
	if err != nil || !t.IsElement() {
		return ""
	}
	prefix, _ := RelPrefix("<w"+s.RootDeclarations()+">", legacy[t.Start:t.End])
	if prefix == "" {
		return ""
	}
	if a, ok := xmlscan.FindAttr(legacy, t, prefix+":id"); ok {
		return a.Value(legacy)
	}
	return ""
}

// vmlUnreadable is the VML drawing an op must edit failing to read
// (unreadable_target at at).
func (st *commentState) vmlUnreadable() error {
	return unreadableComments(st.s, "the VML drawing "+st.VMLPart+" cannot be edited safely: "+st.VMLErr.Error())
}

// find returns the index of the comment on cell (row, col) of the
// comments part, or -1; two comments on the cell are unreadable_target.
func (st *commentState) find(row, col int) (int, error) {
	i, n := -1, 0
	for k, c := range st.List.Comments {
		if c.CellOK && c.Row == row && c.Col == col {
			if i < 0 {
				i = k
			}
			n++
		}
	}
	if n > 1 {
		return -1, unreadableComments(st.s, "two comments are on "+CommentRef(row, col))
	}
	return i, nil
}

// refuseThreaded is operation_failed at at for a cell whose comment is
// threaded: the tool writes legacy comments (notes) only.
func (st *commentState) refuseThreaded(row, col int) error {
	if !st.Threaded[[2]int{row, col}] {
		return nil
	}
	at := model.Cell(st.s.Name(), row, col)
	return &Rejection{Code: cli.CodeOperationFailed, Field: "at", Msg: "the comment on " + at + " is a threaded comment; the tool writes notes (legacy comments) only", Detail: "threaded comment " + at}
}
