package ops

import (
	"strconv"

	"github.com/jhnoel/documentdriver/internal/geom"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/opc"
	"github.com/jhnoel/documentdriver/internal/vsdx/edit"
	"github.com/jhnoel/documentdriver/internal/vsdx/formula"
	"github.com/jhnoel/documentdriver/internal/vsdx/inherit"
	"github.com/jhnoel/documentdriver/internal/vsdx/sheet"
	"github.com/jhnoel/documentdriver/internal/vsdx/vsd"
)

// placeForms are the shape-level cells of an object's place, and of
// its text block's, compared in the form read shows them: lengths in
// points, angles in degrees, flips as booleans. A cell of these the
// plan made is removed by SettleCells when the shape shows its value
// without it.
var placeForms = map[string]cellForm{
	vsd.CellPinX: formPoints, vsd.CellPinY: formPoints,
	vsd.CellWidth: formPoints, vsd.CellHeight: formPoints,
	vsd.CellLocPinX: formPoints, vsd.CellLocPinY: formPoints,
	vsd.CellBeginX: formPoints, vsd.CellBeginY: formPoints,
	vsd.CellEndX: formPoints, vsd.CellEndY: formPoints,
	vsd.CellTxtPinX: formPoints, vsd.CellTxtPinY: formPoints,
	vsd.CellTxtWidth: formPoints, vsd.CellTxtHeight: formPoints,
	vsd.CellTxtLocPinX: formPoints, vsd.CellTxtLocPinY: formPoints,
	vsd.CellAngle: formDegrees, vsd.CellTxtAngle: formDegrees,
	vsd.CellFlipX: formBool, vsd.CellFlipY: formBool,
	// The image placement of a foreign shape, which a place write
	// recomputes from its size (vsd has no names for these cells).
	"ImgOffsetX": formPoints, "ImgOffsetY": formPoints,
	"ImgWidth": formPoints, "ImgHeight": formPoints,
}

// placeSections are the sections whose cells are lengths a place
// write recomputes (Geometry rows, control handles, connection
// points): compared in points. Control handles are stored as section
// Control, where text_block writes its TextPosition row.
var placeSections = map[string]bool{
	vsd.SectionGeometry: true, controlSection: true, vsd.SectionConnection: true,
}

// SettleCells settles, after the plan's last operation, the cells the
// plan wrote (edit.Workspace.SettleCells, rulings A5, D8 and D9):
//
//   - a cell of the input whose value read shows as the input's, and
//     whose formula is the input's (or none or the inherited marker,
//     where the input's is on the allow list: settleFormulaKept; or
//     none, where the input's binds it to its unchanged group:
//     groupBoundIntact), gets the input's own V, U and F back;
//   - when read shows a 2-D shape where the input placed it (placeBack:
//     box, rot and flips from its place cells), each of its place cells
//     (placeCells; textCells and the Control row the text pins read
//     when its text block's box is the input's too) gets the input's
//     bytes back, or is removed when the plan made
//     it, though a box sent back in read's rounding left it in other
//     digits;
//   - on such a shape, a value a place write recomputed (a place or
//     text-block cell or a Geometry, Control or Connection cell with the
//     input's formula, or one the plan made with none or F="Inh")
//     follows: it goes back too unless another cell of the shape is
//     kept;
//   - a place cell the plan made, holding no formula of its own, is
//     removed when the shape shows the same value without it (its
//     master's, then its style chain's);
//   - a style cell the plan made with the value the shape shows
//     without it (markInherits writes a field with any other value
//     whole) follows: it goes once no other cell of the shape is kept,
//     the rest of its field being the input's again.
//
// A page sheet's cells are only restored.
// inches is whether the plan's units are inches: a length then reads
// the same only at every digit read shows in inches (shownLength).
func SettleCells(ws *edit.Workspace, inches bool) error {
	r := inherit.New(ws.Doc())
	shapes := map[*tree.Node]*styleShape{}
	places := map[*tree.Node]placeVerdict{}
	groups := groupPlaces{}
	verdict := func(c edit.WrittenCell) placeVerdict {
		v, done := places[c.Sheet]
		if !done {
			v = placeBack(ws, r, groups, c.Part, c.Sheet, inches)
			places[c.Sheet] = v
		}
		return v
	}
	// placeIsBack: the shape is where the input placed it, so a value
	// a place write recomputed may follow its cells back (it stays
	// when another cell of the shape is kept, as a text block moved
	// on purpose keeps its own).
	placeIsBack := func(c edit.WrittenCell) bool {
		v := verdict(c)
		if textControl(c.Key) {
			// A control row a connector's text pins read follows only
			// when the text block is back too.
			return v.shape && v.text
		}
		return v.shape
	}
	// placeCellBack: the cell is a place cell of a shape read shows
	// where the input placed it (a text cell needs the text block
	// back as well); or a cell of the control row a connector's text
	// pins read, once the text block is back (text_block writes it
	// with the pins, so it goes back with them).
	placeCellBack := func(c edit.WrittenCell) bool {
		if textControl(c.Key) {
			v := verdict(c)
			return v.shape && v.text
		}
		if c.Key.Section != "" {
			return false
		}
		if placeCells[c.Key.Cell] {
			return verdict(c).shape
		}
		v := verdict(c)
		return textCells[c.Key.Cell] && v.shape && v.text
	}
	var judged *tree.Node
	return ws.SettleCells(func(c edit.WrittenCell) edit.Settlement {
		if judged != c.Sheet {
			// The sheet judged before this one is settled by now: its
			// cells may have changed.
			delete(groups, judged)
			judged = c.Sheet
		}
		if c.PageSheet {
			if !c.Made && c.HadV && settleFormulaKept(c.F, c.OrigF) && shownSame(r, c.Key, c.OrigV, c.V, inches) {
				return edit.Restore
			}
			return edit.Keep
		}
		if !c.Made {
			kept := settleFormulaKept(c.F, c.OrigF) || (c.F == "" && groupBoundIntact(ws, c.Sheet, c.OrigF))
			if c.HadV && kept && shownSame(r, c.Key, c.OrigV, c.V, inches) {
				return edit.Restore
			}
			if c.HadV && kept && placeCellBack(c) {
				return edit.Restore
			}
			if c.F != "" && c.F == c.OrigF && placeDependent(c.Key) && placeIsBack(c) {
				return edit.Follow
			}
			return edit.Keep
		}
		style := settleStyleCell(c)
		if !settleDroppable(c) && !style {
			return edit.Keep
		}
		st := shapes[c.Sheet]
		if st == nil {
			st = &styleShape{res: r, shape: textShapeOf(c.Sheet)}
			st.shape.Page = pageShapeOf(r, c.Part)
			shapes[c.Sheet] = st
		}
		shown, ok := shownWithout(r, st.shape, c.Key)
		inherited := ok && shownSame(r, c.Key, shown, c.V, inches)
		if style {
			// A cell markInherits wrote to keep a field whole goes
			// once the rest of the shape is back to the input's.
			if inherited {
				return edit.Follow
			}
			return edit.Keep
		}
		if inherited {
			return edit.Drop
		}
		if placeIsBack(c) {
			if placeCellBack(c) {
				return edit.Drop
			}
			return edit.Follow
		}
		return edit.Keep
	})
}

