package edit

// Held is the formatting a plan's inserts pushed past the sheet's last
// row or column (ruling B52): a plan's intermediate states are not
// files, so what an insert pushes past the grid is cut only when the
// plan ends, and a later delete of the same plan that pulls the edge
// back brings it back. It is not in the sheet's text: internal/xlsx/shift
// moves it with every structural edit of the sheet and puts back what
// returns inside the grid; whatever is still held when the plan ends is
// simply not written. Positions are in the sheet's current frame and lie
// past the grid (a row past 1,048,576, a column past XFD). It is at most
// the elements the inserts cut.
type Held struct {
	// Rows are whole rows past the last row (formatting only: their
	// attributes and cells with only a style), ascending by Num.
	Rows []HeldRow
	// Cells are cells with only a style past the last column, in rows
	// inside the grid, ascending by row then column.
	Cells []HeldCell
	// Cols are the parts of cols runs past the last column, ascending.
	Cols []HeldCol
	// ColsTags are the start and end tags of the cols element when the
	// inserts left it with no run (so it was removed), for putting it
	// back.
	ColsTags [2]string
}

// HeldRow is one row past the last row: Num is its row number now, XML
// the text before it (whitespace since the previous row) and the row
// element as it was when it was pushed off (its r and its cells' r name
// the row it had then).
type HeldRow struct {
	Num int
	XML string
}

// HeldCell is one cell past the last column: Row and Col its position
// now, XML the text before it in its row and the cell element as it was
// when it was pushed off.
type HeldCell struct {
	Row, Col int
	XML      string
}

// HeldCol is columns Min..Max (now) of a cols run past the last column.
// XML is the col element as it was when the columns were pushed off
// (its attributes other than min and max are the columns' format), with
// the text before it for a run pushed off whole. Tail is set for the
// columns of a run an insert clipped at the last column (the rest of
// the run stayed in the grid).
type HeldCol struct {
	Min, Max int
	XML      string
	Tail     bool
}

// Empty reports whether h holds nothing.
func (h *Held) Empty() bool {
	return h == nil || len(h.Rows) == 0 && len(h.Cells) == 0 && len(h.Cols) == 0
}

// Held returns what the plan's inserts pushed past the sheet's grid
// and still hold (nil when nothing).
func (s *Sheet) Held() *Held { return s.held }

// SetHeld replaces what the sheet holds past its grid (nil or an empty
// Held: nothing).
func (s *Sheet) SetHeld(h *Held) {
	if h.Empty() {
		h = nil
	}
	s.held = h
}
