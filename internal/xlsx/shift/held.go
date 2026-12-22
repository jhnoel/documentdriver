package shift

import (
	"cmp"
	"slices"
	"strconv"
	"strings"

	"github.com/jhnoel/documentdriver/internal/ooxml/xmlscan"
	"github.com/jhnoel/documentdriver/internal/xlsx/edit"
	"github.com/jhnoel/documentdriver/internal/xlsx/formula"
	"github.com/jhnoel/documentdriver/internal/xlsx/sheet"
)

// What an insert pushes past the grid is held for the rest of the plan
// (ruling B52): a plan's intermediate states are not files, so it is
// cut only when the plan ends, and a later delete that pulls the edge
// back brings it back. Apply keeps it on the sheet (edit.Held), moves it
// with every structural edit of the sheet (moveHeld) and puts back what
// comes inside the grid (putBack). Held formatting is never in the
// sheet's text, so whatever is still held when the plan ends is not
// written.

// cloneHeld returns a copy of h that Apply can change before it knows
// the edit succeeds (an empty Held for nil).
func cloneHeld(h *edit.Held) *edit.Held {
	if h == nil {
		return &edit.Held{}
	}
	return &edit.Held{Rows: slices.Clone(h.Rows), Cells: slices.Clone(h.Cells), Cols: slices.Clone(h.Cols), ColsTags: h.ColsTags}
}

// addHeld adds what an insert just pushed past the grid (nh, positions
// after the edit) to h and keeps each list in order.
func addHeld(h, nh *edit.Held) {
	if nh == nil {
		return
	}
	h.Rows = append(h.Rows, nh.Rows...)
	h.Cells = append(h.Cells, nh.Cells...)
	h.Cols = append(h.Cols, nh.Cols...)
	if nh.ColsTags[0] != "" {
		h.ColsTags = nh.ColsTags
	}
	slices.SortStableFunc(h.Rows, func(a, b edit.HeldRow) int { return cmp.Compare(a.Num, b.Num) })
	slices.SortStableFunc(h.Cells, func(a, b edit.HeldCell) int {
		return cmp.Or(cmp.Compare(a.Row, b.Row), cmp.Compare(a.Col, b.Col))
	})
	slices.SortStableFunc(h.Cols, func(a, b edit.HeldCol) int { return cmp.Compare(a.Min, b.Min) })
}

// moveHeld moves what h holds (positions before e) through e, the
// sheet's structural edit: rows and columns past the edge move with the
// lines after the edit, a held cell in rows a delete removes goes with
// them, and the cells of a held row follow a column edit
// (shiftRowCells; a cell of it pushed past XFD is lost: it lies past
// both edges). It returns what e brings back inside the grid, at its
// positions after e, and leaves in h what is still past the grid.
func moveHeld(h *edit.Held, e formula.Edit) (*edit.Held, error) {
	back := &edit.Held{}
	if h.Empty() {
		return back, nil
	}
	end := e.At + e.Count - 1
	move := func(n int) int {
		if e.Kind == formula.InsertRows || e.Kind == formula.InsertCols {
			return n + e.Count
		}
		return n - e.Count
	}
	if e.Kind == formula.InsertRows || e.Kind == formula.DeleteRows {
		rows := h.Rows[:0]
		for _, r := range h.Rows {
			r.Num = move(r.Num)
			if r.Num <= formula.MaxRows {
				back.Rows = append(back.Rows, r)
			} else {
				rows = append(rows, r)
			}
		}
		h.Rows = rows
		cells := h.Cells[:0]
		for _, c := range h.Cells {
			if c.Row >= e.At {
				if e.Kind == formula.DeleteRows && c.Row <= end {
					continue
				}
				c.Row = move(c.Row)
			}
			cells = append(cells, c)
		}
		h.Cells = cells
		return back, nil
	}
	cols := h.Cols[:0]
	for _, c := range h.Cols {
		c.Min, c.Max = move(c.Min), move(c.Max)
		switch {
		case c.Max <= formula.MaxCols:
			back.Cols = append(back.Cols, c)
		case c.Min <= formula.MaxCols:
			back.Cols = append(back.Cols, edit.HeldCol{Min: c.Min, Max: formula.MaxCols, XML: c.XML, Tail: c.Tail})
			cols = append(cols, edit.HeldCol{Min: formula.MaxCols + 1, Max: c.Max, XML: elementOnly(c.XML), Tail: true})
		default:
			cols = append(cols, c)
		}
	}
	h.Cols = cols
	cells := h.Cells[:0]
	for _, c := range h.Cells {
		c.Col = move(c.Col)
		if c.Col <= formula.MaxCols && c.Row <= formula.MaxRows {
			back.Cells = append(back.Cells, c)
		} else {
			cells = append(cells, c)
		}
	}
	h.Cells = cells
	for i, r := range h.Rows {
		x, err := shiftRowCells(r.XML, e)
		if err != nil {
			return nil, err
		}
		h.Rows[i].XML = x
	}
	return back, nil
}

