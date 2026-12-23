package edit

// holdPlaces turns a deletion in edits, one row's cell edits by column,
// into an empty <c r> when the next cell the row keeps has no r: that
// cell's column is the one after the cell before it, so the place must
// stay taken. cells are the row's cells in the base.
func (s *Sheet) holdPlaces(row int, cells []cellSpan, edits []colEdit) {
	j := len(cells) - 1
	// implied says the next kept cell at or after edits[k+1] has no r.
	implied := false
	for k := len(edits) - 1; k >= 0; k-- {
		e := &edits[k]
		for j >= 0 && cells[j].col > e.col {
			j--
		}
		if j+1 < len(cells) && (k+1 == len(edits) || cells[j+1].col < edits[k+1].col) {
			implied = !hasR(s.base[cells[j+1].start:cells[j+1].end])
		}
		if !e.p.del {
			implied = !hasR(e.p.xml)
		} else if implied && j >= 0 && cells[j].col == e.col {
			e.p = pendingCell{xml: s.emptyCell(row, e.col)}
			implied = false
		}
	}
}
