package edit

import (
	"fmt"
	"maps"
	"slices"
	"strconv"
	"strings"

	core "github.com/jhnoel/documentdriver/internal/ooxml/edit"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/vsdx/vsd"
)

// cellBegTrigger is the begin trigger cell of a dynamic connector.
const cellBegTrigger = "BegTrigger"

// cellEndTrigger is the end trigger cell of a dynamic connector.
const cellEndTrigger = "EndTrigger"

// walkGluePrefix is the _WALKGLUE formula prefix of a dynamic
// connector end.
const walkGluePrefix = "_WALKGLUE"

// DeleteShape deletes the shape at shape: the Shape element with its
// children, every Connect row naming a shape whose first occurrence
// is deleted (FromSheet or ToSheet, end or control), and the glue
// formulas of surviving connectors glued to a deleted shape (the
// PAR(PNT(Sheet.N!...)) end formula, the _WALKGLUE end formula and
// the _XFTRIGGER trigger formula), keeping each cell's V; a Connects
// element this plan created that is left empty goes too
// (deleteConnectRows), and so does the page's Shapes when this plan
// created it and it is left empty (deleteMadeShapes). It returns
// the deleted addresses in document order and the freed survivors'
// addresses. A missing shape is an ErrNotFound error.
func (w *Workspace) DeleteShape(shape string) ([]string, []string, error) {
	a, err := vsd.Parse(shape)
	if err != nil {
		return nil, nil, fmt.Errorf("vsdx edit: %w", err)
	}
	if a.Kind != vsd.KindShape || a.InMaster {
		return nil, nil, fmt.Errorf("vsdx edit: %s: want a page shape address (page0/s5)", shape)
	}
	page := vsd.Address{Kind: vsd.KindPage, Container: a.Container, PageDup: a.PageDup}
	_, part, d, err := w.pageTree(page)
	if err != nil {
		return nil, nil, err
	}
	root := d.Root()
	idx := w.shapeIndexFor(part, root)
	target := idx.find(a.Shape, a.Dup)
	if target == nil {
		return nil, nil, fmt.Errorf("%w: %s", ErrNotFound, shape)
	}
	pageAddr := vsd.PageID(a.Container, a.PageDup)
	subtree := map[*tree.Node]bool{}
	target.Walk(func(n *tree.Node) bool {
		if isElem(n, vsd.ElemShape) {
			subtree[n] = true
		}
		return true
	})
	deletedFirst := map[uint32]bool{}
	for id, list := range idx.byID {
		if len(list) > 0 && subtree[list[0]] {
			deletedFirst[id] = true
		}
	}
	var deleted []string
	target.Walk(func(n *tree.Node) bool {
		if !isElem(n, vsd.ElemShape) {
			return true
		}
		if vsd.Deleted(n) {
			// A deletion marker is not an object: it goes with the
			// shape but is not one of the deleted addresses.
			return false
		}
		id, ok := shapeID(n)
		if !ok {
			return true
		}
		dup := 1
		for i, x := range idx.byID[id] {
			if x == n {
				dup = i + 1
				break
			}
		}
		at := vsd.ShapeID(pageAddr, id, dup)
		w.noteGone(a.Container, n, at)
		deleted = append(deleted, at)
		return true
	})
	var frees []freeEnd
	seenFree := map[freeEnd]bool{}
	var changedShapes []*tree.Node
	seenChanged := map[*tree.Node]bool{}
	var removals []*tree.Node
	for childNode := range root.ElementsSeq() {
		if !isElem(childNode, vsd.ElemConnects) {
			continue
		}
		for c := range childNode.ElementsSeq() {
			if !isElem(c, vsd.ElemConnect) {
				continue
			}
			fromID, fromOk := connectID(c, "FromSheet")
			toID, toOk := connectID(c, "ToSheet")
			fromDeleted := fromOk && deletedFirst[fromID]
			toDeleted := toOk && deletedFirst[toID]
			if !fromDeleted && !toDeleted {
				continue
			}
			removals = append(removals, c)
			if !toDeleted || fromDeleted {
				continue
			}
			fromShape := idx.find(fromID, 1)
			if fromShape == nil {
				continue
			}
			if !seenChanged[fromShape] {
				seenChanged[fromShape] = true
				changedShapes = append(changedShapes, fromShape)
			}
			fromCell, _ := c.Attr("FromCell")
			if fromCell != vsd.FromCellBegin && fromCell != vsd.FromCellEnd {
				continue
			}
			fe := freeEnd{fromShape, fromCell == vsd.FromCellBegin}
			if !seenFree[fe] {
				seenFree[fe] = true
				frees = append(frees, fe)
			}
		}
	}
	if err := w.deleteConnectRows(part, removals); err != nil {
		return nil, nil, err
	}
	if err := w.freeEnds(part, pageAddr, frees, deletedFirst); err != nil {
		return nil, nil, err
	}
	relIDs := slices.Sorted(maps.Keys(usedRels(target)))
	shapes := target.Parent()
	if err := w.core.Delete(part, target); err != nil {
		return nil, nil, fmt.Errorf("vsdx edit: %w", err)
	}
	if err := w.deleteMadeShapes(part, root, shapes); err != nil {
		return nil, nil, err
	}
	delete(w.shapes, part)
	if err := w.ReleaseRels(part, root, relIDs); err != nil {
		return nil, nil, err
	}
	if a.PageDup == 1 {
		if err := w.dropIDRefs(a.Container, deletedFirst); err != nil {
			return nil, nil, err
		}
	}
	if err := w.dropRefBys(part, root, deletedFirst); err != nil {
		return nil, nil, err
	}
	var changed []string
	for _, sn := range changedShapes {
		if id, ok := shapeID(sn); ok {
			changed = append(changed, vsd.ShapeID(pageAddr, id, 1))
		}
	}
	return deleted, changed, nil
}

