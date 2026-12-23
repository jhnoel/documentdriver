package revise

import (
	"slices"

	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// isPropertyRecord reports whether n is a property-change record.
func isPropertyRecord(n *tree.Node) bool { return isRecord(n) }

// Revisions lists the revisions under scope in the order docxdriver's
// listing gives them (revisions.rs collect_revisions_in): per story
// paragraph its content wrappers, its paragraph-mark insertion and
// deletion, and the property records inside it; then the table rows'
// insertions and deletions; then the changes docxdriver leaves out
// (StructureRevisions).
func Revisions(scope *tree.Node) []*tree.Node {
	var out []*tree.Node
	for _, p := range model.ParagraphsIn(scope) {
		out = append(out, model.Descendants(p.Node, func(n *tree.Node) bool {
			return (model.IsRevIns(n) || model.IsRevDel(n)) && !model.InsidePPr(n, p.Node)
		})...)
		for _, m := range []*tree.Node{model.ParagraphMarkIns(p.Node), model.ParagraphMarkDel(p.Node)} {
			if m != nil {
				out = append(out, m)
			}
		}
		out = append(out, model.Descendants(p.Node, isPropertyRecord)...)
	}
	for _, row := range model.Descendants(scope, func(n *tree.Node) bool { return model.IsW(n, "tr") }) {
		out = append(out, model.RowRevisions(row)...)
	}
	return append(out, StructureRevisions(scope)...)
}

// structureRecords are the property-change records of tables, rows,
// cells and sections.
var structureRecords = map[string]bool{
	"tblPrChange": true, "tblGridChange": true, "tblPrExChange": true,
	"trPrChange": true, "tcPrChange": true, "sectPrChange": true,
}

// isCellMark reports whether n marks a cell as inserted, deleted or
// merged: a w:cellIns, w:cellDel or w:cellMerge of the cell's own w:tcPr,
// not of a snapshot's.
func isCellMark(n *tree.Node) bool {
	return (model.IsW(n, "cellIns") || model.IsW(n, "cellDel") || model.IsW(n, "cellMerge")) &&
		n.Parent() != nil && model.IsW(n.Parent(), "tcPr") && n.Parent().Parent() != nil && model.IsW(n.Parent().Parent(), "tc")
}

// StructureRevisions lists, in document order, the changes of tables,
// rows, cells and sections under scope that belong to no story
// paragraph and are no row insertion or deletion: the property records
// outside story paragraphs (one inside is listed with its paragraph), and
// every cell mark and w:tblPrExChange, also in a text box's table.
func StructureRevisions(scope *tree.Node) []*tree.Node {
	found := model.Descendants(scope, func(n *tree.Node) bool {
		return isCellMark(n) || model.IsElement(n) && model.IsW(n, n.Local()) && structureRecords[n.Local()]
	})
	if len(found) == 0 {
		return nil
	}
	story := map[*tree.Node]bool{}
	for _, p := range model.ParagraphsIn(scope) {
		story[p.Node] = true
	}
	return slices.DeleteFunc(found, func(n *tree.Node) bool {
		if !isPropertyRecord(n) {
			return false
		}
		for a := n.Parent(); a != nil && a != scope; a = a.Parent() {
			if story[a] {
				return true
			}
		}
		return false
	})
}
