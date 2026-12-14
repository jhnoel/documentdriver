package inherit

import (
	"iter"
	"strconv"
	"strings"

	"github.com/jhnoel/documentdriver/internal/vsdx/sheet"
	"github.com/jhnoel/documentdriver/internal/vsdx/vsd"
)

// Layer is one row of a page's Layer section in read's form
// (docs/contract.md §8): its Name, its index (the row's IX, which
// LayerMember stores) and the Visible, Print and Lock booleans (false
// when absent or not a boolean). NameUniv is the row's universal name
// ("" when absent), which read does not show but a rename keeps in
// step. Read shows it and page.set compares a plan's layers with it,
// so both use this one decoding.
type Layer struct {
	Name, NameUniv       string
	Index                int
	Visible, Print, Lock bool
}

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