// elementOnly returns x without the text before its first element.
func elementOnly(x string) string {
	if t, ok := firstElement(x); ok {
		return x[t.Start:]
	}
	return x
}

// firstElement returns the first start or empty tag of x.
func firstElement(x string) (xmlscan.Token, bool) {
	for pos := 0; pos < len(x); {
		t, err := xmlscan.Next(x, pos)
		if err != nil {
			return xmlscan.Token{}, false
		}
		if t.IsElement() {
			return t, true
		}
		pos = t.End
	}
	return xmlscan.Token{}, false
}

// putBackRows inserts the rows and cells of back into sd, the sheet's
// new sheetData, in one pass over its rows: rows after the last row,
// cells after the last child of their row, each with the text that was
// before it. What cannot go in as text (a row with no content element,
// a sheetData with none) is returned in later, for the edit layer. A
// cell whose row is not there any more is not put back.
func putBackRows(sd string, back *edit.Held) (string, *edit.Held, error) {
	later := &edit.Held{}
	root, err := xmlscan.Next(sd, 0)
	if err != nil {
		return "", nil, err
	}
	var edits []xmlscan.Edit
	cells := back.Cells
	last, lastRow := root.End, 0
	if root.Kind == xmlscan.StartTag {
		for pos := root.End; pos < len(sd); {
			t, err := xmlscan.Next(sd, pos)
			if err != nil {
				return "", nil, err
			}
			if t.Kind == xmlscan.EndTag {
				break
			}
			if !t.IsElement() {
				pos = t.End
				continue
			}
			cEnd, end, err := xmlscan.ElementEnd(sd, t)
			if err != nil {
				return "", nil, err
			}
			pos = end
			if t.Local(sd) != "row" {
				continue
			}
			last = end
			n, _, _, err := sdRowNum(sd, t, &lastRow)
			if err != nil {
				return "", nil, err
			}
			for len(cells) > 0 && cells[0].Row < n {
				cells = cells[1:]
			}
			i := 0
			for i < len(cells) && cells[i].Row == n {
				i++
			}
			mine := cells[:i]
			cells = cells[i:]
			if len(mine) == 0 {
				continue
			}
			if t.Kind == xmlscan.EmptyTag {
				later.Cells = append(later.Cells, mine...)
				continue
			}
			var text strings.Builder
			for _, c := range mine {
				x, err := retargetCell(c.XML, n, c.Col)
				if err != nil {
					return "", nil, err
				}
				text.WriteString(x)
			}
			at := lastChildEnd(sd, t, cEnd)
			edits = append(edits, xmlscan.Edit{Start: at, End: at, Text: text.String()})
		}
	}
	if len(back.Rows) > 0 {
		if root.Kind != xmlscan.StartTag {
			later.Rows = append(later.Rows, back.Rows...)
		} else {
			var text strings.Builder
			for _, r := range back.Rows {
				x, err := renumberRow(r.XML, r.Num)
				if err != nil {
					return "", nil, err
				}
				text.WriteString(x)
			}
			edits = append(edits, xmlscan.Edit{Start: last, End: last, Text: text.String()})
		}
	}
	out, err := xmlscan.Apply(sd, edits)
	return out, later, err
}

