package edit

import (
	"slices"
	"strconv"
	"strings"

	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/pptx/derive"
)

// ParagraphTargets returns the elements by which the slide's animations
// name paragraphs of the object (p:spTgt/p:txEl/p:pRg, with the first and
// the last paragraph, counting from 0, in st and end). It is empty for a
// table cell, and for an object whose id another object of the slide has
// too, since the animation may be the other one's.
func (h *Handle) ParagraphTargets() []*tree.Node {
	if h.cell {
		return nil
	}
	doc, st, err := h.w.spTree(h.Part())
	if err != nil {
		return nil
	}
	id := strings.TrimSpace(h.ref.id)
	var out []*tree.Node
	for c := range doc.Root().ElementsSeq() {
		if derive.Is(c, derive.PML, "cSld") {
			continue // the objects; the timing tree is beside them
		}
		c.Walk(func(n *tree.Node) bool {
			if derive.Is(n, derive.PML, "pRg") && derive.Is(n.Parent(), derive.PML, "txEl") && derive.Is(n.Parent().Parent(), derive.PML, "spTgt") {
				if v, _ := n.Parent().Parent().Attr("spid"); strings.TrimSpace(v) == id {
					out = append(out, n)
				}
			}
			return n.Kind() == tree.ElementNode
		})
	}
	if len(out) == 0 {
		return nil
	}
	shared := false
	st.Walk(func(n *tree.Node) bool {
		if isObject(n) && strings.TrimSpace(objectID(n)) == id && !h.isBranch(n) {
			shared = true
		}
		return !shared && n.Kind() == tree.ElementNode
	})
	if shared {
		return nil
	}
	return out
}

// isBranch reports whether e is one of the handle's branch elements.
func (h *Handle) isBranch(e *tree.Node) bool {
	for i := range h.Branches() {
		if h.Elem(i) == e {
			return true
		}
	}
	return false
}

// MoveParagraphTargets makes targets (ParagraphTargets) name the same
// paragraphs after an edit that moved paragraph i to moves[i] (-1: not
// known). It changes all of them or, when the paragraphs one names were
// not all kept side by side in their order, none. The slide's root is
// declared as a target when something changes: the timing tree is in no
// object.
func (h *Handle) MoveParagraphTargets(targets []*tree.Node, moves []int) error {
	type edge struct {
		el      *tree.Node
		name    string
		was, is int
	}
	var edges []edge
	ends := runEnds(moves)
	for _, t := range targets {
		first, last, ok := paragraphRange(t)
		if !ok || last >= len(moves) || moves[first] < 0 || last > ends[first] {
			return nil
		}
		by := moves[first] - first
		edges = append(edges, edge{t, "st", first, first + by}, edge{t, "end", last, last + by})
	}
	edges = slices.DeleteFunc(edges, func(e edge) bool { return e.was == e.is })
	if len(edges) == 0 {
		return nil
	}
	doc, err := h.w.tree(h.Part())
	if err != nil {
		return err
	}
	slide := h.w.core.Target(h.Part(), SlideName(h.Part()), []*tree.Node{doc.Root()})
	for _, e := range edges {
		if err := slide.SetNodeAttr(e.el, e.name, strconv.Itoa(e.is)); err != nil {
			return err
		}
	}
	return nil
}

// runEnds returns, for each paragraph i of moves with a known place, the
// last one of the run from i on that is still side by side in its order.
func runEnds(moves []int) []int {
	out := make([]int, len(moves))
	for i := len(moves) - 1; i >= 0; i-- {
		out[i] = i
		if i+1 < len(moves) && moves[i+1] == moves[i]+1 {
			out[i] = out[i+1]
		}
	}
	return out
}

// paragraphRange returns the first and the last paragraph a p:pRg names,
// and whether both are stated and in order.
func paragraphRange(prg *tree.Node) (first, last int, ok bool) {
	st, _ := prg.Attr("st")
	end, _ := prg.Attr("end")
	first, err := strconv.Atoi(strings.TrimSpace(st))
	if err != nil {
		return 0, 0, false
	}
	last, err = strconv.Atoi(strings.TrimSpace(end))
	return first, last, err == nil && first >= 0 && first <= last
}
