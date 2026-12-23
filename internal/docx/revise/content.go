package revise

import (
	"slices"

	docxedit "github.com/jhnoel/documentdriver/internal/docx/edit"
	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/ooxml/edit"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// rangeMarkers keep their place, collapsed, when the content around them
// goes: their counterpart may sit outside the removed content.
var rangeMarkers = []string{
	"bookmarkStart", "bookmarkEnd", "commentRangeStart", "commentRangeEnd",
	"moveFromRangeStart", "moveFromRangeEnd", "moveToRangeStart", "moveToRangeEnd",
	"permStart", "permEnd",
}

// isRangeMarker reports whether n is one of the range markers.
func isRangeMarker(n *tree.Node) bool {
	return slices.ContainsFunc(rangeMarkers, func(l string) bool { return model.IsW(n, l) })
}

// below reports whether some node from n up to (not including) top
// satisfies is.
func below(n, top *tree.Node, is func(*tree.Node) bool) bool {
	for a := n; a != nil && a != top; a = a.Parent() {
		if is(a) {
			return true
		}
	}
	return false
}

// otherStory reports whether a is a textbox story or fallback branch.
func otherStory(a *tree.Node) bool {
	return model.IsW(a, "txbxContent") || model.IsLocal(a, "Fallback")
}

// removeContent removes n and its content without breaking what pairs
// with it from outside (segments.rs remove_content): range markers stay in
// place, comment references stay in a bare run, and a field n cuts in two
// loses its remaining field characters and code.
func (s *settler) removeContent(n *tree.Node) error {
	inOwnStory := func(d *tree.Node) bool { return !below(d, n, otherStory) }
	markers := model.Descendants(n, func(d *tree.Node) bool {
		return isRangeMarker(d) && inOwnStory(d) && !below(d, n, func(a *tree.Node) bool { return model.IsW(a, "r") })
	})
	orphans := brokenFieldParts(n)
	parent := n.Parent()
	if parent == nil {
		return nil
	}
	for _, m := range markers {
		if err := s.h.PutBefore(m, n); err != nil {
			return wrap(err)
		}
	}
	if err := keepReferences(s.h, n); err != nil {
		return err
	}
	if err := s.remove(n); err != nil {
		return err
	}
	for _, part := range orphans {
		run := part.Parent()
		if run != nil && !model.IsW(run, "r") {
			run = nil
		}
		if err := s.remove(part); err != nil {
			return err
		}
		if run != nil && onlyRunProperties(run) {
			if err := s.remove(run); err != nil {
				return err
			}
		}
	}
	return nil
}

// keepReferences moves the comment references in n, which is about to go,
// just before it, each in a bare run: a comment stays until it is deleted
// itself. References in a text box go with it.
func keepReferences(h *edit.Handle, n *tree.Node) error {
	for _, ref := range model.Descendants(n, func(d *tree.Node) bool {
		return model.IsW(d, "commentReference") && !below(d, n, otherStory)
	}) {
		if err := h.PutBefore(ref, n); err != nil {
			return wrap(err)
		}
		if _, err := h.Wrap(ref, ref, docxedit.W("r"), nil); err != nil {
			return wrap(err)
		}
	}
	return nil
}

// onlyRunProperties reports whether a run holds only run properties.
func onlyRunProperties(run *tree.Node) bool {
	for _, c := range run.Children() {
		if model.IsElement(c) && !model.IsW(c, "rPr") {
			return false
		}
	}
	return true
}

// brokenFieldParts returns the field characters and code outside n of the
// fields n cuts in two (some, but not all, of their begin, separate and end
// inside it).
func brokenFieldParts(n *tree.Node) []*tree.Node {
	if wholeFields(n) {
		return nil
	}
	story := ancestorWhere(n, func(a *tree.Node) bool { return model.IsW(a, "txbxContent") })
	if story == nil {
		for r := n; r != nil; r = r.Parent() {
			if r.Parent() != nil && r.Parent().Kind() == tree.DocumentNode {
				story = r
			}
		}
	}
	if story == nil {
		return nil
	}
	inside := func(d *tree.Node) bool { return below(d, nil, func(a *tree.Node) bool { return a == n }) }
	// seq is the story's field characters and code in order. A field's
	// code runs from the one after its begin up to (not including) its
	// separate or, without one, its end; until it meets one, to the end.
	type field struct {
		own      []*tree.Node
		from, to int
	}
	var seq []*tree.Node
	var fields []*field
	var open []*field
	story.Walk(func(d *tree.Node) bool {
		if d == story {
			return true
		}
		fieldChar := model.IsW(d, "fldChar")
		code := model.IsW(d, "instrText") || model.IsW(d, "delInstrText")
		if !fieldChar && !code || below(d, story, otherStory) {
			return true
		}
		at := len(seq)
		seq = append(seq, d)
		if !fieldChar {
			return true
		}
		kind := model.AttrOr(d, "fldCharType")
		if kind == "begin" {
			f := &field{own: []*tree.Node{d}, from: at + 1, to: -1}
			fields = append(fields, f)
			open = append(open, f)
			return true
		}
		if kind != "separate" && kind != "end" || len(open) == 0 {
			return true
		}
		f := open[len(open)-1]
		f.own = append(f.own, d)
		if f.to < 0 {
			f.to = at
		}
		if kind == "end" {
			open = open[:len(open)-1]
		}
		return true
	})
	// The code of the fields n cuts, as the changes of depth along seq: the
	// code of nested fields overlaps.
	depth := make([]int, len(seq)+1)
	broken := map[*tree.Node]bool{}
	for _, f := range fields {
		in := slices.ContainsFunc(f.own, inside)
		out := slices.ContainsFunc(f.own, func(d *tree.Node) bool { return !inside(d) })
		if !in || !out {
			continue
		}
		for _, d := range f.own {
			broken[d] = true
		}
		if f.to < 0 {
			f.to = len(seq)
		}
		depth[f.from]++
		depth[f.to]--
	}
	var parts []*tree.Node
	cut := 0
	for i, d := range seq {
		cut += depth[i]
		if (cut > 0 || broken[d]) && !inside(d) {
			parts = append(parts, d)
		}
	}
	return parts
}

// wholeFields reports whether each field character in n belongs to a field
// that begins and ends in n, or there is none: n cuts no field then.
func wholeFields(n *tree.Node) bool {
	depth, whole := 0, true
	n.Walk(func(d *tree.Node) bool {
		if !whole || otherStory(d) {
			return false
		}
		if model.IsW(d, "fldChar") {
			switch model.AttrOr(d, "fldCharType") {
			case "begin":
				depth++
			case "separate":
				whole = depth > 0
			case "end":
				depth--
				whole = depth >= 0
			}
		}
		return whole
	})
	return whole && depth == 0
}

// ancestorWhere returns the nearest ancestor of n (excluding n) that is
// satisfies, or nil.
func ancestorWhere(n *tree.Node, is func(*tree.Node) bool) *tree.Node {
	for a := n.Parent(); a != nil; a = a.Parent() {
		if is(a) {
			return a
		}
	}
	return nil
}

// undeleteLeaves turns the deleted text and field code under root back
// into live w:t and w:instrText (segments.rs mark_deleted_leaves), except
// inside text boxes. root itself is not renamed.
func (s *settler) undeleteLeaves(root *tree.Node) error {
	return wrap(markLeaves(s.h, root, false))
}

// markLeaves renames the run leaves under root (root excluded) for a
// tracked deletion (del: w:t to w:delText, w:instrText to w:delInstrText)
// or its rejection (the reverse). A text box is its own story with its own
// revisions, so leaves inside one are left alone; so are those of a
// deletion in the rejected one, which is pending until it is settled.
func markLeaves(h *edit.Handle, root *tree.Node, del bool) error {
	from, to := [2]string{"delText", "delInstrText"}, [2]string{"t", "instrText"}
	if del {
		from, to = to, from
	}
	type leaf struct {
		n  *tree.Node
		to string
	}
	var leaves []leaf
	root.Walk(func(d *tree.Node) bool {
		if !del && model.IsRevDel(d) {
			return false
		}
		if d == root {
			return true
		}
		k := slices.IndexFunc(from[:], func(l string) bool { return model.IsW(d, l) })
		if k < 0 || below(d, root, func(a *tree.Node) bool { return model.IsW(a, "txbxContent") }) {
			return true
		}
		leaves = append(leaves, leaf{d, to[k]})
		return true
	})
	for _, l := range leaves {
		if l.n.Parent() == nil {
			continue
		}
		if err := h.Rename(l.n, l.to); err != nil {
			return err
		}
	}
	return nil
}
