package view

import (
	"strconv"
	"strings"

	"github.com/jhnoel/documentdriver/internal/pptx/derive"
	"github.com/jhnoel/documentdriver/internal/pptx/model"
)

// nums shows lengths in the selected units, separated by spaces.
func (w *svgw) nums(v []float64) string {
	out := make([]string, len(v))
	for i, x := range v {
		out[i] = w.o.num(x)
	}
	return strings.Join(out, " ")
}

// edges returns the len(sizes)+1 grid lines of consecutive sizes from
// start.
func edges(start float64, sizes []float64) []float64 {
	out := make([]float64, 1, len(sizes)+1)
	out[0] = start
	for _, s := range sizes {
		start += s
		out = append(out, start)
	}
	return out
}

// tableCells draws a table's cells: a g per row, holding a foreignObject
// per grid column under the cell's address, with the JSON view's values:
// the cell's html as its content (nothing for a cell without a text
// body), data-column-span and data-row-span when above 1, and
// data-merged on a cell another cell's span covers. A cell is placed on
// the grid from the top left of the box b when the box and the grid's
// sizes are read; b is nil for none.
func (w *svgw) tableCells(ob *model.Object, b *derive.Xfrm) {
	t := ob.Table
	var xs, ys []float64
	if b != nil && t.Cols != nil && t.Rows != nil {
		xs, ys = edges(b.X, t.Cols), edges(b.Y, t.Rows)
	}
	for i, row := range t.Cells {
		at := w.o.addr(ob.ID) + "/row:" + strconv.Itoa(i+1)
		w.b.WriteString("    <g")
		w.attr("id", at)
		w.b.WriteString(">\n")
		for k, c := range row {
			w.b.WriteString("      <foreignObject")
			w.attr("id", at+"/cell:"+strconv.Itoa(k+1))
			if c.Merged {
				w.attr("data-merged", "1")
				w.b.WriteString("/>\n")
				continue
			}
			right, bottom := k+max(c.ColSpan, 1), i+max(c.RowSpan, 1)
			if right < len(xs) && bottom < len(ys) {
				w.attr("x", w.o.num(xs[k]))
				w.attr("y", w.o.num(ys[i]))
				w.attr("width", w.o.num(xs[right]-xs[k]))
				w.attr("height", w.o.num(ys[bottom]-ys[i]))
			}
			if c.ColSpan > 1 {
				w.attr("data-column-span", strconv.Itoa(c.ColSpan))
			}
			if c.RowSpan > 1 {
				w.attr("data-row-span", strconv.Itoa(c.RowSpan))
			}
			w.b.WriteString(">")
			if c.HasText {
				w.b.WriteString(c.HTML)
			}
			w.b.WriteString("</foreignObject>\n")
		}
		w.b.WriteString("    </g>\n")
	}
}
