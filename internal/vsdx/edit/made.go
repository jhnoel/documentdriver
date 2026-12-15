package edit

import (
	"fmt"
	"slices"

	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// madeEmpty reports whether n is a container this plan created (the
// core's created record, see core.Workspace.Created) that no longer
// holds an element: a Property section or a Connects element an
// earlier operation made for a row a later one removed. Removing it
// restores the bytes the input had, so a plan that makes and deletes
// the same thing writes nothing (docs/contract.md §4). A container the
// input had is never reported, even when empty.
func (w *Workspace) madeEmpty(n *tree.Node) bool {
	return n != nil && !n.HasElements() && w.core.Created(n)
}

// deleteConnectRows deletes the Connect rows of part, then each
// Connects element that held them when this plan created it and it is
// left empty (madeEmpty), so a connector glued and deleted again
// leaves no empty Connects behind.
func (w *Workspace) deleteConnectRows(part string, rows []*tree.Node) error {
	var parents []*tree.Node
	for _, r := range rows {
		if p := r.Parent(); p != nil && !slices.Contains(parents, p) {
			parents = append(parents, p)
		}
		if err := w.core.Delete(part, r); err != nil {
			return fmt.Errorf("vsdx edit: %w", err)
		}
	}
	for _, p := range parents {
		if !w.madeEmpty(p) {
			continue
		}
		if err := w.core.Delete(part, p); err != nil {
			return fmt.Errorf("vsdx edit: %w", err)
		}
	}
	return nil
}

// deleteMadeShapes deletes shapes, the parent a deleted shape was
// removed from, when it is the page's own Shapes (a child of root)
// that this plan created and that is left empty (madeEmpty): the
// Shapes an object.add made on a page that had none, so a plan that
// adds a shape to an empty page and deletes it writes nothing. A
// group's Shapes is left alone: the group stays a group.
func (w *Workspace) deleteMadeShapes(part string, root, shapes *tree.Node) error {
	if shapes == nil || shapes.Parent() != root || !w.madeEmpty(shapes) {
		return nil
	}
	if err := w.core.Delete(part, shapes); err != nil {
		return fmt.Errorf("vsdx edit: %w", err)
	}
	return nil
}
