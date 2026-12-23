package edit

import (
	"slices"
	"sort"

	"github.com/jhnoel/documentdriver/internal/xlsx/formula"
	"github.com/jhnoel/documentdriver/internal/xlsx/sheet"
)

// Anchors returns the sheet's array and data-table anchors as the
// overlay over the base leaves them, in row-major order: an anchor whose
// cell an edit cleared or overwrote is gone, one an edit wrote is there.
// The list is kept up to date by the edits, so a call costs nothing; it
// is the sheet's own, to be read before the next edit and not changed.
func (s *Sheet) Anchors() []sheet.Anchor { return s.live }

// resetAnchors makes the live anchors those of the index just built. The
// index's list is shared until the first edit that touches an anchor.
func (s *Sheet) resetAnchors() { s.live, s.liveOwn = s.ix.Anchors(), false }

// anchorEdited keeps the live anchors in step with an edit that made raw
// (the zero cell for a deletion) the cell at k. An edit of a cell that is
// no anchor before or after costs a binary search; clearing the anchors
// of a range in order takes each from the front of the list.
func (s *Sheet) anchorEdited(k cellKey, raw sheet.RawCell) {
	row, col := int(k.row), int(k.col)
	i := sort.Search(len(s.live), func(i int) bool {
		a := &s.live[i]
		return a.Row > row || (a.Row == row && a.Col >= col)
	})
	was := i < len(s.live) && s.live[i].Row == row && s.live[i].Col == col
	now, is := anchorOf(row, col, raw)
	if !was && !is || was && is && s.live[i] == now {
		return
	}
	if !s.liveOwn {
		s.live, s.liveOwn = slices.Clone(s.live), true
	}
	switch {
	case was && is:
		s.live[i] = now
	case is:
		s.live = slices.Insert(s.live, i, now)
	case i == 0:
		s.live = s.live[1:]
	default:
		s.live = slices.Delete(s.live, i, i+1)
	}
}

// anchorOf returns the anchor the cell raw at (row, col) is, as the sheet
// index has it; ok is false for any other cell and for an anchor whose
// ref does not parse.
func anchorOf(row, col int, raw sheet.RawCell) (a sheet.Anchor, ok bool) {
	if !raw.F.Present || (raw.F.Type != sheet.Array && raw.F.Type != sheet.DataTable) {
		return a, false
	}
	ref, ok := formula.ParseArea(raw.F.Ref)
	if !ok {
		return a, false
	}
	return sheet.Anchor{Row: row, Col: col, Ref: ref, Type: raw.F.Type, CM: raw.CM}, true
}
