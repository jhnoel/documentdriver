package edit

import (
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// InputSource returns the element of the input that element n was
// copied from, following copies of copies through the edit core's
// provenance (core.Workspace.SourceOf), or nil when n is not a copy or
// its chain ends at an element the plan created fresh. The walk stops at
// a repeated element, so a cycle (never recorded by the core) gives nil.
func (w *Workspace) InputSource(n *tree.Node) *tree.Node {
	seen := map[*tree.Node]bool{n: true}
	for s := w.core.SourceOf(n); s != nil && !seen[s]; s = w.core.SourceOf(s) {
		if !w.core.Created(s) {
			return s
		}
		seen[s] = true
	}
	return nil
}

// CreatedObjects returns every object on slide part that the plan
// created and that is still on the slide, mapped to the object of the
// slide it was copied from (InputSource): a copy object.duplicate made,
// and each object inside a copied group. An object the plan made fresh
// (object.add, group.create), or a copy whose source is no longer on
// the slide (a later operation deleted it, so its address cannot be
// derived from the tree), maps to the zero Ref. An object of the input
// that group.create moved into a group the plan made is not listed: it
// is the input's (core.Workspace.Made).
func (w *Workspace) CreatedObjects(part string) (map[Ref]Ref, error) {
	_, st, err := w.spTree(part)
	if err != nil {
		return nil, err
	}
	refs := map[*tree.Node]Ref{}
	seen := map[string]int{}
	var made []*tree.Node
	walkProjected(st, func(e *tree.Node) bool {
		id := objectID(e)
		seen[id]++
		refs[e] = Ref{part: part, id: id, ord: seen[id]}
		if w.core.Made(e) {
			made = append(made, e)
		}
		return true
	})
	out := make(map[Ref]Ref, len(made))
	for _, e := range made {
		out[refs[e]] = refs[w.InputSource(e)] // the zero Ref when absent
	}
	return out, nil
}