// shownWithout returns the value read would show for the cell at key
// of shape s without that cell of its own: the effective value from
// its master shape or style chain, a theme value included
// (inherit.Resolver.Effective), evaluated with the rest of s's own
// sheet in place, since a theme value depends on the shape's own theme
// index and quick style cells. It reports false when no sheet on that
// chain stores the cell or its themed value is not derived.
func shownWithout(r *inherit.Resolver, s *inherit.Shape, key sheet.Key) (string, bool) {
	if s == nil {
		return "", false
	}
	without := *s
	without.Sheet = s.Sheet.Without(key)
	cell, _, ok, _ := r.Effective(&without, key)
	if !ok || cell.V == vsd.ValueThemed {
		return "", false
	}
	return cell.V, true
}

// pageShapeOf returns the page sheet of the page stored in part, for a
// theme index cell that stores 65534 (inherit.Shape.Page), and nil
// when no page of the document is stored there or it has no page sheet.
func pageShapeOf(r *inherit.Resolver, part string) *inherit.Shape {
	key := opc.PartKey(part)
	for _, e := range r.Doc().Pages {
		if opc.PartKey(e.Part) == key && e.PageSheet != nil {
			return inherit.PageShape(e.PageSheet)
		}
	}
	return nil
}

// settleStyleCell reports whether c is a shape-level style cell
// (inheritForms, not a place cell) holding no formula of its own or the
// inherited marker: one markInherits writes with the rest of its field.
func settleStyleCell(c edit.WrittenCell) bool {
	if c.Key.Section != "" || (c.F != "" && c.F != vsd.FormulaInherited) {
		return false
	}
	_, style := inheritForms[c.Key.Cell]
	_, place := placeForms[c.Key.Cell]
	return style && !place
}

// placeCells are the shape-level cells of a 2-D shape's place, which
// read shows together as box, rot, flip_h and flip_v (placeBack).
var placeCells = map[string]bool{
	vsd.CellPinX: true, vsd.CellPinY: true, vsd.CellWidth: true, vsd.CellHeight: true,
	vsd.CellLocPinX: true, vsd.CellLocPinY: true, vsd.CellAngle: true,
	vsd.CellFlipX: true, vsd.CellFlipY: true,
}

