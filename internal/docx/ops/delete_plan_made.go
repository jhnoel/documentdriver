package ops

import (
	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/docx/revise"
	core "github.com/jhnoel/documentdriver/internal/ooxml/edit"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// planMade reports whether paragraph p is wholly this plan's own: made
// new by an earlier operation (not a copy or split of an element the
// input held), its mark unrevised, and its content only plain runs
// (properties, text, tabs and breaks). In track mode such a paragraph is
// the author's pending insertion (revise.Reviser.OwnParagraph); in
// direct mode the operation that made it has accepted it already.
func planMade(ws *core.Workspace, p *tree.Node) bool {
	if !ws.Created(p) || ws.SourceOf(p) != nil || model.ParagraphMarkIns(p) != nil || model.ParagraphMarkDel(p) != nil {
		return false
	}
	for c := range p.ElementsSeq() {
		if model.IsW(c, "pPr") {
			continue
		}
		if !model.IsW(c, "r") {
			return false
		}
		for leaf := range c.ElementsSeq() {
			if !model.IsW(leaf, "rPr") && !model.IsW(leaf, "t") && !model.IsW(leaf, "tab") && !model.IsW(leaf, "br") {
				return false
			}
		}
	}
	return true
}

// markPlanMade gives paragraph p, which planMade reports wholly the
// plan's own, back the form track mode gives it: its mark and its runs
// the author's pending insertion. The revision core then deletes it as
// track mode does (removed outright, the previous paragraph untouched;
// rulings R2 and R9): direct mode accepted the insertion when the
// operation that made it ended, and deleting the accepted paragraph
// would take the previous paragraph's mark instead, rewriting that
// paragraph's identity, attributes and mark. The marks go with the
// paragraph; where the core keeps the paragraph, Finish accepts them.
func markPlanMade(r *revise.Reviser, h *core.Handle, p *tree.Node) error {
	if _, err := r.MarkParagraph(h, p, "ins"); err != nil {
		return err
	}
	var runs []*tree.Node
	for c := range p.ElementsSeq() {
		if model.IsW(c, "r") {
			runs = append(runs, c)
		}
	}
	if len(runs) == 0 {
		return nil
	}
	_, err := r.Insert(h, runs)
	return err
}
