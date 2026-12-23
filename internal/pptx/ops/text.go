package ops

import (
	"bytes"
	"errors"
	"maps"
	"slices"
	"strconv"
	"strings"

	"github.com/jhnoel/documentdriver/internal/ascii"
	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/pptx/ops/edit"
	"github.com/jhnoel/documentdriver/internal/pptx/ops/text"
)

// The text operations work on Handles.
var _ text.Object = (*edit.Handle)(nil)

// TextSet is text.set: the object's text body is made to show HTML, in
// the grammar the read view emits; a:bodyPr and a:lstStyle are kept, and
// paragraphs and runs the HTML leaves unchanged keep their bytes (see
// internal/pptx/ops/text); animations of paragraphs follow those kept
// (followAnimations). A shape without a text body gets one; connectors
// and pictures cannot hold text. With Cell set the target is that cell
// of the table frame at Target: its a:txBody is written the same way.
type TextSet struct {
	Slide, Target string
	Cell          CellAt
	HTML          string
	// Delete lists the equations and fields HTML leaves out, by address
	// (slide3/s17/equation:1, slide3/s17/field:1).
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
	at := textAddr(h, o.Cell)
	var also []string
	aliases := t.ws.Aliases()
	for _, a := range slices.Sorted(maps.Keys(aliases)) {
		if aliases[a] == h.Ref() {
			also = append(also, strings.Replace(at, h.Ref().String(), "$"+string(a), 1))
		}
	}
	// An object on a slide a slide alias names is also $name/s17.
	for _, s := range t.slideSpellings(h.Ref().Part()) {
		also = append(also, s+strings.TrimPrefix(at, edit.SlideName(h.Ref().Part())))
	}
	write := func() error { return text.SetAt(h, o.HTML, h.Rels(), at, o.Delete, also...) }
	if err := t.noteStalePicture(h, at, func() error { return followAnimations(h, write) }); err != nil {
		field := "html"
		if errors.Is(err, text.ErrUnsupported) && len(o.Delete) > 0 {
			field = "delete" // the deletion is what the picture fallback cannot follow
		}
		return refuseAt(field, at, placeholderError(err))
	}
	if t.isMade(h.Ref()) {
		return nil // the plan made the object: its equations and fields are not the input's
	}
	n := len(t.deletedHeld)
	if err := t.followHeld(at, o.HTML, append([]string{at}, also...), o.Delete); err != nil {
		return err
	}
	if !o.Cell.IsZero() {
		// Listed as the input addressed the cell, before the plan's row
		// and column edits moved it.
		copy(t.deletedHeld[n:], inputAddresses(t.deletedHeld[n:], at, t.inputCell(h.Ref(), o.Cell.Row, o.Cell.Col)))
	}
	return nil
}

// noteStalePicture runs write, a write of h's text (at the address at), and
// records whether it leaves the picture fallback of the text, which no
// write changes, showing a text that is not the object's any more.
func (t *Tx) noteStalePicture(h *edit.Handle, at string, write func() error) error {
	if !text.PictureFallback(h) {
		return write()
	}
	bytesOf := func(body *tree.Node) []byte {
		if body == nil {
			return nil
		}
		return bytes.Clone(body.Bytes())
	}
	before := bytesOf(h.TextBody(0))
	if err := write(); err != nil {
		return err
	}
	after := bytesOf(h.TextBody(0))
	if bytes.Equal(before, after) {
		return nil
	}
	t.stalePictures = slices.DeleteFunc(t.stalePictures, func(s string) bool { return s == at })
	input, err := h.OriginalTextBody(0)
	if err != nil {
		return err
	}
	if input == nil || !bytes.Equal(bytesOf(input), after) {
		t.stalePictures = append(t.stalePictures, at)
	}
	return nil
}

// copyStalePictures records that each object of copies, addressed by its
// source (slide3/s17), holds the picture its source does now, stale if the
// source's is. A copy of a whole slide passes the slides (slide3).
func (t *Tx) copyStalePictures(copies map[string]string) {
	for _, at := range t.stalePictures {
		parts := strings.SplitN(at, "/", 3)
		for n := 1; n <= min(2, len(parts)); n++ {
			from := strings.Join(parts[:n], "/")
			if to, ok := copies[from]; ok {
				t.stalePictures = append(t.stalePictures, to+strings.TrimPrefix(at, from))
			}
		}
	}
}

// StalePictures returns the addresses of the objects a text the plan wrote
// is in (slide3/s17) whose picture fallback still shows the text as it was,
// each once, in the order first written.
func (t *Tx) StalePictures() []string {
	var out []string
	for _, at := range t.stalePictures {
		parts := strings.SplitN(at, "/", 3) // a table cell's is its table's
		if o := strings.Join(parts[:min(2, len(parts))], "/"); !slices.Contains(out, o) {
			out = append(out, o)
		}
	}
	return out
}

