package ops

import (
	"slices"
	"strconv"

	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/vsdx/inherit"
	"github.com/jhnoel/documentdriver/internal/vsdx/sheet"
	"github.com/jhnoel/documentdriver/internal/vsdx/vsd"
)

// groupSizeBound reports whether the shape-level cell name of the
// shape node is stored on the shape itself with Visio's group-size
// formula naming the shape's own parent group,
// Sheet.<group>!Width*k or Sheet.<group>!Height*k (groupScaleFormula:
// what Visio's Group command and group.create write on a member's
// PinX, PinY, Width, Height and a 1-D member's ends). vsdx evaluates
// that form (a group resize scales the member through it), so a write
// that places the member may replace it: the cell gets its new value
// and the formula goes, as a drag in Visio resets the formulas of
// those cells (docs/vsdx-design.md, section 19). A cell outside
// groupScaleCells, a formula naming any other sheet, and a cell the
// member inherits are not bound.
func groupSizeBound(r *inherit.Resolver, node *tree.Node, name string) bool {
	if node == nil || !slices.Contains(groupScaleCells, name) {
		return false
	}
	cell, origin, ok := r.Cell(textShapeOf(node), sheet.ShapeCell(name))
	if !ok || origin != inherit.Local || cell.F == "" {
		return false
	}
	for p := node.Parent(); p != nil; p = p.Parent() {
		if p.Kind() != tree.ElementNode || p.Local() != vsd.ElemShape || !vsd.IsMain(p.Space()) {
			continue
		}
		idText, _ := p.Attr("ID")
		id, err := strconv.ParseUint(idText, 10, 32)
		if err != nil {
			return false
		}
		_, _, bound := groupScaleFormula(cell.F, uint32(id))
		return bound
	}
	return false
}
