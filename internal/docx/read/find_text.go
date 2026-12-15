package read

import (
	"strings"

	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// shownParagraphText returns paragraph p's text in view v as read's
// markup shows it, in find's text form (contract §6): a character as
// itself, a tab "\t", a line break (w:br, w:cr) "\n", and every object
// read shows as an element one U+FFFC. It counts run content as read's
// renderer emits it (internal/docx/view, emitter.runChildren and
// emitter.content), which is where it differs from model.ParagraphText,
// the paragraph's own text that select matches (ruling B76): run content
// outside a run is not counted (model.HasContentOutsideRun), and an
// mc:AlternateContent inside a run is the one object read shows for it,
// whatever its branches hold. Deleted content counts in the views that
// show it, as model.ParagraphText counts it.
func shownParagraphText(p *tree.Node, v model.View) string {
	var b strings.Builder
	appendShown(p, v, false, false, &b)
	return b.String()
}

// appendShown appends to b the shown text of n's children, paragraph
// content outside any run (shownParagraphText); inIns and inDel say
// whether n is inside an insertion or a deletion. It recurses only over
// a tree the tokenizer built.
func appendShown(n *tree.Node, v model.View, inIns, inDel bool, b *strings.Builder) {
	for c := range n.ChildrenSeq() {
		switch {
		case !model.IsElement(c), model.IsW(c, "p"), model.Classify(c) == model.KindProps:
		case model.IsRevIns(c):
			appendShown(c, v, true, inDel, b)
		case model.IsRevDel(c):
			appendShown(c, v, inIns, true, b)
		case model.IsW(c, "r"):
			appendRun(c, v, inIns, inDel, b)
		case model.IsLocal(c, "oMath"), model.IsLocal(c, "oMathPara"):
			if shownIn(v, false, inIns, inDel) {
				b.WriteString(model.ObjectChar)
			}
		case model.IsLocal(c, "AlternateContent"):
			if br := model.AlternateContentBranch(c); br != nil {
				appendShown(br, v, inIns, inDel, b)
			}
		case model.IsRunContent(c):
			// Outside a run: not shown, not counted (B76 (d)).
		default:
			appendShown(c, v, inIns, inDel, b)
		}
	}
}

// appendRun appends to b the shown text of run r's children: what read's
// renderer emits for each (shownParagraphText).
func appendRun(r *tree.Node, v model.View, inIns, inDel bool, b *strings.Builder) {
	for c := range r.ChildrenSeq() {
		switch {
		case !model.IsElement(c):
		case model.IsW(c, "ruby"):
			// Its base and annotation hold runs of their own.
			appendShown(c, v, inIns, inDel, b)
		case model.IsLocal(c, "AlternateContent"), model.Classify(c) == model.KindUnknown:
			// One object, as read shows an opaque element for each.
			if shownIn(v, false, inIns, inDel) {
				b.WriteString(model.ObjectChar)
			}
		case model.IsRunContent(c):
			text, deleted, _ := model.LeafText(c)
			if shownIn(v, deleted, inIns, inDel) {
				b.WriteString(text)
			}
		}
	}
}

// shownIn reports whether content shows in view v: deleted is w:delText,
// inIns and inDel whether it is inside an insertion or a deletion (as
// model.ParagraphText decides).
func shownIn(v model.View, deleted, inIns, inDel bool) bool {
	return !deleted && v == model.Current && !inDel || v == model.Baseline && !inIns || v == model.All
}
