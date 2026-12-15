package apply

import (
	"fmt"
	"maps"
	"slices"
	"strings"

	"github.com/jhnoel/documentdriver/internal/casefold"
	"github.com/jhnoel/documentdriver/internal/ooxml/xmlscan"
	"github.com/jhnoel/documentdriver/internal/xlsx/edit"
	"github.com/jhnoel/documentdriver/internal/xlsx/formula"
	"github.com/jhnoel/documentdriver/internal/xlsx/model"
	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
	"github.com/jhnoel/documentdriver/internal/xlsx/sheet"
)

// The deleted side of rulings C7 and B52: formatting alone an insert
// pushes past row 1,048,576 or column XFD (a cols run, a row's
// attributes, a cell with only a style) is held for the rest of the
// plan (internal/xlsx/shift) and cut only if it is still past the grid
// when the plan ends; the result then lists the rows or columns it held,
// by their input numbers, where the output differs: a line is listed
// when it held formatting when it was pushed off and the output's line
// of that number reads differently. A cols run that still reaches XFD
// with the same attributes leaves the last column reading as before and
// lists nothing; a row with no attributes and no cells held nothing.

// edgeBand is the lines one insert pushes past the grid, read before it
// runs.
type edgeBand struct {
	sheet string
	rows  bool
	// lo and hi are the lines pushed off, in the frame before the
	// insert; before is what each of them that held formatting held
	// (edgeLines).
	lo, hi int
	before map[int]string
}

// edgeBefore returns the band op pushes past the grid and what its lines
// hold, read before op runs; nil when op is not a row.insert or
// column.insert, when no line of the band holds anything, or when the
// sheet cannot be read (the op then refuses on its own).
//
// Cost: for a row insert, the sheet's pending edits flushed (as the
// insert does first anyway, Sheet.Pieces) and its index's last rows; a
// scan of the band's rows only when one of them exists. For a column
// insert, the cols element and one scan of the sheet for cells in the
// band's columns.
func edgeBefore(ws *edit.Workspace, op ops.Spec) *edgeBand {
	var b edgeBand
	var at, count, limit int
	switch o := op.(type) {
	case *ops.RowInsert:
		b.sheet, b.rows, at, count, limit = o.At.Sheet, true, o.At.From, insertCount(o.Count), formula.MaxRows
		if o.Position == ops.After {
			at++
		}
	case *ops.ColumnInsert:
		b.sheet, at, count, limit = o.At.Sheet, o.At.From, insertCount(o.Count), formula.MaxCols
		if o.Position == ops.After {
			at++
		}
	default:
		return nil
	}
	b.lo, b.hi = max(at, limit-count+1), limit
	if b.lo > b.hi || b.lo < 1 {
		return nil
	}
	s, err := ws.Sheet(b.sheet)
	if err != nil {
		return nil
	}
	if b.rows {
		if _, err := s.Pieces(); err != nil {
			return nil
		}
		if !rowsInBand(s.Index(), b.lo) {
			return nil
		}
	}
	b.before, err = edgeLines(s, b.rows, b.lo, b.hi, nil)
	if err != nil || len(b.before) == 0 {
		return nil
	}
	return &b
}

// insertCount is an insert's count (default 1).
func insertCount(c *int) int {
	n := 1
	if c != nil {
		n = *c
	}
	return n
}

// rowsInBand reports whether ix holds a row numbered lo or more.
func rowsInBand(ix *sheet.Index, lo int) bool {
	n := ix.Rows()
	if n == 0 {
		return false
	}
	num, _, _ := ix.Row(n - 1)
	return num >= lo
}

// rowsIn returns the numbers of the rows ix holds from lo to hi,
// ascending, walking its rows from the last (rows are in order).
func rowsIn(ix *sheet.Index, lo, hi int) []int {
	var out []int
	for i := ix.Rows() - 1; i >= 0; i-- {
		num, _, _ := ix.Row(i)
		if num < lo {
			break
		}
		if num <= hi {
			out = append(out, num)
		}
	}
	slices.Reverse(out)
	return out
}

// edgeLines returns what each line lo..hi of s holds (rows: the row's
// attributes but r and spans, and its cells; columns: the attributes of
// the cols run covering it but min and max, and its cells), keyed by
// line, for the lines that hold anything; with only set, for those
// lines alone. A cell is its row or column, its style, and whether it
// holds a value or formula.
func edgeLines(s *edit.Sheet, rows bool, lo, hi int, only map[int]string) (map[int]string, error) {
	out := map[int]string{}
	var b strings.Builder
	add := func(line int, text string) {
		if only != nil {
			if _, ok := only[line]; !ok {
				return
			}
		}
		out[line] += text
	}
	if rows {
		for _, l := range rowsIn(s.Index(), lo, hi) {
			attrs, found, err := s.RowAttrs(l)
			if err != nil {
				return nil, err
			}
			if !found {
				continue
			}
			b.Reset()
			for _, a := range attrs {
				if a.Name != "r" && a.Name != "spans" {
					fmt.Fprintf(&b, " %s=%q", a.Name, a.Value)
				}
			}
			if b.Len() > 0 {
				// A row with no attributes but r and spans holds
				// nothing of its own (ruling B52).
				add(l, "row"+b.String())
			}
		}
	} else {
		runs, err := colRunAttrs(s)
		if err != nil {
			return nil, err
		}
		for _, r := range runs {
			for c := max(r.min, lo); c <= min(r.max, hi); c++ {
				add(c, "col"+r.attrs)
			}
		}
	}
	r1, c1, r2, c2 := 1, lo, formula.MaxRows, hi
	if rows {
		r1, c1, r2, c2 = lo, 1, hi, formula.MaxCols
	}
	err := s.Each(r1, c1, r2, c2, func(c edit.Cell) error {
		line, at := c.Col, c.Row
		if rows {
			line, at = c.Row, c.Col
		}
		filled := c.Raw.HasV || c.Raw.HasIS || c.Raw.F.Present
		add(line, fmt.Sprintf(" c%d:%d:%t:%t", at, c.Raw.S, c.Raw.SOK, filled))
		return nil
	})
	return out, err
}

