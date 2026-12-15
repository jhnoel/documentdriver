package view

import (
	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// runHoldsContent reports whether run holds content: something read's
// markup shows for it (rulings B17, B24). That is text that is not
// empty, a break, a tab or an inline element: any child but properties,
// markers (the rendered page break cache, proofing marks, a comment
// reference, range markers, and a field's characters and code, whose
// field read shows by its result runs or its placeholder) and a text
// element with no text (w:t or w:delText, which shows nothing). A run
// without content formats nothing, so its formatting is not lifted onto
// the paragraph, as the paragraph mark's is not; a paragraph none of
// whose runs holds content shows no run CSS.
func runHoldsContent(run *tree.Node) bool {
	for ch := range run.ChildrenSeq() {
		if !model.IsElement(ch) {
			continue
		}
		switch model.Classify(ch) {
		case model.KindMarker, model.KindProps:
			continue
		case model.KindText:
			if model.TextContent(ch) == "" {
				continue
			}
		}
		return true
	}
	return false
}

// hiddenIn reports whether view v hides the content of n, a revision
// wrapper: a deletion in the final view, an insertion in the original
// (as the emitter hides them). The body, headers and footers of those
// views are rendered settled, with no such wrapper left; notes, and a
// document whose copy cannot be settled, are rendered as stored.
func hiddenIn(n *tree.Node, v View) bool {
	switch v {
	case Final:
		return model.IsRevDel(n)
	case Original:
		return model.IsRevIns(n)
	}
	return false
}
