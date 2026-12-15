package apply

import (
	"fmt"
	"maps"
	"slices"
	"strings"

	"github.com/jhnoel/documentdriver/internal/ooxml/xmlscan"
	"github.com/jhnoel/documentdriver/internal/xlsx/edit"
	"github.com/jhnoel/documentdriver/internal/xlsx/formula"
	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
	"github.com/jhnoel/documentdriver/internal/xlsx/sheet"
)

// The deleted side of ruling C7: an insert drops formatting alone that
// it pushes past row 1,048,576 or column XFD (a cols run, a row's
// attributes, a cell with only a style; internal/xlsx/shift), and the
// result lists the rows or columns it dropped in deleted, by their
// input numbers. A line is listed when it held formatting before the
// insert and reads differently after it: a cols run that still reaches
// XFD with the same attributes leaves the last column reading as before,
// and lists nothing.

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

// lost returns the lines of the band that held formatting before the
// insert and read differently after it (in the frame before the
// insert), ascending; none when the sheet cannot be read after it.
func (b *edgeBand) lost(ws *edit.Workspace) []int {
	s, err := ws.Sheet(b.sheet)
	if err != nil {
		return nil
	}
	after, err := edgeLines(s, b.rows, b.lo, b.hi, b.before)
	if err != nil {
		return nil
	}
	var out []int
	for _, l := range slices.Sorted(maps.Keys(b.before)) {
		if after[l] != b.before[l] {
			out = append(out, l)
		}
	}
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
			b.WriteString("row")
			for _, a := range attrs {
				if a.Name != "r" && a.Name != "spans" {
					fmt.Fprintf(&b, " %s=%q", a.Name, a.Value)
				}
			}
			add(l, b.String())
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

// edgeDeleted returns the lines insert b dropped (b.lost) as deleted
// addresses in the input's numbering: each run of consecutive lines
// mapped back through the plan's earlier edits on the sheet
// (inputLines), without lines an earlier insert made. It is called
// before step records the insert's own edit.
func (o *origins) edgeDeleted(b *edgeBand, ws *edit.Workspace) []string {
	lines := b.lost(ws)
	kind := formula.DeleteCols
	if b.rows {
		kind = formula.DeleteRows
	}
	var out []string
	for i := 0; i < len(lines); {
		j := i
		for j+1 < len(lines) && lines[j+1] == lines[j]+1 {
			j++
		}
		out = append(out, o.inputLines(formula.Edit{Kind: kind, Sheet: b.sheet, At: lines[i], Count: lines[j] - lines[i] + 1})...)
		i = j + 1
	}
	return out
}
