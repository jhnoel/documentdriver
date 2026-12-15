package view

import (
	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// Which table cells read shows. read renders a vertically merged
// continuation cell (w:vMerge without restart) under a restart cell
// above it as part of that cell's rowspan, so neither the continuation
// cell nor its paragraphs appear in the markup; in the final and
// original views a row the view removes is left out with its cells.
// renderTable, find and apply's paragraph resolution all judge this
// through hiddenCells, so find lists and apply accepts exactly the
// paragraphs read shows (R3).

// hiddenCells returns the cells (w:tc) of table t that read leaves out
// in view v: the continuation cells a rowspan above covers, and, outside
// markup, the cells of rows the view removes. It walks rows the way
// renderTable does.
func hiddenCells(t *tree.Node, v View) map[*tree.Node]bool {
	var rows [][]cellInfo
	for _, r := range effectiveStoryChildren(t, "tr") {
		rows = append(rows, cellInfos(r))
	}
	rowNodes := childrenW(t, "tr")
	hidden := map[*tree.Node]bool{}
	covered := map[uint32]uint32{}
	type run struct{ col, left uint32 }
	for ri, row := range rows {
		if ri < len(rowNodes) && v != Markup && model.RowGoes(rowNodes[ri], v == Final) {
			for _, cell := range row {
				hidden[cell.node] = true
			}
			continue
		}
		var pending []run
		for _, cell := range row {
			if cell.cont && covered[cell.gridStart] > 0 {
				hidden[cell.node] = true
				continue
			}
			if cell.restart {
				if span := rowspanOf(rows, ri, cell.gridStart); span > 1 {
					pending = append(pending, run{cell.gridStart, span - 1})
				}
			}
		}
		for col, left := range covered {
			if left <= 1 {
				delete(covered, col)
			} else {
				covered[col] = left - 1
			}
		}
		for _, p := range pending {
			covered[p.col] = p.left
		}
	}
	return hidden
}

// Visibility answers, for one view, whether read shows a paragraph as
// far as tables decide it. It caches each table's hidden cells, so one
// Visibility serves a whole listing; it must not outlive an edit to a
// table it has judged.
type Visibility struct {
	view   View
	tables map[*tree.Node]map[*tree.Node]bool
}

// NewVisibility returns a Visibility for view v.
func NewVisibility(v View) *Visibility {
	return &Visibility{view: v, tables: map[*tree.Node]map[*tree.Node]bool{}}
}

// Shown reports whether read shows paragraph p in the view: false when p
// lies, at any depth, inside a cell hiddenCells leaves out of its table.
func (s *Visibility) Shown(p *tree.Node) bool {
	for n := p.Parent(); n != nil; n = n.Parent() {
		if !model.IsW(n, "tc") {
			continue
		}
		t := n.Parent()
		for t != nil && !model.IsW(t, "tbl") {
			t = t.Parent()
		}
		if t == nil {
			continue
		}
		hidden, ok := s.tables[t]
		if !ok {
			hidden = hiddenCells(t, s.view)
			s.tables[t] = hidden
		}
		if hidden[n] {
			return false
		}
	}
	return true
}
