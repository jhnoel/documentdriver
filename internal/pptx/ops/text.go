package ops

import (
	"errors"
	"fmt"
	"slices"
	"strconv"
	"strings"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/pptx/ops/edit"
	"github.com/jhnoel/documentdriver/internal/pptx/ops/text"
)

// The text operations work on Handles.
var _ text.Object = (*edit.Handle)(nil)

// TextSet is text.set: the object's text body is made to show HTML, in
// the grammar the read view emits; a:bodyPr and a:lstStyle are kept, and
// paragraphs and runs the HTML leaves unchanged keep their bytes (see
// internal/pptx/ops/text). A shape without a text body gets one; connectors
// and pictures cannot hold text. With Cell set the target is that cell
// of the table frame at Target: its a:txBody is written the same way.
type TextSet struct {
	Slide, Target string
	Cell          CellAt
	HTML          string
	// Delete lists the equations HTML leaves out, by address
	// (slide3/s17/equation:1).
	Delete []string
}

// Name implements Op.
func (*TextSet) Name() string { return "text.set" }

// apply makes the target object's text body show the operation's HTML.
func (o *TextSet) apply(t *Tx) error {
	h, err := t.textTarget(o.Slide, o.Target, o.Cell)
	if err != nil {
		return err
	}
	at := edit.SlideName(h.Ref().Part()) + "/" + h.Ref().Short()
	if !o.Cell.IsZero() {
		at += "/row:" + strconv.Itoa(o.Cell.Row) + "/cell:" + strconv.Itoa(o.Cell.Col)
	}
	if err := text.SetAt(h, o.HTML, h.Rels(), at, o.Delete); err != nil {
		return fmt.Errorf("%s: %w", h.Ref(), placeholderError(err))
	}
	t.deletedEquations = append(t.deletedEquations, o.Delete...)
	return nil
}

// DeletedEquations returns the addresses of the equations the plan's
// text.set operations deleted (slide3/s17/equation:2, as read showed
// them before the operation), in order.
func (t *Tx) DeletedEquations() []string { return slices.Clone(t.deletedEquations) }

// placeholderError classifies text.set's refusals of placeholders under
// the contract (section 7): a data-ref or delete entry that names no
// equation is not_found at the html or at the entry, and an html that
// leaves equations out without listing them in delete is
// operation_failed at the html, detail listing them. Other errors are
// returned as they are.
func placeholderError(err error) error {
	var re *text.RefError
	var me *text.MissingError
	switch {
	case errors.As(err, &re):
		path := "html"
		if re.Delete >= 0 {
			path = cli.Index("delete", re.Delete)
		}
		e := cli.Errorf(cli.CodeNotFound, path, "%q: %s", re.Ref, re.Reason)
		e.Hint = "send each placeholder back as read shows it, its data-ref unchanged"
		e.Cause = err
		return e
	case errors.As(err, &me):
		e := cli.Errorf(cli.CodeOperationFailed, "html", "%s", strings.TrimPrefix(me.Error(), "text: "))
		e.Detail = strings.Join(me.Refs, ", ")
		e.Cause = err
		return e
	}
	return err
}

// TextReplace is text.replace: Find replaced by With in the object's text
// body, in the run where each match starts, keeping its formatting. More
// than one match is an error unless All is set. With Cell set the target
// is that cell of the table frame at Target.
type TextReplace struct {
	Slide, Target string
	Cell          CellAt
	Find, With    string
	All           bool
	// Occurrence picks one match, counting from 1; 0 means the only one.
	Occurrence int
}

// Name implements Op.
func (*TextReplace) Name() string { return "text.replace" }

// apply replaces the selected text in the target object's text body.
func (o *TextReplace) apply(t *Tx) error {
	h, err := t.textTarget(o.Slide, o.Target, o.Cell)
	if err != nil {
		return err
	}
	if _, err := text.ReplaceText(h, o.Find, o.With, o.All, o.Occurrence); err != nil {
		return fmt.Errorf("%s: %w", h.Ref(), err)
	}
	return nil
}
