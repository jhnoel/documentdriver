package edit

import (
	"fmt"
	"strconv"

	core "github.com/jhnoel/documentdriver/internal/ooxml/edit"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/vsdx/sheet"
	"github.com/jhnoel/documentdriver/internal/vsdx/vsd"
)

// Settling written cells (docs/design.md R2, rulings A5, D8, D9). The
// cell writers record each shape or page sheet whose cells they wrote;
// after the plan's last operation SettleCells offers every cell of
// those sheets that the plan changed or made to a judge from the
// operations layer, which knows what read shows of a cell:
//
//   - a cell of the input whose value reads as the input's (a value set
//     and set back, a place cell group.create rewrote and group.ungroup
//     wrote back) gets the input's own bytes back: its V, U and F as the
//     input wrote them, so an F='Inh' the write dropped returns and a
//     17-digit value is not left in another spelling (R2(b));
//   - a cell the plan made whose value the shape shows without it (from
//     its master or style) is removed, with the Row and Section the plan
//     made for it once they are empty (R2(a)).
//
// A sheet the plan made itself (a shape object.add inserted, a group
// group.create made) is left as written.

// writtenSheet is one shape or page sheet element whose cells the plan
// wrote, and its part.
type writtenSheet struct {
	part string
	el   *tree.Node
}

// noteWritten records that the plan writes cells of the sheet el of
// part, once per element, in first-write order.
func (w *Workspace) noteWritten(part string, el *tree.Node) {
	if w.sheetSeen == nil {
		w.sheetSeen = map[*tree.Node]bool{}
	}
	if w.sheetSeen[el] {
		return
	}
	w.sheetSeen[el] = true
	w.sheets = append(w.sheets, writtenSheet{part: part, el: el})
}

// cellTarget returns the core's target handle on the sheet el of part
// (labelled label) for a cell write, recording el for SettleCells.
func (w *Workspace) cellTarget(part, label string, el *tree.Node) *core.Handle {
	w.noteWritten(part, el)
	return w.core.Target(part, label, []*tree.Node{el})
}

// Settlement is a judge's ruling on one written cell (SettleCells).
type Settlement int

// The rulings of a SettleCells judge.
const (
	// Keep leaves the cell as the plan wrote it.
	Keep Settlement = iota
	// Restore puts back the input's V, U and F of a cell of the input.
	Restore
	// Drop removes a cell the plan made.
	Drop
)

// WrittenCell is one cell SettleCells offers its judge: the sheet it
// belongs to (a Shape or PageSheet element), its key in that sheet,
// whether the plan made it, its V, U and F now, and, for a cell of the
// input, the V, U and F the input stored ("" for an attribute it had
// not; HadV says whether it had a V).
type WrittenCell struct {
	Sheet *tree.Node
	Key   sheet.Key
	Made  bool
	// PageSheet is true for a cell of a page's PageSheet (pages.xml).
	PageSheet           bool
	V, U, F             string
	OrigV, OrigU, OrigF string
	HadV                bool
}

// SettleCells offers judge each cell the plan changed or made in the
// sheets of the input whose cells it wrote, and carries out its
// rulings: Restore puts the input's V, U and F of an input cell back
// byte for byte (core.Handle.RestoreAttr), Drop removes a cell the
// plan made, then the Row and the Section that held it when the plan
// made them and they are now empty. A ruling that does not fit the
// cell (Restore of a made cell, Drop of an input cell) is ignored. A
// sheet that is no longer in its part's tree, or that the plan made,
// is skipped. Each sheet is walked once, into changed or made elements
// only, not into its nested shapes. Call it after the plan's last
// operation, before anything decides which parts the plan wrote.
func (w *Workspace) SettleCells(judge func(WrittenCell) Settlement) error {
	for _, s := range w.sheets {
		d, err := w.core.Tree(s.part)
		if err != nil {
			return fmt.Errorf("vsdx edit: %w", err)
		}
		if !inTree(s.el, d.Root()) || w.core.Created(s.el) || !s.el.Modified() {
			continue
		}
		h := w.core.Target(s.part, "settle", []*tree.Node{s.el})
		page := isElem(s.el, vsd.ElemPageSheet)
		for _, c := range writtenCells(w.core, s.el) {
			if err := w.settleCell(h, d, s.el, c, page, judge); err != nil {
				return err
			}
		}
	}
	return nil
}

