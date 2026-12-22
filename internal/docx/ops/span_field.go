package ops

import (
	"slices"

	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// Complex fields: the runs from a begin w:fldChar over the instruction,
// a separate w:fldChar and the result to an end w:fldChar. An update
// writes the result anew, so what an operation adds beside the result
// goes beside the whole field.

// fieldMarks calls visit with every w:fldChar of n that belongs to its
// paragraph, in document order: of an mc:AlternateContent only the
// effective branch's, none of a nested paragraph or an object.
func fieldMarks(n *tree.Node, visit func(mark *tree.Node, kind string)) {
	fieldWalk(n, func(n *tree.Node) {
		if model.IsW(n, "fldChar") {
			visit(n, model.AttrOr(n, "fldCharType"))
		}
	}, func(*tree.Node) {})
}

// fieldWalk calls enter and leave around n and each element below it that
// fieldMarks looks at.
func fieldWalk(n *tree.Node, enter, leave func(*tree.Node)) {
	enter(n)
	defer leave(n)
	if model.IsLocal(n, "AlternateContent") {
		if b := model.AlternateContentBranch(n); b != nil {
			fieldWalk(b, enter, leave)
		}
		return
	}
	for c := range n.ElementsSeq() {
		switch model.Classify(c) {
		case model.KindStory, model.KindObject, model.KindProps, model.KindText:
			enter(c)
			leave(c)
		default:
			fieldWalk(c, enter, leave)
		}
	}
}

// showsNothing reports whether n holds no text, object or unknown content.
func showsNothing(n *tree.Node) bool {
	shows := false
	n.Walk(func(c *tree.Node) bool {
		if shows || !model.IsElement(c) {
			return false
		}
		switch model.Classify(c) {
		case model.KindMarker, model.KindProps:
			return false
		case model.KindText:
			shows = shows || model.TextContent(c) != ""
			return false
		case model.KindWrapper:
			return true
		}
		shows = true
		return false
	})
	return !shows
}

// fieldGap is what encloses a point between two elements of a paragraph:
// the begin marks of the fields open there, innermost last; how many
// fields begun in an earlier paragraph end after it; and whether it lies
// in the instruction of one of them.
type fieldGap struct {
	open        []*tree.Node
	late        int
	instruction bool
}

// equal reports whether a and b lie in the same fields.
func (a fieldGap) equal(b fieldGap) bool {
	return a.late == b.late && slices.Equal(a.open, b.open)
}

// gapBeside returns what encloses the point of paragraph p just after
// (after) or just before n.
func gapBeside(p, n *tree.Node, after bool) fieldGap {
	type field struct {
		begin  *tree.Node
		result bool
	}
	var gap fieldGap
	var stack []field
	outer := -1 // the fields of the gap still open, once the point is passed
	point := func() {
		for _, f := range stack {
			gap.open = append(gap.open, f.begin)
			gap.instruction = gap.instruction || !f.result
		}
		outer = len(stack)
	}
	fieldWalk(p, func(c *tree.Node) {
		if c == n && !after {
			point()
		}
		if !model.IsW(c, "fldChar") {
			return
		}
		switch model.AttrOr(c, "fldCharType") {
		case "begin":
			stack = append(stack, field{begin: c})
		case "separate":
			if len(stack) > 0 {
				stack[len(stack)-1].result = true
			} else if outer >= 0 {
				gap.instruction = true
			}
		case "end":
			if len(stack) > 0 {
				stack = stack[:len(stack)-1]
			} else if outer >= 0 {
				gap.late++
			}
		}
	}, func(c *tree.Node) {
		if c == n && after {
			point()
		}
	})
	return gap
}

// outOfFields returns the siblings of n in paragraph p that end (after) or
// begin the fields whose result n is the last or the first content of,
// innermost field first: beside each of them is outside that field. None
// is given that lies in another field's instruction.
func outOfFields(p, n *tree.Node, after bool) []*tree.Node {
	step, want, stop := (*tree.Node).PrevSibling, "begin", "end"
	if after {
		step, want, stop = (*tree.Node).NextSibling, "end", "begin"
	}
	var out []*tree.Node
	for s := step(n); s != nil; s = step(s) {
		if !model.IsElement(s) {
			continue
		}
		if !showsNothing(s) {
			break
		}
		wanted, stopped := false, false
		fieldMarks(s, func(_ *tree.Node, kind string) {
			wanted = wanted || kind == want
			stopped = stopped || kind == stop
		})
		if stopped {
			break
		}
		if wanted && !gapBeside(p, s, after).instruction {
			out = append(out, s)
		}
	}
	return out
}

// besideField returns the element to place new content beside instead of
// n: the last of outOfFields, or n when it ends (begins) no field's result.
func besideField(p, n *tree.Node, after bool) *tree.Node {
	if out := outOfFields(p, n, after); len(out) > 0 {
		return out[len(out)-1]
	}
	return n
}

// rangeEdges returns the elements the markers of a range over first to
// last of paragraph p go beside: first and last, or, where they begin and
// end field results, the outermost elements outside those fields that
// leave both markers in the same fields.
func rangeEdges(p, first, last *tree.Node) (start, end *tree.Node) {
	starts := append([]*tree.Node{first}, outOfFields(p, first, false)...)
	ends := append([]*tree.Node{last}, outOfFields(p, last, true)...)
	if len(starts)+len(ends) == 2 {
		return first, last
	}
	for _, s := range slices.Backward(starts) {
		in := gapBeside(p, s, false)
		for _, e := range slices.Backward(ends) {
			if in.equal(gapBeside(p, e, true)) {
				return s, e
			}
		}
	}
	return first, last
}
