package view

import (
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/pptx/pptxtest"
)

// TestSVGTableCells reads a table with spans, merged-away cells, an empty
// cell and a cell without a text body: the SVG view draws every cell on
// the grid under its address, and carries what the JSON view does in
// every detail and unit.
func TestSVGTableCells(t *testing.T) {
	s := readSlide1(t, pptxtest.Deck(t, pptxtest.MergedTableSlide()))
	for _, o := range allOptions {
		j, err := JSON(s, o)
		if err != nil {
			t.Fatal(err)
		}
		v, err := SVG(s, o)
		if err != nil {
			t.Fatal(err)
		}
		fj, err := fromJSON(j)
		if err != nil {
			t.Fatal(err)
		}
		if cells := fj["slide1/s3"]["cells"]; !strings.Contains(cells, "Wide") {
			t.Fatalf("options %+v: the JSON view shows cells %q", o, cells)
		}
		fs, err := fromSVG(v)
		if err != nil {
			t.Fatal(err)
		}
		for _, d := range diff(fj, fs) {
			t.Errorf("options %+v: %s", o, d)
		}
	}
	v, err := SVG(s, Options{})
	if err != nil {
		t.Fatal(err)
	}
	table := s.Objects[1]
	x, y := table.Box.X, table.Box.Y
	w, h := table.Table.Cols, table.Table.Rows
	var o Options
	for _, want := range []string{
		`<foreignObject id="slide1/s3/row:1/cell:1" x="` + o.num(x) + `" y="` + o.num(y) + `" width="` + o.num(w[0]+w[1]) + `" height="` + o.num(h[0]) + `" data-column-span="2"><p`,
		`<foreignObject id="slide1/s3/row:1/cell:2" data-merged="1"/>`,
		`<foreignObject id="slide1/s3/row:2/cell:3" x="` + o.num(x+w[0]+w[1]) + `" y="` + o.num(y+h[0]) + `" width="` + o.num(w[2]) + `" height="` + o.num(h[1]+h[2]) + `" data-row-span="2"><p`,
		`<foreignObject id="slide1/s3/row:3/cell:2" x="` + o.num(x+w[0]) + `" y="` + o.num(y+h[0]+h[1]) + `" width="` + o.num(w[1]) + `" height="` + o.num(h[2]) + `"></foreignObject>`,
	} {
		if !strings.Contains(string(v), want) {
			t.Errorf("the SVG view lacks %s:\n%s", want, v)
		}
	}
}
