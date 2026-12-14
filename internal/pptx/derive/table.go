package derive

import (
	"errors"
	"fmt"
	"strings"

	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// Table is the grid of a DrawingML table (a:tbl), the read half that the
// read model and the cell writes share. Each part is read on its own:
// one that cannot be read is nil with its reason, and the others stand.
type Table struct {
	// Cols are the a:gridCol widths, in order; nil with ColsErr when one
	// is absent or not whole EMU.
	Cols    []EMU
	ColsErr error
	// Rows are the a:tr heights, in order; nil with RowsErr when one is
	// absent or not whole EMU.
	Rows    []EMU
	RowsErr error
	// Cells are the a:tc of each row, one per grid column; nil with
	// CellsErr when the grid is inconsistent: no a:tblGrid, a row whose
	// cell count is not the grid's column count or that holds an element
	// other than a:tc and a:extLst, a span that is not a positive
	// integer or reaches past the grid, or a merge flag that is not an
	// xsd:boolean.
	Cells    [][]TableCell
	CellsErr error
}

// TableCell is one a:tc as stored.
type TableCell struct {
	// Elem is the a:tc element; Body its a:txBody, nil when it has none.
	Elem, Body *tree.Node
	// GridSpan and RowSpan are @gridSpan and @rowSpan, 1 when absent
	// (the schema default).
	GridSpan, RowSpan int
	// HMerge and VMerge are @hMerge and @vMerge: the cell is covered by
	// a span of the cell to its left or above it.
	HMerge, VMerge bool
}

// Merged reports whether the cell is merged away: covered by another
// cell's span (hMerge or vMerge), so its content is not shown.
func (c TableCell) Merged() bool { return c.HMerge || c.VMerge }

// ErrTableGrid is wrapped by Table.CellsErr: the table's grid is
// inconsistent.
var ErrTableGrid = errors.New("table grid is inconsistent")

// tableURI is the a:graphicData uri suffix of a table.
const tableURI = "/table"

// TableElem returns the a:tbl of a graphic frame whose a:graphicData
// names a table, and whether the frame is a table at all (its uri ends in
// /table). A table frame without an a:tbl returns (nil, true).
func TableElem(frame *tree.Node) (*tree.Node, bool) {
	gd := Path(frame, DML, "graphic", "graphicData")
	if gd == nil {
		return nil, false
	}
	if uri, _ := gd.Attr("uri"); !strings.HasSuffix(uri, tableURI) {
		return nil, false
	}
	return Child(gd, DML, "tbl"), true
}

// ReadTable reads the grid of tbl, an a:tbl element. It walks the rows
// and cells once and never fails: what cannot be read is left out with
// its reason (Table's fields).
func ReadTable(tbl *tree.Node) Table {
	var t Table
	grid := Child(tbl, DML, "tblGrid")
	ncols := 0
	if grid == nil {
		t.ColsErr = errors.New("no a:tblGrid")
	} else {
		for c := range grid.ElementsSeq() {
			if !Is(c, DML, "gridCol") {
				continue
			}
			ncols++
			w, err := AttrEMU(c, "w")
			if err != nil && t.ColsErr == nil {
				t.ColsErr = err
			}
			t.Cols = append(t.Cols, w)
		}
	}
	if t.ColsErr != nil {
		t.Cols = nil
	}
	var rows []*tree.Node
	for r := range tbl.ElementsSeq() {
		if Is(r, DML, "tr") {
			rows = append(rows, r)
			h, err := AttrEMU(r, "h")
			if err != nil && t.RowsErr == nil {
				t.RowsErr = err
			}
			t.Rows = append(t.Rows, h)
		}
	}
	if t.RowsErr != nil {
		t.Rows = nil
	}
	if grid == nil {
		t.CellsErr = fmt.Errorf("%w: no a:tblGrid", ErrTableGrid)
		return t
	}
	cells, err := readCells(rows, ncols)
	if err != nil {
		t.CellsErr = fmt.Errorf("%w: %w", ErrTableGrid, err)
		return t
	}
	t.Cells = cells
	return t
}

// readCells reads the a:tc of each row, checking that every row holds
// one per grid column and that every span stays in the grid.
func readCells(rows []*tree.Node, ncols int) ([][]TableCell, error) {
	out := make([][]TableCell, 0, len(rows))
	for ri, r := range rows {
		var tcs []*tree.Node
		for c := range r.ElementsSeq() {
			switch {
			case Is(c, DML, "extLst"):
			case !Is(c, DML, "tc"):
				return nil, fmt.Errorf("row %d holds <%s>, not a cell", ri+1, c.Name())
			default:
				tcs = append(tcs, c)
			}
		}
		if len(tcs) != ncols {
			return nil, fmt.Errorf("row %d has %d cells for %d grid columns", ri+1, len(tcs), ncols)
		}
		row := make([]TableCell, 0, ncols)
		for ci, c := range tcs {
			cell, err := readCell(c)
			if err != nil {
				return nil, fmt.Errorf("row %d cell %d: %w", ri+1, ci+1, err)
			}
			if ci+cell.GridSpan > ncols {
				return nil, fmt.Errorf("row %d cell %d: gridSpan %d reaches past the %d grid columns", ri+1, ci+1, cell.GridSpan, ncols)
			}
			if ri+cell.RowSpan > len(rows) {
				return nil, fmt.Errorf("row %d cell %d: rowSpan %d reaches past the %d rows", ri+1, ci+1, cell.RowSpan, len(rows))
			}
			row = append(row, cell)
		}
		out = append(out, row)
	}
	return out, nil
}

// readCell reads one a:tc's spans and merge flags.
func readCell(tc *tree.Node) (TableCell, error) {
	cell := TableCell{Elem: tc, Body: Child(tc, DML, "txBody")}
	for _, s := range []struct {
		name string
		dst  *int
	}{{"gridSpan", &cell.GridSpan}, {"rowSpan", &cell.RowSpan}} {
		v, err := AttrInt(tc, s.name)
		n, _, err := OrDefault(v, err, 1)
		if err != nil {
			return cell, err
		}
		if n < 1 {
			return cell, fmt.Errorf("%s %d is not positive", s.name, n)
		}
		*s.dst = int(min(n, 1<<30))
	}
	for _, m := range []struct {
		name string
		dst  *bool
	}{{"hMerge", &cell.HMerge}, {"vMerge", &cell.VMerge}} {
		v, err := AttrBool(tc, m.name)
		b, _, err := OrDefault(v, err, false)
		if err != nil {
			return cell, err
		}
		*m.dst = b
	}
	return cell, nil
}
