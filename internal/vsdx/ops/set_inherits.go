package ops

import (
	"slices"

	"github.com/jhnoel/documentdriver/internal/geom"
	"github.com/jhnoel/documentdriver/internal/vsdx/edit"
	"github.com/jhnoel/documentdriver/internal/vsdx/sheet"
	"github.com/jhnoel/documentdriver/internal/vsdx/vsd"
)

// cellForm is how a cell object.set writes is compared with the value
// the shape inherits: in the form read shows the field it belongs to.
type cellForm int

// The forms of inheritForms.
const (
	formNumber  cellForm = iota // the same number
	formColor                   // the same colour, an index resolved
	formPoints                  // inches equal in read's points
	formPercent                 // a fraction equal in read's percent
	formBool                    // the same boolean
	formTextBg                  // the same text background
	formDegrees                 // radians equal in read's degrees
)

// inheritForms lists the cells of object.set's fill, line, shadow,
// text_block (valign, margins, background), rot and flips that
// markInherits compares with the inherited value. Line ends are marked
// by lineEndCells (an absent arrow is none).
var inheritForms = map[string]cellForm{
	vsd.CellFillForegnd:      formColor,
	vsd.CellFillBkgnd:        formColor,
	vsd.CellLineColor:        formColor,
	vsd.CellShdwForegnd:      formColor,
	vsd.CellFillPattern:      formNumber,
	vsd.CellFillBkgndTrans:   formNumber,
	vsd.CellLinePattern:      formNumber,
	vsd.CellShdwPattern:      formNumber,
	vsd.CellShapeShdwType:    formNumber,
	vsd.CellVerticalAlign:    formNumber,
	vsd.CellAngle:            formNumber,
	vsd.CellFlipX:            formBool,
	vsd.CellFlipY:            formBool,
	vsd.CellLineWeight:       formPoints,
	vsd.CellLeftMargin:       formPoints,
	vsd.CellTopMargin:        formPoints,
	vsd.CellRightMargin:      formPoints,
	vsd.CellBottomMargin:     formPoints,
	vsd.CellShapeShdwOffsetX: formPoints,
	vsd.CellShapeShdwOffsetY: formPoints,
	vsd.CellShdwForegndTrans: formPercent,
	vsd.CellTextBkgndTrans:   formPercent,
	vsd.CellTextBkgnd:        formTextBg,
}

// absentZero lists the cells whose absence (no sheet on the chain
// stores one) object.set and read take as 0, as their comparisons do:
// no shadow (shadowCells), an opaque text background (setTextBlock)
// and an opaque fill background (styleFillMatches).
var absentZero = map[string]bool{
	vsd.CellShdwPattern:    true,
	vsd.CellTextBkgndTrans: true,
	vsd.CellFillBkgndTrans: true,
}

// markInherits returns the cells of one field (fill, line, shadow, a
// text_block member, the transform) with each cell named in
// inheritForms whose value equals, in its form, the one st shows
// without a cell of its own (its master's, then its style chain's)
// marked Inherits, so a cell of that name an earlier op of the plan
// made is removed. When every such cell of the field is marked, the
// field's value is the inherited one and a cell the shape lacks is
// left out rather than made (a line shown again after "none" removes
// the pattern cell the plan made and adds no colour or weight); a
// field with any other value is written whole, so its origin becomes
// local. A cell the input stored is written as before. A value the
// inherited cell does not give (absent, except the absentZero cells;
// themed; not a number or colour) is not marked.
func markInherits(st *styleShape, cells []edit.Cell) []edit.Cell {
	if st.shape == nil {
		return cells
	}
	inh := styleInheritedShape(st)
	all := true
	for i := range cells {
		c := &cells[i]
		form, ok := inheritForms[c.N]
		if !ok || c.Drop {
			continue
		}
		c.Inherits = c.Inherits || inheritedEquals(inh, form, c.N, c.V)
		all = all && c.Inherits
	}
	if !all {
		return cells
	}
	return slices.DeleteFunc(cells, func(c edit.Cell) bool {
		return c.Inherits && !styleOwnCell(st, c.N)
	})
}

// styleOwnCell reports whether st's own sheet (as the plan has left
// it) stores cell name.
func styleOwnCell(st *styleShape, name string) bool {
	if st.shape == nil || st.shape.Sheet == nil {
		return false
	}
	_, ok := st.shape.Sheet.Cell(sheet.ShapeCell(name))
	return ok
}

// inheritedEquals reports whether cell name of inh (a shape without
// its own sheet) shows the stored value v in form.
func inheritedEquals(inh *styleShape, form cellForm, name, v string) bool {
	switch form {
	case formColor:
		got, ok := styleColorCell(inh, name)
		want, wantOK := vsd.Color(v)
		return ok && wantOK && got == want
	case formTextBg:
		got, ok := textBgOf(inh)
		none, hex, index, wantOK := vsd.TextBackground(v)
		return ok && wantOK && index < 0 && got.none == none && got.hex == hex
	case formBool:
		got, ok := styleStoredCell(inh, name)
		if !ok {
			return false
		}
		g, gOK := vsd.Bool(got)
		w, wOK := vsd.Bool(v)
		return gOK && wOK && g == w
	}
	got, ok := styleNumberCell(inh, name)
	if _, stored := styleStoredCell(inh, name); !stored && absentZero[name] {
		got, ok = 0, true
	}
	want, wantOK := vsd.Number(v)
	if !ok || !wantOK {
		return false
	}
	switch form {
	case formPoints:
		return geom.FormatNum(got*vsd.PointsPerInch) == geom.FormatNum(want*vsd.PointsPerInch)
	case formPercent:
		return geom.FormatNum(got*100) == geom.FormatNum(want*100)
	}
	return got == want
}

// dropCells returns a Drop cell for each name: a cell of that name the
// plan made is removed, and nothing else is written.
func dropCells(names ...string) []edit.Cell {
	cells := make([]edit.Cell, len(names))
	for i, n := range names {
		cells[i] = edit.Cell{N: n, Drop: true}
	}
	return cells
}
