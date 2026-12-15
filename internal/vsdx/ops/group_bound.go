package ops

import (
	"fmt"
	"slices"
	"strconv"
	"strings"

	"github.com/jhnoel/documentdriver/internal/ascii"
	"github.com/jhnoel/documentdriver/internal/cli"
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

// groupFormSheet returns the sheet ID a group-size formula
// (Sheet.<N>!Width*k or Sheet.<N>!Height*k, groupScaleFormula) names,
// and whether f is one.
func groupFormSheet(f string) (uint32, bool) {
	s := ascii.Lower(strings.ReplaceAll(f, " ", ""))
	rest, ok := strings.CutPrefix(s, "sheet.")
	if !ok {
		return 0, false
	}
	num, _, ok := strings.Cut(rest, "!")
	if !ok {
		return 0, false
	}
	id, err := strconv.ParseUint(num, 10, 32)
	if err != nil {
		return 0, false
	}
	if _, _, ok := groupScaleFormula(f, uint32(id)); !ok {
		return 0, false
	}
	return uint32(id), true
}

// placementRefusal is the refusal of a write that places the member
// node (object.move, a box, a connector's ends) when cell c is not
// writable: for a group-size formula vsdx does not take over (one the
// member inherits from its master, or one naming a shape other than
// the member's own group) it says why, so the message never claims
// vsdx cannot evaluate that form; anything else is formulaRefusal.
func placementRefusal(r *inherit.Resolver, node *tree.Node, address, field string, c formulaCell) error {
	sheetID, ok := groupFormSheet(c.formula)
	if !ok || node == nil {
		return formulaRefusal(address, field, []formulaCell{c})
	}
	why := fmt.Sprintf("names Sheet.%d, not the member's own group", sheetID)
	if _, origin, ok := r.Cell(textShapeOf(node), sheet.ShapeCell(c.name)); ok && origin != inherit.Local {
		why = "is inherited from its master; vsdx moves a member only when it stores that formula itself"
	}
	e := cli.Errorf(cli.CodeOperationFailed, field, "%s %s is bound to a group's size by a formula that %s", address, c.name, why)
	e.Detail = c.name + " F=" + c.formula
	return e
}
