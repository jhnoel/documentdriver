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
// the begin mark of the innermost field open there, which stands for the
// ones around it too; how many fields begun in an earlier paragraph end
// after it; and whether it lies in the instruction of one of them.
type fieldGap struct {
	open        *tree.Node
	late        int
	instruction bool
}

// sameFields returns g without what tells no two points in the same
// fields apart.
func (g fieldGap) sameFields() fieldGap {
	g.instruction = false
	return g
}

// gapsBeside returns what encloses the points of paragraph p just after
// (after) or just before each of nodes, in one walk of p.
func gapsBeside(p *tree.Node, nodes []*tree.Node, after bool) map[*tree.Node]fieldGap {
	type field struct {
		begin  *tree.Node
		result bool
	}
	type mark struct {
		gap             fieldGap
		ends, separates int
	}
	points := make(map[*tree.Node]*mark, len(nodes))
	for _, n := range nodes {
		points[n] = nil
	}
	var stack []field
	instructions := 0 // the open fields whose result has not begun
	// The marks so far of fields begun in an earlier paragraph.
	ends, separates := 0, 0
	point := func(c *tree.Node) {
		if _, ok := points[c]; !ok {
			return
		}
		m := &mark{ends: ends, separates: separates}
		if len(stack) > 0 {
			m.gap.open = stack[len(stack)-1].begin
		}
		m.gap.instruction = instructions > 0
		points[c] = m
	}
	fieldWalk(p, func(c *tree.Node) {
		if !after {
			point(c)
		}
		if !model.IsW(c, "fldChar") {
			return
		}
		top := len(stack) - 1
		switch model.AttrOr(c, "fldCharType") {
		case "begin":
			stack = append(stack, field{begin: c})
			instructions++
		case "separate":
			if top < 0 {
				separates++
			} else if !stack[top].result {
				stack[top].result = true
				instructions--
			}
		case "end":
			if top < 0 {
				ends++
				return
			}
			if !stack[top].result {
				instructions--
			}
			stack = stack[:top]
		}
	}, func(c *tree.Node) {
		if after {
			point(c)
		}
	})
	gaps := make(map[*tree.Node]fieldGap, len(nodes))
	for n, m := range points {
		if m != nil {
			m.gap.late = ends - m.ends
			m.gap.instruction = m.gap.instruction || separates > m.separates
			gaps[n] = m.gap
		}
	}
	return gaps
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
		if wanted {
			out = append(out, s)
		}
	}
	if len(out) == 0 {
		return nil
	}
	gaps := gapsBeside(p, out, after)
	return slices.DeleteFunc(out, func(s *tree.Node) bool { return gaps[s].instruction })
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
	outermost := map[fieldGap]*tree.Node{}
	gaps := gapsBeside(p, ends, true)
	for _, e := range ends {
		outermost[gaps[e].sameFields()] = e
	}
	gaps = gapsBeside(p, starts, false)
	for _, s := range slices.Backward(starts) {
		if e := outermost[gaps[s].sameFields()]; e != nil {
			return s, e
		}
	}
	return first, last
}
