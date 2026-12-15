package view

import (
	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// runHoldsContent reports whether run holds content: text, a break, a
// tab or an inline element (any child but properties and markers: the
// rendered page break cache, proofing marks, a comment reference, range
// markers, and a field's characters and code, whose field read shows by
// its result runs). A run without content formats nothing, so its
// formatting is not lifted onto the paragraph (ruling B17), as the
// paragraph mark's is not.
func runHoldsContent(run *tree.Node) bool {
	for ch := range run.ChildrenSeq() {
		if !model.IsElement(ch) {
			continue
		}
		switch model.Classify(ch) {
		case model.KindMarker, model.KindProps:
			continue
		}
		return true
	}
	return false
}
