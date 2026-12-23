package ops

import (
	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/docx/view"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// hiddenParagraph refuses paragraph p, addressed as id, when read's
// markup does not show it: it lies in a vertically merged continuation
// cell that read folds into the rowspan of the cell above
// (view.Visibility, the rule read and find use), or in the copy of a text
// box stored for older programs or another form of content read leaves
// out, or in a text box of a comment, whose text read gives without
// addresses. An address read does
// not show is not_found, as one no paragraph holds is (R3).
func hiddenParagraph(p *tree.Node, id string) error {
	if inCommentBox(p) {
		return reject("not_found", "at", "paragraph not found: %s is in a text box of a comment, which read shows without addresses; no operation changes it", id)
	}
	v := view.NewVisibility(view.Markup)
	if v.Shown(p) {
		return nil
	}
	if v.Copy(p) {
		return reject("not_found", "at", "paragraph not found: %s is in the copy of a text box stored for older programs; address the paragraph as read shows it in the text box, and the copy follows", id)
	}
	if v.LeftOut(p) {
		return reject("not_found", "at", "paragraph not found: %s is in a form of its content that read leaves out (mc:AlternateContent); address the paragraphs read shows", id)
	}
	return reject("not_found", "at", "paragraph not found: %s is in a vertically merged cell that read shows as part of the cell above it; address the paragraphs of that cell", id)
}

// inCommentBox reports whether p is in a text box of a comment.
func inCommentBox(p *tree.Node) bool {
	boxed := false
	for a := p.Parent(); a != nil; a = a.Parent() {
		if model.IsW(a, "comment") {
			return boxed
		}
		boxed = boxed || model.IsW(a, "txbxContent")
	}
	return false
}
