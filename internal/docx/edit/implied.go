package edit

import "github.com/jhnoel/documentdriver/internal/ooxml/tree"

// Implied elements. An operation that needs a setting to do its own
// work turns it on as a side effect (header.set kind first makes the
// section's w:titlePg). The element it made for that is marked implied,
// so that the operation undoing the work (header.delete of that story)
// can take it away again when nothing else needs it, and a plan that
// makes the story and deletes it changes nothing. An operation that
// sets the element itself (section.set_first_page) clears the mark: it
// is then asked for, not implied.

// MarkImplied marks element n as made by an operation as a side effect.
func (w *Workspace) MarkImplied(n *tree.Node) {
	if w.implied == nil {
		w.implied = map[*tree.Node]bool{}
	}
	w.implied[n] = true
}

// Implied reports whether element n is marked implied (MarkImplied) and
// was not set explicitly since.
func (w *Workspace) Implied(n *tree.Node) bool { return w.implied[n] }

// ClearImplied removes n's implied mark: an operation set it explicitly.
func (w *Workspace) ClearImplied(n *tree.Node) { delete(w.implied, n) }