// lastChildEnd returns where the last child element of the element
// starting at t (content ending at cEnd) ends, or t.End when it has none.
func lastChildEnd(x string, t xmlscan.Token, cEnd int) int {
	last := t.End
	for pos := t.End; pos < cEnd; {
		c, err := xmlscan.Next(x, pos)
		if err != nil {
			return last
		}
		if !c.IsElement() {
			pos = c.End
			continue
		}
		_, end, err := xmlscan.ElementEnd(x, c)
		if err != nil {
			return last
		}
		last, pos = end, end
	}
	return last
}

// renumberRow returns held row text x (the text before the row and the
// row) with the row's r and its cells' r naming row num.
func renumberRow(x string, num int) (string, error) {
	t, ok := firstElement(x)
	if !ok {
		return x, nil
	}
	var edits []xmlscan.Edit
	if a, ok := xmlscan.FindAttr(x, t, "r"); ok && a.Value(x) != strconv.Itoa(num) {
		edits = append(edits, xmlscan.Edit{Start: a.ValueStart, End: a.ValueEnd, Text: strconv.Itoa(num)})
	}
	if t.Kind == xmlscan.StartTag {
		cEnd, _, err := xmlscan.ElementEnd(x, t)
		if err != nil {
			return "", err
		}
		for pos := t.End; pos < cEnd; {
			c, err := xmlscan.Next(x, pos)
			if err != nil {
				return "", err
			}
			if !c.IsElement() {
				pos = c.End
				continue
			}
			_, end, err := xmlscan.ElementEnd(x, c)
			if err != nil {
				return "", err
			}
			pos = end
			a, ok := xmlscan.FindAttr(x, c, "r")
			if c.Local(x) != "c" || !ok {
				continue
			}
			cell, ok := formula.ParseCell(strings.TrimSpace(a.Value(x)))
			if !ok {
				continue
			}
			if want := formula.ColumnName(cell.Col) + strconv.Itoa(num); want != a.Value(x) {
				edits = append(edits, xmlscan.Edit{Start: a.ValueStart, End: a.ValueEnd, Text: want})
			}
		}
	}
	return xmlscan.Apply(x, edits)
}

// retargetCell returns held cell text x (the text before the cell and
// the cell) with the cell's r naming row and col.
func retargetCell(x string, row, col int) (string, error) {
	t, ok := firstElement(x)
	if !ok {
		return x, nil
	}
	want := formula.ColumnName(col) + strconv.Itoa(row)
	if a, ok := xmlscan.FindAttr(x, t, "r"); ok && a.Value(x) == want {
		return x, nil
	}
	tag, err := xmlscan.EditTag(x, t, xmlscan.AttrEdit{Name: "r", Value: want})
	if err != nil {
		return "", err
	}
	return x[:t.Start] + tag + x[t.End:], nil
}

// putBackCols puts the held columns back into cols ("" when the sheet
// has none: the element is made from tags, the cols element's own tags
// when an insert emptied it).
func putBackCols(cols string, back []edit.HeldCol, tags [2]string) (string, error) {
	if cols == "" {
		var b strings.Builder
		b.WriteString(tags[0])
		for _, c := range back {
			x, err := setMinMax(c.XML, c.Min, c.Max)
			if err != nil {
				return "", err
			}
			b.WriteString(x)
		}
		b.WriteString(tags[1])
		return b.String(), nil
	}
	_, runs, err := sheet.ColRuns(cols)
	if err != nil {
		return "", err
	}
	if len(runs) == 0 {
		return putBackCols("", back, tags)
	}
	var edits []xmlscan.Edit
	var text strings.Builder
	for _, c := range back {
		if c.Tail {
			r := runs[len(runs)-1]
			if r.Max == c.Min-1 && sameFormat(cols, r.Tag, c.XML) {
				edits = append(edits, xmlscan.Edit{Start: r.MaxAttr.ValueStart, End: r.MaxAttr.ValueEnd, Text: strconv.Itoa(c.Max)})
				continue
			}
		}
		x, err := setMinMax(c.XML, c.Min, c.Max)
		if err != nil {
			return "", err
		}
		text.WriteString(x)
	}
	if text.Len() > 0 {
		at := runs[len(runs)-1].End
		edits = append(edits, xmlscan.Edit{Start: at, End: at, Text: text.String()})
	}
	return xmlscan.Apply(cols, edits)
}

