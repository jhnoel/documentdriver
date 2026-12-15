package ops

import (
	"github.com/jhnoel/documentdriver/internal/docx/view"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// hiddenParagraph refuses paragraph p, addressed as id, when read's
// markup does not show it: it lies in a vertically merged continuation
// cell that read folds into the rowspan of the cell above
// (view.Visibility, the rule read and find use). An address read does
// not show is not_found, as one no paragraph holds is (R3).
func hiddenParagraph(p *tree.Node, id string) error {
	if view.NewVisibility(view.Markup).Shown(p) {
		return nil
	}
	return reject("not_found", "at", "paragraph not found: %s is in a vertically merged cell that read shows as part of the cell above it; address the paragraphs of that cell", id)
}
