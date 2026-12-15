package edit

import "github.com/jhnoel/documentdriver/internal/ooxml/tree"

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
