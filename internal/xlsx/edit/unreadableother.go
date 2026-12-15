package edit

import (
	"errors"
	"strings"

	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// errAffected stops the scan of LeavesAlone at the first text that
// names the target.
var errAffected = errors.New("edit: a text names the target")

// LeavesAlone reports whether an op that adjusts references on every
// other worksheet may pass over worksheet name, which Sheet refused
// with err: err is *Unreadable, and the part is missing or is
// well-formed XML in which no element's text and no attribute value is
// one that affects reports true for (affects says whether a formula
// text names the op's target; the texts tested are a superset of the
// sheet's formulas, so a refusal errs towards safety). A defect on a
// sheet the op does not need to change never blocks it (contract §10);
// a sheet that may hold a reference to adjust still does. The part is
// read with tree.ScanString, no tree, and forgotten after.
func (w *Workspace) LeavesAlone(name string, err error, affects func(text string) bool) bool {
	var u *Unreadable
	if !errors.As(err, &u) {
		return false
	}
	ref, ok := w.SheetRef(name)
	if !ok || ref.Kind != KindWorksheet && ref.Part != "" {
		return false
	}
	if ref.Part == "" || !w.pkg.Has(ref.Part) {
		return true
	}
	pt, perr := w.pkg.Part(ref.Part)
	if perr != nil {
		return false
	}
	defer pt.Forget()
	src, orig, serr := pt.OriginalString()
	if serr != nil || !orig {
		return false
	}
	v := &textVisitor{affects: affects}
	return tree.ScanString(src, v) == nil
}

// textVisitor tests each attribute value and the text of each element
// (its text and CDATA between tags, joined) with affects.
type textVisitor struct {
	affects func(string) bool
	text    strings.Builder
}

// flush tests the text gathered since the last tag and clears it.
func (v *textVisitor) flush() error {
	if v.text.Len() == 0 {
		return nil
	}
	s := v.text.String()
	v.text.Reset()
	if v.affects(s) {
		return errAffected
	}
	return nil
}

// Start tests the text before the tag and each attribute value.
func (v *textVisitor) Start(n *tree.Node) error {
	if err := v.flush(); err != nil {
		return err
	}
	for _, a := range n.Attrs() {
		if v.affects(a.Value) {
			return errAffected
		}
	}
	return nil
}

// End tests the text before the end tag.
func (v *textVisitor) End(*tree.Node) error { return v.flush() }

// Leaf gathers text and CDATA; Data is "" for other leaves.
func (v *textVisitor) Leaf(n *tree.Node) error {
	v.text.WriteString(n.Data())
	return nil
}