// textCells are the shape-level cells of a text block's place, which
// read shows together as text_block's box and angle (placeBack).
var textCells = map[string]bool{
	vsd.CellTxtPinX: true, vsd.CellTxtPinY: true, vsd.CellTxtWidth: true, vsd.CellTxtHeight: true,
	vsd.CellTxtLocPinX: true, vsd.CellTxtLocPinY: true, vsd.CellTxtAngle: true,
}

// textControl reports whether key is a cell of a control handle's row,
// which a Dynamic connector's TxtPinX and TxtPinY read (text_block
// writes its TextPosition row).
func textControl(key sheet.Key) bool {
	return key.Section == controlSection
}

// placeDependent reports whether key names a cell a place write
// recomputes from the cells it writes (edit.RecomputeShape): a
// shape-level place or text-block cell (placeForms) or a cell of a
// place section (placeSections).
func placeDependent(key sheet.Key) bool {
	if key.Section == "" {
		_, ok := placeForms[key.Cell]
		return ok
	}
	return placeSections[key.Section]
}

// settleFormulaKept reports whether a cell's formula f, after the
// plan, lets a restore put the input's orig back: the same formula,
// or none or the inherited marker where the input's is on the allow
// list (the F="Inh" a write dropped, a constant). An input formula
// outside it (a group member's Sheet.<group>!Width*k that
// group.ungroup or a box replaced by its value) is not brought back.
func settleFormulaKept(f, orig string) bool {
	return f == orig || (formula.Allowed(orig) && (f == "" || f == vsd.FormulaInherited))
}

// groupBoundIntact reports whether the input formula orig of a cell
// of shape el, which a write replaced by its value, may come back: it
// binds the cell to the size of the group el is still in
// (Sheet.<group>!Width*k or Height*k, groupScaleFormula), and the
// plan left that group's Width or Height cell as the input had it.
func groupBoundIntact(ws *edit.Workspace, el *tree.Node, orig string) bool {
	shapes := el.Parent()
	if shapes == nil || shapes.Local() != vsd.ElemShapes {
		return false
	}
	g := shapes.Parent()
	if g == nil || g.Local() != vsd.ElemShape {
		return false
	}
	id, ok := g.Attr("ID")
	if !ok {
		return false
	}
	gid, err := strconv.ParseUint(id, 10, 32)
	if err != nil {
		return false
	}
	side, _, ok := groupScaleFormula(orig, uint32(gid))
	if !ok {
		return false
	}
	for c := range g.ElementsSeq() {
		if n, _ := c.Attr("N"); c.Local() == vsd.ElemCell && n == side {
			return !c.Modified() && !ws.Core().Created(c)
		}
	}
	return true
}

// settleDroppable reports whether a cell the plan made may be removed:
// a place cell (placeDependent) with no formula or the inherited
// marker.
func settleDroppable(c edit.WrittenCell) bool {
	return (c.F == "" || c.F == vsd.FormulaInherited) && placeDependent(c.Key)
}

// shownSame reports whether the stored values a and b of the cell key
// read the same: in the form read shows the field the cell belongs to
// (inheritForms and placeForms for a shape-level cell, points for a
// place section's), else as the same text or the same number.
func shownSame(r *inherit.Resolver, key sheet.Key, a, b string, inches bool) bool {
	if a == b {
		return true
	}
	form, known := cellForm(0), false
	switch {
	case key.Section == "":
		// placeForms first: Angle is a plain number to markInherits
		// but read shows it in degrees.
		if form, known = placeForms[key.Cell]; !known {
			form, known = inheritForms[key.Cell]
		}
	case placeSections[key.Section]:
		form, known = formPoints, true
	}
	switch {
	case known && form == formColor:
		x, xOK := r.Doc().Color(a)
		y, yOK := r.Doc().Color(b)
		return xOK && yOK && x == y
	case known && form == formTextBg:
		an, ah, ai, aOK := vsd.TextBackground(a)
		bn, bh, bi, bOK := vsd.TextBackground(b)
		return aOK && bOK && an == bn && ah == bh && ai == bi
	case known && form == formBool:
		x, xOK := vsd.Bool(a)
		y, yOK := vsd.Bool(b)
		return xOK && yOK && x == y
	}
	x, xOK := vsd.Number(a)
	y, yOK := vsd.Number(b)
	if !xOK || !yOK {
		return false
	}
	if !known {
		return x == y
	}
	return sameInForm(form, x, y, inches)
}

// sameInForm reports whether the numbers x and y read the same in
// form: points (in the plan's units: inches at full precision
// when inches) and percent to read's two decimals, degrees as read
// shows an angle, anything else as the same number.
func sameInForm(form cellForm, x, y float64, inches bool) bool {
	switch form {
	case formPoints:
		return vsd.ShowInches(x, inches) == vsd.ShowInches(y, inches)
	case formPercent:
		return geom.FormatNum(x*100) == geom.FormatNum(y*100)
	case formDegrees:
		return geom.FormatNum(vsd.Degrees(x)) == geom.FormatNum(vsd.Degrees(y))
	}
	return x == y
}
