package model

import (
	"strconv"

	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/pptx/derive"
)

// table reads a table frame's grid through derive.ReadTable, the read
// half the cell writes share: column widths, row heights and each cell's
// text body in the text grammar (the reader shapes use), with its spans
// and merge flags. A part that cannot be read is left out with a note;
// a table without an a:tbl shows no grid at all.
func (r *reader) table(o *Object, frame *tree.Node) {
	tbl, _ := derive.TableElem(frame)
	if tbl == nil {
		o.omit("cells", "table frame has no a:tbl")
		return
	}
	g := derive.ReadTable(tbl)
	t := &Table{}
	o.Table = t
	if g.ColsErr != nil {
		o.omit("cols", g.ColsErr.Error())
	} else {
		t.Cols = emus(g.Cols)
	}
	if g.RowsErr != nil {
		o.omit("rows", g.RowsErr.Error())
	} else {
		t.Rows = emus(g.Rows)
	}
	if g.CellsErr != nil {
		o.omit("cells", g.CellsErr.Error())
		return
	}
	t.Cells = make([][]Cell, len(g.Cells))
	for i, row := range g.Cells {
		t.Cells[i] = make([]Cell, len(row))
		for k, c := range row {
			if c.Merged() {
				t.Cells[i][k] = Cell{Merged: true}
				continue
			}
			cell := Cell{ColSpan: c.GridSpan, RowSpan: c.RowSpan}
			if c.Body != nil {
				cell.HTML, _ = r.html(o, c.Body, r.s.Name+"/"+o.ID+"/row:"+strconv.Itoa(i+1)+"/cell:"+strconv.Itoa(k+1))
				cell.HasText = true
			}
			t.Cells[i][k] = cell
		}
	}
}

// emus converts stored EMU values to the model's floats.
func emus(v []derive.EMU) []float64 {
	out := make([]float64, len(v))
	for i, x := range v {
		out[i] = float64(x)
	}
	return out
}
