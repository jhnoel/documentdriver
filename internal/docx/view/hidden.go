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
// paragraphs read shows (R3). In the final and original views read also
// renders from a settled copy of the main document (settleMain), so a
// paragraph a tracked change removes or joins into the next has no
// address there; Visibility from ForDocument judges by that copy. apply
// resolves addresses of the markup view, where neither applies.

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

// Visibility answers, for one view, whether read shows a paragraph with
// its own address. It caches what it judges (each table's hidden cells,
// each block list's hidden paragraphs), so one Visibility serves a whole
// listing; it must not outlive an edit to what it has judged.
type Visibility struct {
	view   View
	tables map[*tree.Node]map[*tree.Node]bool
	// blocks are the paragraphs each block list (keyed by its container)
	// leaves out in an unsettled render (blockStep).
	blocks map[*tree.Node]map[*tree.Node]bool
	// main is the root of the main document whose paragraphs kept
	// judges; nil when read renders the view unsettled.
	main *tree.Node
	// settled is the settled copy of the main document read renders the
	// view from; nil when it renders unsettled.
	settled *model.XML
	// kept are the main document's paragraphs whose address the settled
	// render of the view shows (ForDocument).
	kept map[*tree.Node]bool
}

// NewVisibility returns a Visibility for view v that judges a paragraph
// by the unsettled rules alone: the tables (hiddenCells) and, outside
// markup, the block lists (blockStep). In the markup view this is what
// read shows; ForDocument is exact in every view.
func NewVisibility(v View) *Visibility {
	return &Visibility{view: v, tables: map[*tree.Node]map[*tree.Node]bool{}, blocks: map[*tree.Node]map[*tree.Node]bool{}}
}

// ForDocument returns the Visibility of read's render of d in view v.
// read renders the final and original views from a settled copy of the
// main document (renderSettled); a main-document paragraph is then shown
// when the copy keeps a paragraph carrying its address outside a cell
// the copy's tables hide. A paragraph a tracked change removes, or joins
// into the next by removing its mark, is not shown. Other stories, and
// every story when no copy can be settled, are judged by NewVisibility's
// rules, which are how read renders them.
func ForDocument(d *model.Document, v View) (*Visibility, error) {
	s := NewVisibility(v)
	if v == Markup {
		return s, nil
	}
	cp, orig, ok, err := settleMain(d, v)
	if err != nil {
		return nil, err
	}
	if !ok {
		return s, nil
	}
	copyShown := NewVisibility(v)
	s.main = d.XML.Root()
	s.settled = cp
	s.kept = map[*tree.Node]bool{}
	for _, c := range cp.AllParagraphs() {
		if o, ok := orig[c]; ok && copyShown.Shown(c) {
			s.kept[o] = true
		}
	}
	return s, nil
}

// Shown reports whether read shows paragraph p, with its own address,
// in the view: for a main-document paragraph of a settled view, whether
// the settled copy keeps it (ForDocument); otherwise false when p lies,
// at any depth, inside a cell hiddenCells leaves out of its table, or,
// outside markup, when its block list joins it into the next paragraph
// or drops it (blockStep).
func (s *Visibility) Shown(p *tree.Node) bool {
	if s.kept != nil && s.inMain(p) {
		return s.kept[p]
	}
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
	if s.view == Markup {
		return true
	}
	c := blockContainer(p)
	if c == nil {
		return true
	}
	hidden, ok := s.blocks[c]
	if !ok {
		hidden = map[*tree.Node]bool{}
		if model.IsW(c, "body") {
			for _, list := range partitionSections(c) {
				hiddenInBlocks(list, s.view, hidden)
			}
		} else {
			hiddenInBlocks(effectiveBlockChildren(c), s.view, hidden)
		}
		s.blocks[c] = hidden
	}
	return !hidden[p]
}

// Settled returns the settled copy of the main document that read renders
// the view from (ForDocument), or nil when read renders the view from the
// document itself. Its sections name the headers and footers the view
// shows, and its note references the notes.
func (s *Visibility) Settled() *model.XML { return s.settled }

// inMain reports whether p lies in the main document s.kept judges.
func (s *Visibility) inMain(p *tree.Node) bool {
	for n := p; n != nil; n = n.Parent() {
		if n == s.main {
			return true
		}
	}
	return false
}

// blockContainer returns the element whose block list (effectiveStoryChildren)
// holds paragraph p: its nearest ancestor that is not a content control,
// custom XML or alternate content wrapper, or nil.
func blockContainer(p *tree.Node) *tree.Node {
	for n := p.Parent(); n != nil; n = n.Parent() {
		switch {
		case model.IsW(n, "sdt"), model.IsW(n, "sdtContent"), model.IsW(n, "customXml"),
			model.IsLocal(n, "AlternateContent"), model.IsLocal(n, "Choice"), model.IsLocal(n, "Fallback"):
			continue
		}
		return n
	}
	return nil
}

// hiddenInBlocks adds to hidden the paragraphs of block list children
// that read does not show with their own address in view v: a paragraph
// the view drops, and every paragraph of a group but the last
// (blockStep).
func hiddenInBlocks(children []*tree.Node, v View, hidden map[*tree.Node]bool) {
	for i := 0; i < len(children); {
		kind, size := blockStep(children, i, v)
		switch kind {
		case blockVanished:
			hidden[children[i]] = true
		case blockGroup:
			for _, p := range children[i : i+size-1] {
				hidden[p] = true
			}
		}
		i += size
	}
}
