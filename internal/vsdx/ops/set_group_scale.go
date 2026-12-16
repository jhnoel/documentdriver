package ops

import (
	"slices"
	"strconv"
	"strings"

	"github.com/jhnoel/documentdriver/internal/geom"

	"github.com/jhnoel/documentdriver/internal/vsdx/edit"
	"github.com/jhnoel/documentdriver/internal/vsdx/inherit"
	"github.com/jhnoel/documentdriver/internal/vsdx/sheet"
	"github.com/jhnoel/documentdriver/internal/vsdx/vsd"
)

// groupScaleCells are the cells of a group's child that Visio's Group
// command binds to the group's size.
var groupScaleCells = []string{vsd.CellPinX, vsd.CellPinY, vsd.CellWidth, vsd.CellHeight, vsd.CellBeginX, vsd.CellBeginY, vsd.CellEndX, vsd.CellEndY}

// scaleGroupChildren evaluates, after s.Box resized the group at
// s.At, the children cells whose own formula is Visio's
// Sheet.<group>!Width*k or Sheet.<group>!Height*k (groupScaleFormula):
// each gets the group's new Width or Height times k, and the child's
// dependents are recomputed (RecomputeShapeFixed); a child that is itself a
// group scales its children in turn. A cell with any other formula
// keeps its value, as the contract's group rule says. written names
// the group cells the resize wrote: an axis whose Width or Height it
// left unwritten (ruling D12) writes no child cell of that axis, and a
// child cell is written only when its new value differs from the
// stored one in read's form (ruling C-batch3-5). The cells of a
// changed axis are all written or the op is refused: a child whose
// dependents cannot be recomputed is refused as D12 refuses a
// formula-bound cell (formulaRefusal at the box field). It returns
// the children it changed.
func scaleGroupChildren(ws *edit.Workspace, s *ObjectSetSpec, aliases map[string]string, written []string) ([]string, error) {
	if s.Box == nil {
		return nil, nil
	}
	addr, err := resolveShape(s.At, aliases)
	if err != nil {
		return nil, err
	}
	axes := scaleAxes{width: slices.Contains(written, vsd.CellWidth), height: slices.Contains(written, vsd.CellHeight)}
	return scaleGroup(ws, addr, axes, transformField(s), 0)
}

// scaleAxes says which of a group's size components a resize wrote.
type scaleAxes struct {
	width, height bool
}

// has reports whether side ("Width" or "Height", groupScaleFormula's)
// is a written component.
func (a scaleAxes) has(side string) bool {
	if side == vsd.CellWidth {
		return a.width
	}
	return a.height
}

// shownInches reports whether inch values a and the stored value v
// read the same in read's form (geom.FormatNum of points).
func shownInches(a float64, v string) bool {
	old, ok := vsd.Number(v)
	return ok && geom.FormatNum(a*vsd.PointsPerInch) == geom.FormatNum(old*vsd.PointsPerInch)
}

// scaleGroup scales the children of the group at addr on the axes
// written (scaleGroupChildren), depth levels below the resized group;
// field is the plan field a refusal is reported at.
func scaleGroup(ws *edit.Workspace, addr string, axes scaleAxes, field string, depth int) ([]string, error) {
	if depth > 64 || (!axes.width && !axes.height) {
		return nil, nil
	}
	a, err := vsd.Parse(addr)
	if err != nil {
		return nil, nil
	}
	st, err := loadStyleShape(ws, a, addr)
	if err != nil {
		return nil, nil
	}
	if typ, _ := st.node.Attr("Type"); typ != vsd.ShapeTypeGroup {
		return nil, nil
	}
	gw, okW := styleNumberCell(st, vsd.CellWidth)
	gh, okH := styleNumberCell(st, vsd.CellHeight)
	if !okW || !okH {
		return nil, nil
	}
	pageAddr := vsd.PageID(a.Container, a.PageDup)
	var changed []string
	for shapes := range st.node.ElementsSeq() {
		if shapes.Local() != vsd.ElemShapes {
			continue
		}
		for c := range shapes.ElementsSeq() {
			if c.Local() != vsd.ElemShape || vsd.Deleted(c) {
				continue
			}
			idText, _ := c.Attr("ID")
			id, err := strconv.ParseUint(idText, 10, 32)
			if err != nil {
				continue
			}
			child := vsd.ShapeID(pageAddr, uint32(id), 1) //nolint:gosec // G115: parsed with bitSize 32
			cshape := textShapeOf(c)
			var cells []edit.Cell
			// names are the cells written; settled adds the bound
			// cells of a written axis whose value read shows already,
			// which RecomputeShapeFixed takes as given: not
			// dependents of the written ones it cannot evaluate, and
			// not changed, so what depends only on them (a Geometry
			// Y of Height*0, its input value stale) is left alone.
			var names, settled []string
			for _, name := range groupScaleCells {
				cell, origin, ok := st.res.Cell(cshape, sheet.ShapeCell(name))
				if !ok || origin != inherit.Local {
					continue
				}
				side, k, ok := groupScaleFormula(cell.F, a.Shape)
				if !ok || !axes.has(side) {
					continue
				}
				v := gw * k
				if side == vsd.CellHeight {
					v = gh * k
				}
				settled = append(settled, name)
				if shownInches(v, cell.V) {
					continue
				}
				cells = append(cells, edit.Cell{N: name, V: vsd.FormatInches(v), U: cell.U, F: cell.F})
				names = append(names, name)
			}
			if len(cells) == 0 {
				continue
			}
			if err := ws.SetCells(child, cells); err != nil {
				return nil, moveEditError(err)
			}
			stale, err := ws.RecomputeShapeFixed(child, names, settled)
			if err != nil {
				return nil, moveEditError(err)
			}
			if len(stale) > 0 {
				return nil, formulaRefusal(child, field, staleFormulas(st, cshape, child, stale))
			}
			changed = append(changed, child)
			if typ, _ := c.Attr("Type"); typ == vsd.ShapeTypeGroup {
				sub := scaleAxes{width: slices.Contains(names, vsd.CellWidth), height: slices.Contains(names, vsd.CellHeight)}
				more, err := scaleGroup(ws, child, sub, field, depth+1)
				if err != nil {
					return nil, err
				}
				changed = append(changed, more...)
			}
		}
	}
	return changed, nil
}

// staleFormulas returns the cells of RecomputeShape's stale list for
// the child at addr (entries "<addr> <cell>") with their effective
// formulas as st's resolver gives them ("" when none is found).
func staleFormulas(st *styleShape, cshape *inherit.Shape, addr string, stale []string) []formulaCell {
	out := make([]formulaCell, 0, len(stale))
	for _, entry := range stale {
		name := strings.TrimPrefix(entry, addr+" ")
		fc := formulaCell{name: name}
		if key, ok := edit.RefKey(name); ok {
			if cell, _, ok := st.res.Cell(cshape, key); ok {
				fc.formula = cell.F
			}
		}
		out = append(out, fc)
	}
	return out
}