// setMinMax returns held col text x with its col element's min and max
// set to lo and hi.
func setMinMax(x string, lo, hi int) (string, error) {
	t, ok := firstElement(x)
	if !ok {
		return x, nil
	}
	tag, err := xmlscan.EditTag(x, t, xmlscan.AttrEdit{Name: "min", Value: strconv.Itoa(lo)}, xmlscan.AttrEdit{Name: "max", Value: strconv.Itoa(hi)})
	if err != nil {
		return "", err
	}
	return x[:t.Start] + tag + x[t.End:], nil
}

// sameFormat reports whether the col tag t of cols and the col element
// of held text x have the same attributes but min and max, in order.
func sameFormat(cols string, t xmlscan.Token, x string) bool {
	u, ok := firstElement(x)
	if !ok {
		return false
	}
	return formatAttrs(cols, t) == formatAttrs(x, u)
}

// formatAttrs returns the attributes of tag t of x but min and max, as
// name=value lines in order.
func formatAttrs(x string, t xmlscan.Token) string {
	var b strings.Builder
	for a := range xmlscan.Attrs(x, t) {
		if n := a.Name(x); n != "min" && n != "max" {
			b.WriteString(n)
			b.WriteByte('=')
			b.WriteString(a.Value(x))
			b.WriteByte('\n')
		}
	}
	return b.String()
}

// restoreHeld puts back (what an edit brought inside the grid again)
// into the edited sheet's new pieces: sdPiece and colsPiece are the
// indices of sheetData and cols (-1 when absent). It returns the cols
// element to add when the sheet has none and columns come back (made
// from held's cols tags, which it then clears; none when held has no
// tags), and what must go back through the edit layer (putBackLater).
func restoreHeld(pieces []edit.Piece, sdPiece, colsPiece int, back, held *edit.Held) (string, *edit.Held, error) {
	later := &edit.Held{}
	if back.Empty() {
		return "", later, nil
	}
	if (len(back.Rows) > 0 || len(back.Cells) > 0) && sdPiece >= 0 {
		sd, l, err := putBackRows(pieces[sdPiece].XML, back)
		if err != nil {
			return "", nil, err
		}
		pieces[sdPiece].XML, later = sd, l
	}
	if len(back.Cols) == 0 {
		return "", later, nil
	}
	cols := ""
	if colsPiece >= 0 {
		cols = pieces[colsPiece].XML
	}
	if cols == "" && held.ColsTags[0] == "" {
		return "", later, nil
	}
	out, err := putBackCols(cols, back.Cols, held.ColsTags)
	if err != nil {
		return "", nil, err
	}
	held.ColsTags = [2]string{}
	if colsPiece >= 0 {
		pieces[colsPiece].XML = out
		return "", later, nil
	}
	return out, later, nil
}

