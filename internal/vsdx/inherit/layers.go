package inherit

import (
	"iter"
	"strconv"
	"strings"

	"github.com/jhnoel/documentdriver/internal/vsdx/doc"
	"github.com/jhnoel/documentdriver/internal/vsdx/sheet"
	"github.com/jhnoel/documentdriver/internal/vsdx/vsd"
)

// Layer is one row of a page's Layer section in read's form
// (docs/contract.md §8): its Name, its index (the row's IX, which
// LayerMember stores) and the Visible, Print and Lock booleans (false
// when absent or not a boolean). NameUniv is the row's universal name
// ("" when absent), which read does not show but a rename keeps in
// step. Color and ColorTrans are the stored values of the layer's
// colour cells ("" when absent): Color 255 is no layer colour, 0 to
// 23 an index of Visio's palette, 24 or more an entry of the
// document's colours, or #RRGGBB; ColorTrans is its transparency as a
// fraction (the Layers section Color and Transparency cells). Read
// shows it and page.set compares a plan's layers with it, so both use
// this one decoding.
type Layer struct {
	Name, NameUniv       string
	Index                int
	Visible, Print, Lock bool
	Color, ColorTrans    string
}

// NoLayerColor is the stored Color of a layer that has no colour: its
// shapes keep their own colours (Color Cell (Layers Section): "A value
// of 255 indicates that the layer has no color").
const NoLayerColor = "255"

// PageLayers returns the Layer rows of the page sheet ps that read
// shows, in stored order: every row not stored deleted that has a
// Name cell. Skipped counts the other rows of the section (deleted,
// or with no Name), which read leaves out. A nil sheet has none.
func PageLayers(ps *sheet.Sheet) (shown []Layer, skipped int) {
	if ps == nil {
		return nil, 0
	}
	for _, key := range ps.Rows(vsd.SectionLayer) {
		if ps.Deleted(key) {
			skipped++
			continue
		}
		nameCell, ok := ps.Cell(key.WithCell(vsd.CellLayerName))
		if !ok {
			skipped++
			continue
		}
		l := Layer{Name: nameCell.V, Index: key.RowIX}
		if c, ok := ps.Cell(key.WithCell(vsd.CellLayerNameUniv)); ok {
			l.NameUniv = c.V
		}
		if c, ok := ps.Cell(key.WithCell(vsd.CellLayerColor)); ok {
			l.Color = c.V
		}
		if c, ok := ps.Cell(key.WithCell(vsd.CellLayerColorTrans)); ok {
			l.ColorTrans = c.V
		}
		flag := func(cell string) bool {
			c, ok := ps.Cell(key.WithCell(cell))
			if !ok {
				return false
			}
			b, _ := vsd.Bool(c.V)
			return b
		}
		l.Visible = flag(vsd.CellLayerVisible)
		l.Print = flag(vsd.CellLayerPrint)
		l.Lock = flag(vsd.CellLayerLock)
		shown = append(shown, l)
	}
	return shown, skipped
}

// MemberTokens yields the tokens of a stored LayerMember value
// ("0;2") in stored order, each trimmed, blank ones skipped; each is a
// layer index when MemberIndex takes it. It allocates nothing, as read
// calls it on every shape.
func MemberTokens(v string) iter.Seq[string] {
	return func(yield func(string) bool) {
		for tok := range strings.SplitSeq(v, ";") {
			if tok = strings.TrimSpace(tok); tok != "" && !yield(tok) {
				return
			}
		}
	}
}

// MemberIndex returns the layer index a LayerMember token names, and
// false when it is not a decimal integer.
func MemberIndex(tok string) (int, bool) {
	n, err := strconv.Atoi(tok)
	return n, err == nil
}

// LayerAt returns the first layer of layers whose Index is ix, as
// read resolves a LayerMember index to a layer address.
func LayerAt(layers []Layer, ix int) (Layer, bool) {
	for _, l := range layers {
		if l.Index == ix {
			return l, true
		}
	}
	return Layer{}, false
}

// LayerPaint is a layer's colour as read shows it. None is a layer
// with no colour (Color 255: its shapes keep their own colours);
// Absent a row with no Color cell (nothing derived, nothing shown);
// Underived a Color the document cannot resolve, which read leaves
// out with a note. Otherwise Hex is the colour and, when
// ColorTrans is a number (HasTrans), Trans its transparency in
// percent.
type LayerPaint struct {
	Hex                     string
	Trans                   float64
	HasTrans                bool
	None, Absent, Underived bool
}

// LayerColor returns layer l's colour as read shows it, resolving
// Color through d (a stored #RRGGBB, an entry of the document's
// colours, or an index of Visio's palette, doc.Document.Color) and
// ColorTrans from a fraction to percent.
func LayerColor(d *doc.Document, l Layer) LayerPaint {
	switch l.Color {
	case "":
		return LayerPaint{Absent: true}
	case NoLayerColor:
		return LayerPaint{None: true}
	}
	hex, ok := d.Color(l.Color)
	if !ok {
		return LayerPaint{Underived: true}
	}
	p := LayerPaint{Hex: hex}
	if l.ColorTrans != "" {
		if v, ok := vsd.Scaled(l.ColorTrans, 100); ok {
			p.Trans, p.HasTrans = v, true
		}
	}
	return p
}
