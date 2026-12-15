package ops

import (
	core "github.com/jhnoel/documentdriver/internal/ooxml/edit"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// inInput reports whether element n of part was parsed from the part's
// input bytes: false for one this plan made (placed new, parsed from a
// fragment or copied).
func (env *Env) inInput(part string, n *tree.Node) (bool, error) {
	doc, err := env.WS.Tree(part)
	if err != nil {
		return false, err
	}
	_, _, ok := n.SpanIn(doc)
	return ok, nil
}

// dropMadeEmpty removes element n of part, through h, when this plan
// made it and it is left with neither attributes nor content (the
// w:pPr made to hold a section break that was removed again), so that
// making something and removing it leaves the document as it was. An
// element the input had stays, empty or not.
func (env *Env) dropMadeEmpty(part string, h *core.Handle, n *tree.Node) error {
	if n == nil || n.HasAttrs() || n.FirstChild() != nil {
		return nil
	}
	in, err := env.inInput(part, n)
	if err != nil || in {
		return err
	}
	return h.RemoveNode(n)
}
