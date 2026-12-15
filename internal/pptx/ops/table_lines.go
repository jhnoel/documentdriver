package ops

import (
	"strconv"
	"strings"

	"github.com/jhnoel/documentdriver/internal/pptx/ops/edit"
)

// lineEdit is one row or column operation of the plan on a table: count
// lines inserted at, or deleted from, the 0-based position lo of the
// grid as it stood after the edits before it.
type lineEdit struct {
	insert    bool
	lo, count int
}

// lineLog follows a table's rows and columns through the plan: the
// edits in order, per line kind, and the input lines (0-based) the
// deletes removed. A row or column delete removes its cells whole and
// never moves text between cells (a merge whose anchor would go while
// it reaches past the deleted lines is refused), so a cell of the input
// is deleted exactly when its row or its column is.
type lineLog struct {
	edits   [2][]lineEdit
	deleted [2]map[int]bool
}

// origin returns the input line (0-based) that line i of the grid as it
// stands after the logged edits of kind l was, or false for a line the
// plan inserted.
func (g *lineLog) origin(l edit.Line, i int) (int, bool) {
	edits := g.edits[l]
	for k := len(edits) - 1; k >= 0; k-- {
		e := edits[k]
		switch {
		case e.insert && i >= e.lo+e.count:
			i -= e.count
		case e.insert && i >= e.lo:
			return 0, false
		case !e.insert && i >= e.lo:
			i += e.count
		}
	}
	return i, true
}

// tableLog returns the line log of the table at ref, made on first use.
func (t *Tx) tableLog(ref edit.Ref) *lineLog {
	key := tableKey(ref)
	if t.lines == nil {
		t.lines = map[string]*lineLog{}
	}
	g := t.lines[key]
	if g == nil {
		g = &lineLog{deleted: [2]map[int]bool{{}, {}}}
		t.lines[key] = g
	}
	return g
}

// tableKey returns the address of the table at ref as read shows it
// (slide3/s17).
func tableKey(ref edit.Ref) string { return edit.SlideName(ref.Part()) + "/" + ref.Short() }

// logInsert records that count lines of kind l were inserted before or
// after line at (1-based) of the table at ref.
func (t *Tx) logInsert(ref edit.Ref, l edit.Line, at, count int, after bool) {
	lo := at - 1
	if after {
		lo = at
	}
	g := t.tableLog(ref)
	g.edits[l] = append(g.edits[l], lineEdit{insert: true, lo: lo, count: count})
}

// logDelete records that count lines of kind l from line at (1-based)
// of the table at ref were deleted, and which input lines they were.
func (t *Tx) logDelete(ref edit.Ref, l edit.Line, at, count int) {
	g := t.tableLog(ref)
	for i := at - 1; i < at-1+count; i++ {
		if o, ok := g.origin(l, i); ok {
			g.deleted[l][o] = true
		}
	}
	g.edits[l] = append(g.edits[l], lineEdit{lo: at - 1, count: count})
}

// DeletedLines returns the input rows and columns (0-based) of the
// table at addr (slide3/s17, as read shows it) that the plan's row and
// column deletes removed; both are empty for a table no delete touched.
func (t *Tx) DeletedLines(addr string) (rows, cols map[int]bool) {
	g := t.lines[addr]
	if g == nil {
		return nil, nil
	}
	return g.deleted[edit.Rows], g.deleted[edit.Columns]
}

// inputCell returns the address of cell (row, col) (1-based, as the
// grid stands now) of the table at ref as the input addressed it
// (slide3/s17/row:R/cell:C), following the plan's row and column edits;
// a cell of a line the plan inserted keeps its current address, since
// the input had none.
func (t *Tx) inputCell(ref edit.Ref, row, col int) string {
	if g := t.lines[tableKey(ref)]; g != nil {
		r, rok := g.origin(edit.Rows, row-1)
		c, cok := g.origin(edit.Columns, col-1)
		if rok && cok {
			row, col = r+1, c+1
		}
	}
	return tableKey(ref) + "/row:" + strconv.Itoa(row) + "/cell:" + strconv.Itoa(col)
}

// inputAddresses rewrites addresses under the prefix at (as the plan
// addressed the text) to the prefix in (as the input addressed it).
func inputAddresses(addrs []string, at, in string) []string {
	out := make([]string, len(addrs))
	for i, a := range addrs {
		if rest, ok := strings.CutPrefix(a, at+"/"); ok && at != in {
			a = in + "/" + rest
		}
		out[i] = a
	}
	return out
}