// freeEnd is one connector end a write frees from its glue: the
// connector's Shape element and whether the end is its begin.
type freeEnd struct {
	shape *tree.Node
	begin bool
}

// freeEnds removes the glue formulas of each end in frees, keeping
// every cell's V: the end's X and Y formulas when they name a shape of
// targets through Sheet.N! (the PAR(PNT(Sheet.N!...)) form) or are
// _WALKGLUE, and its trigger formula (BegTrigger, EndTrigger) when it
// names one (_XFTRIGGER(Sheet.N!EventXFMod)). Cells the shape does
// not store, or stores with no formula, are left alone (object.delete
// for the survivors of a deleted shape, object.duplicate for a
// copy's ends glued outside it).
func (w *Workspace) freeEnds(part, pageAddr string, frees []freeEnd, targets map[uint32]bool) error {
	shapeHandles := map[*tree.Node]*core.Handle{}
	for _, fe := range frees {
		h := shapeHandles[fe.shape]
		if h == nil {
			label := pageAddr
			if id, ok := shapeID(fe.shape); ok {
				label = vsd.ShapeID(pageAddr, id, 1)
			}
			h = w.core.Target(part, label, []*tree.Node{fe.shape})
			shapeHandles[fe.shape] = h
		}
		var names []string
		if fe.begin {
			names = []string{vsd.CellBeginX, vsd.CellBeginY, cellBegTrigger}
		} else {
			names = []string{vsd.CellEndX, vsd.CellEndY, cellEndTrigger}
		}
		for _, name := range names {
			cell := findCell(fe.shape, name)
			if cell == nil {
				continue
			}
			f, has := cell.Attr("F")
			if !has {
				continue
			}
			strip := formulaRefsDeleted(f, targets)
			if name != cellBegTrigger && name != cellEndTrigger {
				strip = strip || strings.HasPrefix(f, walkGluePrefix)
			}
			if strip {
				if err := h.RemoveNodeAttr(cell, "F"); err != nil {
					return fmt.Errorf("vsdx edit: %w", err)
				}
			}
		}
	}
	return nil
}

// connectID parses element c's attribute name as a uint32, reporting
// false when it is absent or does not parse.
func connectID(c *tree.Node, name string) (uint32, bool) {
	raw, _ := c.Attr(name)
	u, err := strconv.ParseUint(raw, 10, 32)
	return uint32(u), err == nil
}

// formulaRefsDeleted reports whether formula f names a deleted shape
// through a Sheet.N! reference (the PAR(PNT(Sheet.N!...) and
// _XFTRIGGER(Sheet.N!...) forms).
func formulaRefsDeleted(f string, deleted map[uint32]bool) bool {
	for i := 0; i < len(f); {
		at := strings.Index(f[i:], "Sheet.")
		if at < 0 {
			return false
		}
		pos := i + at
		if pos > 0 {
			if b := f[pos-1]; b == '_' || (b >= 'A' && b <= 'Z') || (b >= 'a' && b <= 'z') || (b >= '0' && b <= '9') {
				i = pos + 6
				continue
			}
		}
		start := pos + 6
		j := start
		for j < len(f) && f[j] >= '0' && f[j] <= '9' {
			j++
		}
		if j == start {
			i = start
			continue
		}
		if u, err := strconv.ParseUint(f[start:j], 10, 32); err == nil && deleted[uint32(u)] {
			return true
		}
		i = j
	}
	return false
}
