package edit

import (
	"errors"

	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// PlaceUnlisted places the detached element n (from Workspace.Copy),
// whose name the schema table of e's type does not list, such as a w14
// text effect among run properties, under element e of the handle's
// content: after e's children, before its child named last, the record
// that ends e's content. Elements placed one after another keep their
// order.
func (h *Handle) PlaceUnlisted(e, n *tree.Node, last Name) error {
	if err := h.holds(e); err != nil {
		return err
	}
	if n.Parent() != nil {
		return errors.New("edit: PlaceUnlisted takes a detached element")
	}
	var sp spot
	for c := range e.ElementsSeq() {
		if !last.Matches(c) {
			sp = spot{ref: c}
		}
	}
	return h.w.putAt(h.part, e, sp, n)
}