// colRun is one col element of a sheet's cols: its span and its
// attributes but min and max, as written (name="value" pairs).
type colRun struct {
	min, max int
	attrs    string
}

// colRunAttrs returns the runs of every cols element of s, in order;
// none when it has no cols.
func colRunAttrs(s *edit.Sheet) ([]colRun, error) {
	xml, present, err := s.Element("cols")
	if err != nil || !present {
		return nil, err
	}
	var out []colRun
	for pos := 0; pos < len(xml); {
		t, err := xmlscan.Next(xml, pos)
		if err != nil {
			return nil, err
		}
		if !t.IsElement() {
			pos = t.End
			continue
		}
		_, end, err := xmlscan.ElementEnd(xml, t)
		if err != nil {
			return nil, err
		}
		_, runs, err := sheet.ColRuns(xml[t.Start:end])
		if err != nil {
			return nil, err
		}
		elem := xml[t.Start:end]
		for _, r := range runs {
			var b strings.Builder
			for a := range xmlscan.Attrs(elem, r.Tag) {
				if n := a.Name(elem); n != "min" && n != "max" {
					fmt.Fprintf(&b, " %s=%q", n, a.Value(elem))
				}
			}
			out = append(out, colRun{min: r.Min, max: r.Max, attrs: b.String()})
		}
		pos = end
	}
	return out, nil
}

// edgeRecord is what one insert pushed past the grid that held
// formatting: the lines, by input number, with what each held then.
type edgeRecord struct {
	// in is the sheet's input name; s the sheet (the output is read
	// from it when the plan ends).
	in   string
	s    *edit.Sheet
	rows bool
	// lines are the input numbers of the lines pushed off, ascending,
	// and before what each held (edgeLines).
	lines  []int
	before []string
}

// edgeHeld records what insert b pushed past the grid, by input line
// number (lines an earlier op of the plan made are left out). It is
// called after the insert ran and before step records its edit, so
// b's lines are in the frame of the plan's earlier edits.
func (o *origins) edgeHeld(b *edgeBand, ws *edit.Workspace) *edgeRecord {
	in, ok := o.sheet(b.sheet)
	if !ok {
		return nil
	}
	s, err := ws.Sheet(b.sheet)
	if err != nil {
		return nil
	}
	r := &edgeRecord{in: in, s: s, rows: b.rows}
	prior := o.edits[casefold.Simple(in)]
	for _, l := range slices.Sorted(maps.Keys(b.before)) {
		runs := [][2]int{{l, l}}
		for i := len(prior) - 1; i >= 0 && len(runs) > 0; i-- {
			if isRowEdit(prior[i]) == b.rows {
				runs = undo(runs, prior[i])
			}
		}
		if len(runs) == 1 {
			r.lines = append(r.lines, runs[0][0])
			r.before = append(r.before, b.before[l])
		}
	}
	if len(r.lines) == 0 {
		return nil
	}
	return r
}

// isRowEdit reports whether e inserts or deletes rows.
func isRowEdit(e formula.Edit) bool {
	return e.Kind == formula.InsertRows || e.Kind == formula.DeleteRows
}

// edgeCut returns, when the plan has ended, the deleted addresses of
// the lines recs held that are still past the grid (their input number
// carried through every edit of the plan on the sheet lands past the
// last row or column) and whose number reads differently in the output
// than it read when pushed off: each run of consecutive lines of one
// record as one address, in the input's numbering, records in plan
// order. A line a later delete brought back is not listed; nor is one
// on a sheet the plan deleted.
func (o *origins) edgeCut(ws *edit.Workspace, recs []*edgeRecord) []string {
	var out []string
	for _, r := range recs {
		now, ok := ws.Sheet(r.s.Name())
		if ok != nil || now != r.s {
			continue
		}
		limit := formula.MaxCols
		if r.rows {
			limit = formula.MaxRows
			if _, err := now.Pieces(); err != nil {
				continue
			}
		}
		var cut []int
		for i, l := range r.lines {
			if o.forward(r.in, r.rows, l) <= limit {
				continue
			}
			after, err := edgeLines(now, r.rows, l, l, nil)
			if err != nil || after[l] != r.before[i] {
				cut = append(cut, l)
			}
		}
		for i := 0; i < len(cut); {
			j := i
			for j+1 < len(cut) && cut[j+1] == cut[j]+1 {
				j++
			}
			if r.rows {
				out = append(out, model.Rows(r.in, cut[i], cut[j]))
			} else {
				out = append(out, model.Cols(r.in, cut[i], cut[j]))
			}
			i = j + 1
		}
	}
	return out
}

// forward returns where input line l of the sheet whose input name is
// in lies after every edit of the plan on it along the axis (rows or
// columns), on a grid with no last line: what an insert pushed past the
// edge is past it by that much, and a delete brings it back.
func (o *origins) forward(in string, rows bool, l int) int {
	for _, e := range o.edits[casefold.Simple(in)] {
		if isRowEdit(e) != rows || l < e.At {
			continue
		}
		if e.Kind == formula.InsertRows || e.Kind == formula.InsertCols {
			l += e.Count
		} else {
			l -= e.Count
		}
	}
	return l
}
