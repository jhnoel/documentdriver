package view

import (
	"math"
	"strconv"

	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// sizeTwips parses a font size (w:sz's w:val, a w:ST_HpsMeasure) as the
// length it stores, in twips: an integer of half points or a universal
// measure read to the twip, whole half points or not
// (model.HpsMeasure), at most the largest uint32.
func sizeTwips(v string) (uint32, bool) {
	t, ok := model.HpsMeasure(v)
	if !ok || t > math.MaxUint32 {
		return 0, false
	}
	return uint32(t), true //nolint:gosec // G115: t is checked to be within uint32 above
}

// lineTwips parses a w:spacing's w:line (a w:ST_SignedTwipsMeasure) in
// twips: an integer or a universal measure read to the twip, from 0 to
// the largest uint32. Under the auto rule the twips are 240ths of a
// line, as Word's Strict files write single spacing as "12pt".
func lineTwips(v string) (uint32, bool) {
	t, ok := model.TwipsMeasure(v)
	if !ok || t < 0 || t > math.MaxUint32 {
		return 0, false
	}
	return uint32(t), true
}

// measureAttr is a length or percentage attribute read shows: the
// element's local name, the local name of the parent it must be under
// ("" for any), the attribute and how it is read.
type measureAttr struct {
	elem, parent, attr string
	read               func(n *tree.Node, v string) bool
}

// twipsOK reports whether v is a twips measure (model.TwipsMeasure).
func twipsOK(_ *tree.Node, v string) bool {
	_, ok := model.TwipsMeasure(v)
	return ok
}

// shownAttrs are the length and percentage attributes read shows, each
// read through the parser its schema type takes (model.TwipsMeasure,
// model.HpsMeasure, model.TableWidth): table and cell widths, cell
// spacing and margins, row height, grid columns, paragraph spacing and
// indents, font sizes and the section lengths.
var shownAttrs = func() []measureAttr {
	width := func(n *tree.Node, v string) bool {
		switch typ := model.AttrOr(n, "type"); typ {
		case "dxa", "pct", "auto", "nil":
			_, ok := model.TableWidth(v, true, typ)
			return ok
		}
		// No type read shows a width for: w is checked against its union.
		_, pct := model.Percent(v)
		return twipsOK(n, v) || pct
	}
	out := []measureAttr{
		{"tblW", "tblPr", "w", width}, {"tcW", "tcPr", "w", width},
		{"tblCellSpacing", "", "w", twipsOK}, {"trHeight", "trPr", "val", twipsOK},
		{"gridCol", "tblGrid", "w", twipsOK},
		{"sz", "rPr", "val", func(_ *tree.Node, v string) bool { _, ok := sizeTwips(v); return ok }},
		{"spacing", "pPr", "before", twipsOK}, {"spacing", "pPr", "after", twipsOK},
		{"spacing", "pPr", "line", func(_ *tree.Node, v string) bool { _, ok := lineTwips(v); return ok }},
	}
	for _, m := range []string{"tcMar", "tblCellMar"} {
		for _, side := range []string{"top", "bottom", "left", "right", "start", "end"} {
			out = append(out, measureAttr{side, m, "w", twipsOK})
		}
	}
	for _, a := range []string{"left", "right", "start", "end", "firstLine", "hanging"} {
		out = append(out, measureAttr{"ind", "pPr", a, twipsOK})
	}
	for elem, attrs := range map[string][]string{
		"pgSz": {"w", "h"}, "pgMar": {"top", "right", "bottom", "left", "header", "footer", "gutter"},
		"cols": {"space"}, "col": {"w", "space"},
	} {
		for _, a := range attrs {
			out = append(out, measureAttr{elem, "", a, twipsOK})
		}
	}
	return out
}()

// shownByElem indexes shownAttrs by element local name.
var shownByElem = func() map[string][]measureAttr {
	m := map[string][]measureAttr{}
	for _, a := range shownAttrs {
		m[a.elem] = append(m[a.elem], a)
	}
	return m
}()

// MeasureFaults walks the WordprocessingML tree under root and returns,
// in document order, why each length or percentage attribute read
// shows (shownAttrs) is left out because its value is in no form its
// schema type allows (or, for a table width, not one its w:type takes;
// for a line height, negative, as LibreOffice writes some):
// read omits such a value, never shows a zero in its place, and says so
// with a note. Each reason is given once.
func MeasureFaults(root *tree.Node) []string {
	if root == nil {
		return nil
	}
	var out []string
	seen := map[string]bool{}
	root.Walk(func(n *tree.Node) bool {
		if !model.IsElement(n) || !model.IsW(n, n.Local()) {
			return true
		}
		for _, a := range shownByElem[n.Local()] {
			if a.parent != "" && !model.IsW(n.Parent(), a.parent) {
				continue
			}
			v, ok := model.Attr(n, a.attr)
			if !ok || a.read(n, v) {
				continue
			}
			r := "w:" + a.elem + " w:" + a.attr + "=" + strconv.Quote(v) + " is not a length read can show; it is left out"
			if !seen[r] {
				seen[r] = true
				out = append(out, r)
			}
		}
		return true
	})
	return out
}

// sizeCSS is the CSS font-size of a size of twips: points, as stored
// (11.3pt for "11.3pt", 10.5pt for 21 half points).
func sizeCSS(twips uint32) string { return formatFloat(float64(twips)/20) + "pt" }
