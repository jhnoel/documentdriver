package edit

import (
	core "github.com/jhnoel/documentdriver/internal/ooxml/edit"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// Group anchors (ruling A5, R2): group.create then group.ungroup of
// the same shapes puts each back where it stood, the whitespace
// between shapes included, so the pair writes nothing. GroupShapes
// records, for the group it makes, the nodes around each shape it
// takes in; Ungroup of that group moves each child back between them.

// groupAnchor is where one shape a group the plan made took in stood
// before: the shape, and the nodes (any kind, whitespace included)
// that followed and preceded it in its container; nil at either end.
type groupAnchor struct {
	shape, next, prev *tree.Node
}

// noteGrouped records, before GroupShapes moves them, where the shapes
// nodes stand in their container, for the group g it makes.
func (w *Workspace) noteGrouped(g *tree.Node, nodes []*tree.Node) {
	if w.grouped == nil {
		w.grouped = map[*tree.Node][]groupAnchor{}
	}
	anchors := make([]groupAnchor, len(nodes))
	for i, n := range nodes {
		anchors[i] = groupAnchor{shape: n, next: n.NextSibling(), prev: n.PrevSibling()}
	}
	w.grouped[g] = anchors
}

// sameGrouped reports whether kids, in paint order, are exactly the
// shapes the plan grouped into g.
func (w *Workspace) sameGrouped(g *tree.Node, kids []*tree.Node) bool {
	anchors := w.grouped[g]
	if len(anchors) != len(kids) {
		return false
	}
	for i := range kids {
		if anchors[i].shape != kids[i] {
			return false
		}
	}
	return true
}

// ungroupPos returns where Ungroup moves the i-th child of g (of kids,
// in paint order), the children being moved last first: when same
// (sameGrouped), where it stood before g was made, before the node
// that followed it or else just after the node that preceded it, when
// that node is in g's container now; otherwise before the child
// placed just before it in this loop, or before g for the last.
func (w *Workspace) ungroupPos(g *tree.Node, kids []*tree.Node, i int, same bool) core.Position {
	container := g.Parent()
	if same {
		a := w.grouped[g][i]
		if a.next != nil && a.next.Parent() == container {
			return core.Before(a.next)
		}
		if a.prev != nil && a.prev.Parent() == container {
			return core.JustAfter(a.prev)
		}
	}
	if i+1 < len(kids) {
		return core.Before(kids[i+1])
	}
	return core.Before(g)
}
