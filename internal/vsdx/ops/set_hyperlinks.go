package ops

import (
	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/vsdx/edit"
	"github.com/jhnoel/documentdriver/internal/vsdx/inherit"
	"github.com/jhnoel/documentdriver/internal/vsdx/vsd"
)

// setHyperlinks writes want as the hyperlinks of the shape at at
// (resolved through aliases) and returns its address when it wrote
// anything (docs/contract.md §3, Hyperlinks). A list equal to the
// effective one read shows (names, cells and order) writes nothing,
// inherited or not, on any shape a page holds (a guide or a
// container included: nothing is written). Otherwise it is refused,
// operation_failed, for a guide shape, a container, list or callout
// (at), a shape whose master stores Hyperlink rows (hyperlinks:
// replacing the inherited rows on the instance would pin or hide
// them, which is deferred) and
// a shape whose own Hyperlink cells are bound to formulas (the
// formula refusal form at hyperlinks). An address no hyperlink of the
// shape stores (as read shows it) is new and must pass newAddressOK
// (invalid_operation at hyperlinks[i].address, rulings F3 and R5); a
// stored one is kept whatever it is (R4). Else the shape's own Hyperlink
// section is replaced by want, or removed when want is empty. A
// missing shape is not_found at at, an unreadable page part
// unreadable_target.
func setHyperlinks(ws *edit.Workspace, at string, want []HyperlinkSpec, aliases map[string]string) ([]string, error) {
	addr, err := resolveShape(at, aliases)
	if err != nil {
		return nil, err
	}
	a, err := vsd.Parse(addr)
	if err != nil {
		return nil, cli.Errorf(cli.CodeOperationFailed, "at", "%s is not a shape address", addr)
	}
	st, err := loadShapeSheet(ws, a, addr)
	if err != nil {
		return nil, err
	}
	cur := st.res.Hyperlinks(st.shape)
	if hyperlinksEqual(want, cur) {
		return nil, nil
	}
	if err := checkNewAddresses(want, cur); err != nil {
		return nil, err
	}
	if typ, _ := st.node.Attr("Type"); typ == vsd.ShapeTypeGuide {
		return nil, cli.Errorf(cli.CodeOperationFailed, "at", "%s is a %s shape: hyperlinks cannot be set", addr, typ)
	}
	if err := shapeRefusal(st.res, st.shape, addr, "at", false); err != nil {
		return nil, err
	}
	if ms, ok := st.res.MasterShape(st.shape); ok && ms != nil && ms.Sheet != nil && len(ms.Sheet.Rows(vsd.SectionHyperlink)) > 0 {
		e := cli.Errorf(cli.CodeOperationFailed, "hyperlinks", "%s inherits hyperlinks from %s: replacing a master's hyperlinks on an instance is not done in v1", addr, vsd.MasterID(st.shape.Master))
		e.Hint = "send the hyperlinks read shows unchanged, or leave hyperlinks out"
		return nil, e
	}
	if cells := hyperlinkFormulas(st.shape); len(cells) > 0 {
		return nil, formulaRefusal(addr, "hyperlinks", cells)
	}
	rows := make([]edit.HyperlinkRow, len(want))
	for i, h := range want {
		rows[i] = edit.HyperlinkRow{Name: hyperlinkRowName(h, i), V: [len(vsd.HyperlinkCells)]string{
			h.Description, h.Address, h.SubAddress, h.ExtraInfo, h.Frame, h.SortKey,
			linkBool(h.NewWindow), linkBool(h.Default), linkBool(h.Invisible),
		}}
	}
	if err := ws.SetHyperlinks(addr, rows); err != nil {
		return nil, err
	}
	return []string{addr}, nil
}

// hyperlinksEqual reports whether want, with its default row names,
// is the effective list cur in order, every cell equal, with no cell
// of cur left out of read (a boolean that does not parse).
func hyperlinksEqual(want []HyperlinkSpec, cur []inherit.Hyperlink) bool {
	if len(want) != len(cur) {
		return false
	}
	for i, h := range want {
		c := cur[i]
		if len(c.Bad) > 0 || hyperlinkRowName(h, i) != c.Name {
			return false
		}
		if h.Address != c.Address || h.SubAddress != c.SubAddress || h.Description != c.Description ||
			h.ExtraInfo != c.ExtraInfo || h.Frame != c.Frame || h.SortKey != c.SortKey ||
			h.NewWindow != c.NewWindow || h.Default != c.Default || h.Invisible != c.Invisible {
			return false
		}
	}
	return true
}

// hyperlinkFormulas returns the shape's own Hyperlink cells that are
// bound to a formula (a stored F other than Inh and No Formula), named
// as read --detail full names them (Hyperlink.Row_1.Address), in row
// and vsd.HyperlinkCells order.
func hyperlinkFormulas(s *inherit.Shape) []formulaCell {
	if s == nil || s.Sheet == nil {
		return nil
	}
	var out []formulaCell
	for _, row := range s.Sheet.Rows(vsd.SectionHyperlink) {
		for _, cell := range vsd.HyperlinkCells {
			c, ok := s.Sheet.Cell(row.WithCell(cell))
			if !ok || !c.HasF || c.F == vsd.FormulaInherited || c.F == vsd.FormulaNone {
				continue
			}
			out = append(out, formulaCell{name: vsd.SectionHyperlink + "." + row.Row + "." + cell, formula: c.F})
		}
	}
	return out
}

// linkBool returns the stored form of a boolean Hyperlink cell.
func linkBool(b bool) string {
	if b {
		return "1"
	}
	return "0"
}

// checkNewAddresses returns the fault of the first address of want
// that is new (no hyperlink of cur, the shape's effective list, stores
// it) and outside newAddressOK, at hyperlinks[i].address.
func checkNewAddresses(want []HyperlinkSpec, cur []inherit.Hyperlink) error {
	stored := make(map[string]bool, len(cur))
	for _, c := range cur {
		stored[c.Address] = true
	}
	for i, h := range want {
		if !stored[h.Address] && !newAddressOK(h.Address) {
			return addressError(cli.Join(cli.Index("hyperlinks", i), "address"), h.Address)
		}
	}
	return nil
}