// followHeld records what an html SetAt accepted did to the equations
// and fields of the text at the address at (named ats in the html): the
// input's number of each one it keeps, in their new order, and each one del deleted under the number the input gave it
// (contract section 4: deleted lists addresses as the input addressed
// them), however earlier operations of the plan renumbered them.
func (t *Tx) followHeld(at, html string, ats, del []string) error {
	kept, gone, err := text.Kept(html, ats, del)
	if err != nil {
		return err
	}
	prev := t.heldOrigin[at]
	origin := func(m text.Mark) text.Mark {
		if of := prev[m.Field]; m.N >= 1 && m.N <= len(of) {
			m.N = of[m.N-1]
		}
		return m
	}
	for _, m := range gone {
		t.deletedHeld = append(t.deletedHeld, origin(m).Address(at))
	}
	next := map[bool][]int{}
	same := true
	for _, m := range kept {
		n := origin(m).N
		next[m.Field] = append(next[m.Field], n)
		same = same && n == len(next[m.Field])
	}
	if same {
		delete(t.heldOrigin, at) // numbered as the input numbered them again
		return nil
	}
	if t.heldOrigin == nil {
		t.heldOrigin = map[string]map[bool][]int{}
	}
	t.heldOrigin[at] = next
	return nil
}

// markMade records ref, an object the plan created, as made by the
// plan, and with deep every object inside it (the copy of a group).
func (t *Tx) markMade(ref edit.Ref, deep bool) {
	if t.made == nil {
		t.made = map[string]bool{}
	}
	t.made[ref.Key()] = true
	if k, _ := t.ws.Kind(ref); !deep || k != "grpSp" {
		return
	}
	kids, err := t.ws.Children(ref)
	if err != nil {
		return // no children to record
	}
	for _, c := range kids {
		t.markMade(c, true)
	}
}

// isMade reports whether the plan created the object at ref: by an
// object operation (markMade), or on a slide slide.duplicate or
// slide.add made.
func (t *Tx) isMade(ref edit.Ref) bool {
	if t.made[ref.Key()] {
		return true
	}
	slide := edit.SlideName(ref.Part())
	return slices.ContainsFunc(t.createdSlides, func(s string) bool { return ascii.EqualFold(s, slide) })
}

// DeletedHeld returns the addresses of the equations and fields the plan's
// text.set operations deleted (slide3/s17/equation:2, as read showed them
// before the operation), in order.
func (t *Tx) DeletedHeld() []string { return slices.Clone(t.deletedHeld) }

// placeholderError classifies text.set's refusals of placeholders under
// the contract (section 7): a data-ref or delete entry that names no
// equation or field is not_found at the html or at the entry, and an html
// that leaves one out without listing it in delete is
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
		e := cli.Errorf(cli.CodeOperationFailed, "html", "%s", me.Error())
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
	write := func() error {
		_, err := text.ReplaceText(h, o.Find, o.With, o.All, o.Occurrence)
		return err
	}
	if err := t.noteStalePicture(h, textAddr(h, o.Cell), write); err != nil {
		return replaceErr(textAddr(h, o.Cell), err)
	}
	return nil
}

// replaceErr places a text.replace failure on the text at (the
// object's or cell's address as a plan writes it) at its field: an
// occurrence past the last match at occurrence and no match at select
// (not_found), a match that crosses what cannot be replaced in place at
// select, and a target without text at at.
func replaceErr(at string, err error) error {
	var occ *text.OccurrenceError
	switch {
	case errors.As(err, &occ):
		e := cli.Errorf(cli.CodeNotFound, "occurrence", "%s: %s", at, err.Error())
		e.Cause = err
		return e
	case errors.Is(err, text.ErrNoMatch):
		e := cli.Errorf(cli.CodeNotFound, "select", "%s: %s", at, err.Error())
		e.Cause = err
		return e
	case errors.Is(err, text.ErrCrossing):
		return refuseAt("select", at, err)
	}
	return refuseAt("at", at, err)
}

// textAddr returns the address of a text operation's target as a plan
// writes it: the object (slide3/s17), or its table cell
// (slide3/s17/row:2/cell:1).
func textAddr(h *edit.Handle, cell CellAt) string {
	at := h.Ref().String()
	if !cell.IsZero() {
		at += "/row:" + strconv.Itoa(cell.Row) + "/cell:" + strconv.Itoa(cell.Col)
	}
	return at
}