// settleCell offers cell c of sheet el (in document d, through handle
// h) to judge and carries out its ruling.
func (w *Workspace) settleCell(h *core.Handle, d *tree.Document, el, c *tree.Node, page bool, judge func(WrittenCell) Settlement) error {
	key, ok := cellKey(el, c)
	if !ok {
		return nil
	}
	wc := WrittenCell{Sheet: el, Key: key, Made: w.core.Created(c), PageSheet: page}
	wc.V, _ = c.Attr("V")
	wc.U, _ = c.Attr("U")
	wc.F, _ = c.Attr("F")
	_, _, input := c.SpanIn(d)
	if !wc.Made {
		if !input {
			return nil
		}
		wc.OrigV, wc.HadV = c.OriginalAttr("V")
		wc.OrigU, _ = c.OriginalAttr("U")
		wc.OrigF, _ = c.OriginalAttr("F")
	}
	switch judge(wc) {
	case Restore:
		if wc.Made {
			return nil
		}
		for _, a := range [...]string{"V", "U", "F"} {
			if err := h.RestoreAttr(c, a); err != nil {
				return fmt.Errorf("vsdx edit: cell %s: %w", wc.Key.Cell, err)
			}
		}
	case Drop:
		if !wc.Made {
			return nil
		}
		row := c.Parent()
		if err := h.RemoveNode(c); err != nil {
			return fmt.Errorf("vsdx edit: cell %s: %w", wc.Key.Cell, err)
		}
		for p := row; p != nil && p != el && w.madeEmpty(p); {
			up := p.Parent()
			if err := h.RemoveNode(p); err != nil {
				return fmt.Errorf("vsdx edit: %s: %w", p.Local(), err)
			}
			p = up
		}
	}
	return nil
}

// inTree reports whether n is root or inside it, walking the parent
// chain no further than the tokenizer's depth cap.
func inTree(n, root *tree.Node) bool {
	for depth := 0; n != nil && depth <= tree.MaxDepth+1; depth++ {
		if n == root {
			return true
		}
		n = n.Parent()
	}
	return false
}

// writtenCells returns the Cell elements of sheet el that the plan
// changed or made, in document order: el's own cells and those of its
// Sections and Rows, descending only into elements that changed or
// that the plan made, and never into a nested Shapes.
func writtenCells(cw *core.Workspace, el *tree.Node) []*tree.Node {
	var out []*tree.Node
	var walk func(n *tree.Node, depth int)
	walk = func(n *tree.Node, depth int) {
		for c := range n.ElementsSeq() {
			if !vsd.IsMain(c.Space()) {
				continue
			}
			switch c.Local() {
			case vsd.ElemCell:
				if c.Modified() || cw.Created(c) {
					out = append(out, c)
				}
			case vsd.ElemSection, vsd.ElemRow:
				if depth < 2 && (c.Modified() || cw.Created(c)) {
					walk(c, depth+1)
				}
			}
		}
	}
	walk(el, 0)
	return out
}

// cellKey returns the sheet key of Cell c of sheet el, as sheet.Index
// keys it: a cell of el itself, of a Section, or of a named or indexed
// Row of a Section. It reports false for a cell, row or section it
// cannot key (no name, a bad IX).
func cellKey(el, c *tree.Node) (sheet.Key, bool) {
	name, ok := c.Attr("N")
	if !ok || name == "" {
		return sheet.Key{}, false
	}
	p := c.Parent()
	if p == el {
		return sheet.ShapeCell(name), true
	}
	var row *tree.Node
	if isElem(p, vsd.ElemRow) {
		row, p = p, p.Parent()
	}
	if !isElem(p, vsd.ElemSection) || p.Parent() != el {
		return sheet.Key{}, false
	}
	sec, ok := p.Attr("N")
	if !ok || sec == "" {
		return sheet.Key{}, false
	}
	secIX := -1
	if v, ok := p.Attr("IX"); ok {
		ix, err := strconv.Atoi(v)
		if err != nil || ix < 0 {
			return sheet.Key{}, false
		}
		secIX = ix
	}
	k := sheet.Key{Section: sec, SectionIX: secIX, RowIX: -1, Cell: name}
	if row == nil {
		return k, true
	}
	rn, rix, ok := recomputeRowID(row)
	if !ok {
		return sheet.Key{}, false
	}
	k.Row, k.RowIX = rn, rix
	return k, true
}
