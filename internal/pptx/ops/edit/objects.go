package edit

import "github.com/jhnoel/documentdriver/internal/ooxml/tree"

// objects lists the projected objects of a slide by address, and their
// addresses.
type objects struct {
	part  string
	nodes map[Ref]*tree.Node
	refs  map[*tree.Node]Ref
}

// listObjects returns the objects of slide part as they are now.
func (w *Workspace) listObjects(part string) (*objects, error) {
	_, st, err := w.spTree(part)
	if err != nil {
		return nil, err
	}
	l := &objects{part: part, nodes: map[Ref]*tree.Node{}, refs: map[*tree.Node]Ref{}}
	ords := map[string]int{}
	walkProjected(st, func(e *tree.Node) bool {
		id := objectID(e)
		ords[id]++
		ref := Ref{part: part, id: id, ord: ords[id]}
		l.nodes[ref], l.refs[e] = e, ref
		return true
	})
	return l, nil
}

// HoldObjects lists the objects of slide part once, for an operation that
// looks up many of them: until the returned function is called, addresses
// on the slide resolve against that list. Call it before an object is
// added, removed, moved or given another id.
func (w *Workspace) HoldObjects(part string) (release func()) {
	if l, err := w.listObjects(part); err == nil {
		w.held = l
	}
	return func() { w.held = nil }
}
