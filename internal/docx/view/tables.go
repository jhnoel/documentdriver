package view

import (
	"strings"

	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// lengthPt returns attribute local of n, a twips measure
// (model.TwipsMeasure: twips or a universal measure read to the twip),
// in points, when it is present, reads and is not negative.
func lengthPt(n *tree.Node, local string) (float64, bool) {
	v, ok := model.Attr(n, local)
	if !ok {
		return 0, false
	}
	t, ok := model.TwipsMeasure(v)
	if !ok || t < 0 {
		return 0, false
	}
	return float64(t) / 20, true
}

// widthCSS is the CSS width of a CT_TblWidth element c (w:tblW, w:tcW):
// points for dxa, a percentage for pct (fiftieths or "50%"), auto for
// auto (model.TableWidth), with or without a w:w (optional, and unused
// for auto); "" for one read does not show (a negative length, nil, a
// w that is not a form its type takes).
func widthCSS(c *tree.Node) string {
	v, has := model.Attr(c, "w")
	if !has && model.AttrOr(c, "type") == "auto" {
		return "auto"
	}
	w, ok := model.TableWidth(v, has, model.AttrOr(c, "type"))
	switch {
	case !ok:
	case w.Type == "dxa" && w.Twips >= 0:
		return formatFloat(float64(w.Twips)/20) + "pt"
	case w.Type == "pct" && w.Percent >= 0:
		return formatFloat(w.Percent) + "%"
	case w.Type == "auto":
		return "auto"
	}
	return ""
}

// sideChild returns the child of margins or borders element c (w:tcMar,
// w:tblCellMar, w:tcBorders, w:tblBorders) for side (top, left, bottom,
// right): w:left or, without it, its Strict name w:start, likewise
// w:right or w:end (model.Side); nil for none.
func sideChild(c *tree.Node, side string) *tree.Node {
	if s := model.ChildW(c, side); s != nil {
		return s
	}
	if strict := model.SideIn(true, side); strict != side {
		return model.ChildW(c, strict)
	}
	return nil
}

// tableCSS is the CSS of a table, row or cell's supported direct
// properties (docxdriver's commands/tables.rs css): widths, layout,
// alignment, shading, cell alignment, row height, cantSplit, cell spacing,
// margins and borders (a side or an alignment under its Strict name,
// start or end, shows as left or right). With original, a tracked property change's
// snapshot stands in for the properties.
func tableCSS(n *tree.Node, tag string, original bool) string {
	p := model.ChildW(n, tag)
	if p == nil {
		return ""
	}
	if original {
		if ch := model.ChildW(p, tag+"Change"); ch != nil {
			if old := model.ChildW(ch, tag); old != nil {
				p = old
			}
		}
	}
	var b strings.Builder
	for c := range p.ChildrenSeq() {
		v := model.AttrOr(c, "val")
		switch localName(c) {
		case "tblW", "tcW":
			if w := widthCSS(c); w != "" {
				b.WriteString("width:" + w + ";")
			}
		case "tblLayout":
			switch model.AttrOr(c, "type") {
			case "fixed":
				b.WriteString("table-layout:fixed;")
			case "autofit":
				b.WriteString("table-layout:auto;")
			}
		case "jc":
			switch model.SideOf(v) {
			case "center":
				b.WriteString("margin-left:auto;margin-right:auto;")
			case "right":
				b.WriteString("margin-left:auto;margin-right:0;")
			case "left":
				b.WriteString("margin-left:0;margin-right:auto;")
			}
		case "shd":
			if fill, ok := model.Attr(c, "fill"); ok && len(fill) == 6 && allHex(fill) {
				b.WriteString("background-color:#" + fill + ";")
			}
		case "vAlign":
			switch v {
			case "top", "bottom":
				b.WriteString("vertical-align:" + v + ";")
			case "center":
				b.WriteString("vertical-align:middle;")
			}
		case "trHeight":
			if h, ok := lengthPt(c, "val"); ok {
				b.WriteString("height:" + formatFloat(h) + "pt;")
			}
		case "cantSplit":
			if !offValues[v] {
				b.WriteString("break-inside:avoid;")
			}
		case "tblCellSpacing":
			if w, ok := lengthPt(c, "w"); ok {
				b.WriteString("border-collapse:separate;border-spacing:" + formatFloat(w) + "pt;")
			}
		case "tcMar", "tblCellMar":
			for _, side := range []string{"top", "left", "bottom", "right"} {
				if s := sideChild(c, side); s != nil {
					if w, ok := lengthPt(s, "w"); ok {
						b.WriteString("padding-" + side + ":" + formatFloat(w) + "pt;")
					}
				}
			}
		case "tcBorders", "tblBorders":
			for _, side := range []string{"top", "left", "bottom", "right"} {
				s := sideChild(c, side)
				if s == nil {
					continue
				}
				style := ""
				switch model.AttrOr(s, "val") {
				case "nil", "none":
					style = "none"
				case "double":
					style = "double"
				case "dotted":
					style = "dotted"
				case "dashed", "dotDash", "dotDotDash":
					style = "dashed"
				case "single", "triple", "wave", "doubleWave":
					style = "solid"
				default:
					continue
				}
				width := 0.5
				if sz, ok := model.ParseU32(model.AttrOr(s, "sz")); ok {
					width = float64(sz) / 8
				}
				color := "currentColor"
				if col, ok := model.Attr(s, "color"); ok && len(col) == 6 && allHex(col) {
					color = "#" + col
				}
				b.WriteString("border-" + side + ":" + formatFloat(width) + "pt " + style + " " + color + ";")
			}
		}
	}
	return b.String()
}

// TableInventory is docxdriver's table inventory (commands/tables.rs
// inventory): every body table with its grid, properties, rows and cells.
func TableInventory(x *model.XML) []any {
	out := []any{}
	for ti, t := range Tables(x) {
		at := "table:" + itoa(ti+1)
		grid := []any{}
		if g := model.ChildW(t, "tblGrid"); g != nil {
			for _, col := range childrenW(g, "gridCol") {
				if w, ok := model.TwipsMeasure(model.AttrOr(col, "w")); ok {
					grid = append(grid, w)
				} else {
					grid = append(grid, nil)
				}
			}
		}
		rows := []any{}
		for ri, r := range childrenW(t, "tr") {
			ra := at + "/row:" + itoa(ri+1)
			cells := []any{}
			// column is the grid column the next cell starts at: a cell
			// address counts cells (the td position), a column address
			// counts grid columns, and the columns a row skips
			// (w:gridBefore) or a cell that spans several makes the two
			// differ.
			column := 1 + GridBefore(r)
			for ci, c := range childrenW(r, "tc") {
				var span any = 1
				width := uint64(1)
				var merge any
				logical := true
				if tcpr := model.ChildW(c, "tcPr"); tcpr != nil {
					if gs := model.ChildW(tcpr, "gridSpan"); gs != nil {
						if v, ok := model.ParseU64(model.AttrOr(gs, "val")); ok {
							span = jsonUint(v)
							width = max(v, 1)
						}
					}
					if vm := model.ChildW(tcpr, "vMerge"); vm != nil {
						m, ok := model.Attr(vm, "val")
						if !ok {
							m = "continue"
						}
						merge = m
						logical = m != "continue"
					}
				}
				cells = append(cells, map[string]any{
					"id": ra + "/cell:" + itoa(ci+1), "physical_index": ci + 1, "grid_span": span,
					"grid_column":    jsonUint(column),
					"vertical_merge": merge, "logical": logical, "properties": properties(c, "tcPr"),
				})
				column += width
			}
			rows = append(rows, map[string]any{"id": ra, "properties": properties(r, "trPr"), "cells": cells})
		}
		out = append(out, map[string]any{"id": at, "grid_twips": grid, "properties": properties(t, "tblPr"), "rows": rows})
	}
	return out
}

// properties lists a property container's child elements (except
// tracked change records) by local name, each as propertyValue shows it.
func properties(n *tree.Node, tag string) map[string]any {
	props := map[string]any{}
	p := model.ChildW(n, tag)
	if p == nil {
		return props
	}
	for c := range p.ChildrenSeq() {
		if !model.IsElement(c) {
			continue // whitespace of pretty-printed XML (docxdriver shows it as "")
		}
		name := localName(c)
		if strings.HasSuffix(name, "Change") {
			continue
		}
		props[name] = propertyValue(c, 1)
	}
	return props
}

// maxPropertyDepth bounds how deep propertyValue shows a property's child
// elements; table properties nest two levels (w:tblBorders/w:top).
const maxPropertyDepth = 8

// propertyValue is property element n as read shows it: its attributes by
// local name (AttrMap) and its child elements by local name, each shown
// the same way, to maxPropertyDepth levels (docxdriver shows the
// attributes alone, so w:tblBorders read as {}).
func propertyValue(n *tree.Node, depth int) map[string]any {
	v := AttrMap(n)
	if depth >= maxPropertyDepth {
		return v
	}
	for c := range n.ChildrenSeq() {
		if model.IsElement(c) {
			v[localName(c)] = propertyValue(c, depth+1)
		}
	}
	return v
}

// AttrMap is an element's attributes by local name (namespace
// declarations by their declared prefix; a later duplicate wins).
func AttrMap(n *tree.Node) map[string]any {
	attrs := map[string]any{}
	if !model.IsElement(n) {
		return attrs
	}
	for name, value := range n.AttrsSeq() {
		if i := strings.LastIndexByte(name, ':'); i >= 0 {
			name = name[i+1:]
		}
		attrs[name] = value
	}
	return attrs
}

// AgentTableInventory is the inventory without what positions already
// give (commands/tables.rs agent_inventory): no row or cell handles or
// physical indexes, grid_span 1 and logical true omitted, and empty values
// pruned; and only the tables read's markup shows (TableShown): one in a
// text box, which the markup shows without addresses, is left out
// (HiddenTables).
func AgentTableInventory(x *model.XML) []any {
	all := TableInventory(x)
	tables := make([]any, 0, len(all))
	for i, t := range Tables(x) {
		if TableShown(t) {
			tables = append(tables, all[i])
		}
	}
	for _, t := range tables {
		for _, r := range t.(map[string]any)["rows"].([]any) {
			row := r.(map[string]any)
			delete(row, "id")
			for _, c := range row["cells"].([]any) {
				cell := c.(map[string]any)
				delete(cell, "id")
				delete(cell, "physical_index")
				if cell["grid_span"] == 1 {
					delete(cell, "grid_span")
				}
				if cell["logical"] == true {
					delete(cell, "logical")
				}
			}
		}
	}
	return PruneEmpty(tables).([]any)
}

// HiddenTables returns the addresses of the body tables read's markup
// does not show (TableShown), which the agent inventory leaves out.
func HiddenTables(x *model.XML) []string {
	var out []string
	for i, t := range Tables(x) {
		if !TableShown(t) {
			out = append(out, "table:"+itoa(i+1))
		}
	}
	return out
}

// PruneEmpty drops null values and empty objects and arrays from objects,
// recursively, except inside a "properties" value (commands/mod.rs
// prune_empty). Arrays keep their items.
func PruneEmpty(v any) any {
	switch x := v.(type) {
	case map[string]any:
		out := map[string]any{}
		for k, val := range x {
			if k != "properties" {
				val = PruneEmpty(val)
			}
			if isEmptyJSON(val) {
				continue
			}
			out[k] = val
		}
		return out
	case []any:
		out := make([]any, len(x))
		for i, it := range x {
			out[i] = PruneEmpty(it)
		}
		return out
	}
	return v
}

// isEmptyJSON reports whether v is null, an empty object or an empty array.
func isEmptyJSON(v any) bool {
	switch x := v.(type) {
	case nil:
		return true
	case map[string]any:
		return len(x) == 0
	case []any:
		return len(x) == 0
	}
	return false
}

// jsonUint is v as an int when it fits, so that it compares equal to int
// literals, else as a uint64.
func jsonUint(v uint64) any {
	if v <= uint64(int(^uint(0)>>1)) {
		return int(v)
	}
	return v
}

// GridBefore is the number of grid columns row tr skips before its first
// cell (w:trPr/w:gridBefore), as the table operations' grid model reads
// it.
func GridBefore(tr *tree.Node) uint64 {
	trpr := model.ChildW(tr, "trPr")
	if trpr == nil {
		return 0
	}
	gb := model.ChildW(trpr, "gridBefore")
	if gb == nil {
		return 0
	}
	return gridBeforeVal(model.AttrOr(gb, "val"))
}

// gridBeforeVal reads a w:gridBefore val: 0 when it is not a count up to
// 65536.
func gridBeforeVal(v string) uint64 {
	n, ok := model.ParseU32(v)
	if !ok || n > 1<<16 {
		return 0
	}
	return uint64(n)
}
