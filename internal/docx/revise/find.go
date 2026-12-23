package revise

import (
	"slices"

	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// isPropertyRecord reports whether n is a property-change record.
func isPropertyRecord(n *tree.Node) bool { return isRecord(n) }

// Revisions lists the revisions under scope in the order docxdriver's
// listing gives them (revisions.rs collect_revisions_in): per paragraph
// (Paragraphs) its content wrappers, its paragraph-mark insertion and
// deletion, the property records inside it, and the mark of its inserted
// numbering; then the table rows'
// insertions and deletions; then the changes docxdriver leaves out
// (StructureRevisions). The branches read does not show
// (model.TextBoxes.IsCopy) are left out.
func Revisions(scope *tree.Node) []*tree.Node {
	var out []*tree.Node
	boxes := model.FindTextBoxes(scope)
	for _, p := range Paragraphs(scope, boxes) {
		out = append(out, Own(p.Node, boxes, func(n *tree.Node) bool {
			return (model.IsRevIns(n) || model.IsRevDel(n)) && !model.InsidePPr(n, p.Node)
		})...)
		for _, m := range []*tree.Node{model.ParagraphMarkIns(p.Node), model.ParagraphMarkDel(p.Node)} {
			if m != nil {
				out = append(out, m)
			}
		}
		out = append(out, Own(p.Node, boxes, isPropertyRecord)...)
		if m := NumberingMark(p.Node); m != nil {
			out = append(out, m)
		}
	}
	for _, row := range Shown(scope, boxes, func(n *tree.Node) bool { return model.IsW(n, "tr") }) {
		out = append(out, model.RowRevisions(row)...)
	}
	return append(out, StructureRevisions(scope, boxes)...)
}

// Paragraphs returns the story paragraphs under scope, each followed by
// those of the text boxes it holds (boxes, FindTextBoxes of scope). A
// text box's paragraph has the index of the story paragraph holding it.
func Paragraphs(scope *tree.Node, boxes *model.TextBoxes) []model.Paragraph {
	story := model.ParagraphsIn(scope)
	if len(boxes.List) == 0 {
		return story
	}
	held := boxes.ByHost()
	var out []model.Paragraph
	var add func(p model.Paragraph)
	add = func(p model.Paragraph) { // as deep as the boxes nest
		out = append(out, p)
		for _, b := range held[p.Node] {
			for _, q := range model.ParagraphsIn(b) {
				add(model.Paragraph{Index: p.Index, Node: q.Node})
			}
		}
	}
	for _, p := range story {
		add(p)
	}
	return out
}

// NumberingMark returns the w:ins of paragraph p's w:numPr, which records
// that its numbering was inserted, or nil.
func NumberingMark(p *tree.Node) *tree.Node {
	n := p
	for _, local := range []string{"pPr", "numPr", "ins"} {
		if n = model.ChildW(n, local); n == nil {
			return nil
		}
	}
	return n
}

// Own returns the descendants of paragraph p that keep picks, those
// inside a text box left out: they belong to its paragraphs and tables.
// So are those of the branches read does not show (boxes).
func Own(p *tree.Node, boxes *model.TextBoxes, keep func(*tree.Node) bool) []*tree.Node {
	var out []*tree.Node
	p.Walk(func(n *tree.Node) bool {
		if model.IsW(n, "txbxContent") || boxes.IsCopy(n) {
			return false
		}
		if n != p && keep(n) {
			out = append(out, n)
		}
		return true
	})
	return out
}

// Shown returns the descendants of scope that keep picks, but for those
// in the branches read does not show.
func Shown(scope *tree.Node, boxes *model.TextBoxes, keep func(*tree.Node) bool) []*tree.Node {
	var out []*tree.Node
	scope.Walk(func(n *tree.Node) bool {
		if boxes.IsCopy(n) {
			return false
		}
		if n != scope && keep(n) {
			out = append(out, n)
		}
		return true
	})
	return out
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
// outside paragraphs (one inside is listed with its paragraph), and
// every cell mark and w:tblPrExChange. boxes are scope's text boxes,
// whose tables count and whose stored copies do not.
func StructureRevisions(scope *tree.Node, boxes *model.TextBoxes) []*tree.Node {
	found := Shown(scope, boxes, func(n *tree.Node) bool {
		return isCellMark(n) || model.IsElement(n) && model.IsW(n, n.Local()) && structureRecords[n.Local()]
	})
	if len(found) == 0 {
		return nil
	}
	story := map[*tree.Node]bool{}
	for _, p := range Paragraphs(scope, boxes) {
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
			if model.IsW(a, "txbxContent") {
				return false
			}
		}
		return false
	})
}
