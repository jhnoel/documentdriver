package sheet

import (
	"math"
	"strconv"

	"github.com/jhnoel/documentdriver/internal/xlsx/formula"
)

// Freeze derives the frozen-pane cell of h's first sheetView: the
// first cell that scrolls, so that the rows above it and the columns
// left of it stay in view (Excel's View > Freeze Panes at that cell).
// On each axis that has a split it is the view's top-left cell
// (topLeftCell, A1 when absent) moved xSplit columns right or ySplit
// rows down; an axis without one starts at column A or row 1. The pane
// must be frozen or frozenSplit; a frozen pane stores whole column and
// row counts. The pane's own topLeftCell is where the lower pane is
// scrolled and plays no part. frozen is false when there is no such pane, or both counts
// are 0. ok is false when the pane is frozen but its numbers or the
// view's top-left cell do not parse, or the cell falls outside the
// grid: the fact cannot be derived.
func Freeze(h HeadInfo) (cell formula.Cell, frozen, ok bool) {
	if !h.Pane || h.PaneState != "frozen" && h.PaneState != "frozenSplit" {
		return formula.Cell{}, false, true
	}
	base := formula.Cell{Row: 1, Col: 1}
	if h.ViewTopLeft != "" {
		c, ok := formula.ParseCell(h.ViewTopLeft)
		if !ok {
			return formula.Cell{}, true, false
		}
		base = formula.Cell{Row: c.Row, Col: c.Col}
	}
	x, okX := splitCount(h.XSplit)
	y, okY := splitCount(h.YSplit)
	if !okX || !okY {
		return formula.Cell{}, true, false
	}
	if x == 0 && y == 0 {
		return formula.Cell{}, false, true
	}
	// An axis with no split freezes nothing: its start is where the
	// view is scrolled, not a frozen edge (libreoffice tdf152037.xlsx:
	// topLeftCell B1, ySplit 10 is rows 1 to 10 frozen, A11).
	c := formula.Cell{Row: 1, Col: 1}
	if y > 0 {
		c.Row = base.Row + y
	}
	if x > 0 {
		c.Col = base.Col + x
	}
	if c.Row > formula.MaxRows || c.Col > formula.MaxCols {
		return formula.Cell{}, true, false
	}
	return c, true, true
}

// splitCount parses a frozen pane's xSplit or ySplit: a whole,
// non-negative count ("" is 0, the schema default).
func splitCount(s string) (int, bool) {
	if s == "" {
		return 0, true
	}
	f, err := strconv.ParseFloat(s, 64)
	if err != nil || f < 0 || f != math.Trunc(f) || f > formula.MaxRows {
		return 0, false
	}
	return int(f), true
}
