package edit

import "github.com/jhnoel/documentdriver/internal/xlsx/sheet"

// Anchors returns the array and data-table anchors of the base
// (Index.Anchors) without those whose cell the overlay has emptied or
// given other content.
func (s *Sheet) Anchors() []sheet.Anchor {
	all := s.ix.Anchors()
	if len(s.cells) == 0 {
		return all
	}
	for i, a := range all {
		if !s.anchorGone(a) {
			continue
		}
		kept := append(make([]sheet.Anchor, 0, len(all)-1), all[:i]...)
		for _, b := range all[i+1:] {
			if !s.anchorGone(b) {
				kept = append(kept, b)
			}
		}
		return kept
	}
	return all
}

// anchorGone reports whether the overlay holds an edit of a's cell that
// leaves no array or data-table formula in it.
func (s *Sheet) anchorGone(a sheet.Anchor) bool {
	p, ok := s.cells[cellKey{int32(a.Row), int32(a.Col)}] //nolint:gosec // G115: Scan keeps cells inside the grid
	return ok && !p.anchor
}