// putBackLater puts back through the edit layer of s what putBackRows
// could not put back as text: each row's attributes (but r and spans)
// and cells, and each cell.
func putBackLater(s *edit.Sheet, later *edit.Held) error {
	for _, r := range later.Rows {
		x, err := renumberRow(r.XML, r.Num)
		if err != nil {
			return err
		}
		t, ok := firstElement(x)
		if !ok {
			continue
		}
		var attrs []edit.AttrEdit
		for a := range xmlscan.Attrs(x, t) {
			if n := a.Name(x); n != "r" && n != "spans" {
				attrs = append(attrs, edit.AttrEdit{Name: n, Value: a.Value(x)})
			}
		}
		if len(attrs) > 0 {
			if err := s.SetRowAttrs(r.Num, attrs...); err != nil {
				return err
			}
		}
		if t.Kind != xmlscan.StartTag {
			continue
		}
		cEnd, _, err := xmlscan.ElementEnd(x, t)
		if err != nil {
			return err
		}
		if err := eachCell(x, t.End, cEnd, func(c xmlscan.Token, end, col int) error {
			return s.SetCell(r.Num, col, x[c.Start:end])
		}); err != nil {
			return err
		}
	}
	for _, c := range later.Cells {
		x, err := retargetCell(elementOnly(c.XML), c.Row, c.Col)
		if err != nil {
			return err
		}
		if err := s.SetCell(c.Row, c.Col, x); err != nil {
			return err
		}
	}
	return nil
}

// eachCell calls fn for each c child of a row whose content is
// x[from:to], with the element's end and its column (its r, or the
// column after the previous cell's).
func eachCell(x string, from, to int, fn func(c xmlscan.Token, end, col int) error) error {
	col := 0
	for pos := from; pos < to; {
		c, err := xmlscan.Next(x, pos)
		if err != nil {
			return err
		}
		if !c.IsElement() {
			pos = c.End
			continue
		}
		_, end, err := xmlscan.ElementEnd(x, c)
		if err != nil {
			return err
		}
		pos = end
		if c.Local(x) != "c" {
			continue
		}
		col++
		if a, ok := xmlscan.FindAttr(x, c, "r"); ok {
			if cell, ok := formula.ParseCell(strings.TrimSpace(a.Value(x))); ok {
				col = cell.Col
			}
		}
		if err := fn(c, end, col); err != nil {
			return err
		}
	}
	return nil
}

// shiftRowCells returns held row text x (the text before the row and
// the row) with its cells moved by column edit e: a cell at or after an
// insert moves right (one pushed past XFD goes, with the text before
// it), a cell a delete removes goes, and one after it moves left; a
// moved cell's r names its new column (one with no r gains one).
func shiftRowCells(x string, e formula.Edit) (string, error) {
	t, ok := firstElement(x)
	if !ok || t.Kind != xmlscan.StartTag {
		return x, nil
	}
	cEnd, _, err := xmlscan.ElementEnd(x, t)
	if err != nil {
		return "", err
	}
	row := 0
	if a, ok := xmlscan.FindAttr(x, t, "r"); ok {
		if n, err := strconv.Atoi(strings.TrimSpace(a.Value(x))); err == nil {
			row = n
		}
	}
	end := e.At + e.Count - 1
	prevEnd := t.End
	var edits []xmlscan.Edit
	err = eachCell(x, t.End, cEnd, func(c xmlscan.Token, cellEnd, col int) error {
		lead := prevEnd
		prevEnd = cellEnd
		if col < e.At {
			return nil
		}
		nc := col + e.Count
		if e.Kind == formula.DeleteCols {
			if col <= end {
				edits = append(edits, xmlscan.Edit{Start: lead, End: cellEnd})
				return nil
			}
			nc = col - e.Count
		}
		if nc > formula.MaxCols {
			edits = append(edits, xmlscan.Edit{Start: lead, End: cellEnd})
			return nil
		}
		r := row
		if a, ok := xmlscan.FindAttr(x, c, "r"); ok {
			if cell, ok := formula.ParseCell(strings.TrimSpace(a.Value(x))); ok {
				r = cell.Row
			}
		}
		if r < 1 {
			return nil
		}
		tag, err := xmlscan.EditTag(x, c, xmlscan.AttrEdit{Name: "r", Value: formula.ColumnName(nc) + strconv.Itoa(r)})
		if err != nil {
			return err
		}
		edits = append(edits, xmlscan.Edit{Start: c.Start, End: c.End, Text: tag})
		return nil
	})
	if err != nil {
		return "", err
	}
	return xmlscan.Apply(x, edits)
}
