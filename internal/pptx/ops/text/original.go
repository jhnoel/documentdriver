package text

import (
	"bytes"

	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/pptx/derive"
)

// originalParas returns the input's own bytes of branch i's paragraphs,
// from its first a:p to its last with whatever lies between, when the
// text body as the input held it (Object.OriginalTextBody) shows want:
// a text sent back, within one plan, to what read showed before is
// written as the input stored it, so the pair writes nothing (R2(b) for
// a text body), not as a rewrite that merges runs and drops proofing
// state and a:endParaRPr. body is the branch's text body now; its
// equations and fields must be the input's, since want numbers them. It returns
// nil when the input had no such text body or it shows something else.
func originalParas(o Object, i int, body *tree.Node, want Body, rels Rels, gone map[Mark]bool) ([]byte, error) {
	ob, err := o.OriginalTextBody(i)
	if err != nil || ob == nil {
		return nil, err
	}
	is, was := heldIn(body), heldIn(ob)
	if !sameEquations(is.eqs, was.eqs) || !sameEquations(is.flds, was.flds) {
		return nil, nil
	}
	if _, changed, err := build(ob, want, carryAll, rels, gone); err != nil || changed {
		// A body the input held that build refuses does not show want:
		// the plan's text is written as any other.
		return nil, nil
	}
	var first, last *tree.Node
	for c := range ob.ElementsSeq() {
		if derive.Is(c, derive.DML, "p") {
			if first == nil {
				first = c
			}
			last = c
		}
	}
	if first == nil {
		return nil, nil
	}
	var out bytes.Buffer
	for c := first; c != last.NextSibling(); c = c.NextSibling() {
		out.Write(c.Raw())
	}
	return out.Bytes(), nil
}
