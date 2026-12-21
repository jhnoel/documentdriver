package view

import (
	"math"
	"testing"

	"github.com/jhnoel/documentdriver/internal/geom"
	"github.com/jhnoel/documentdriver/internal/vsdx/model"
	"github.com/jhnoel/documentdriver/internal/vsdx/vsd"
)

// TestDotArrow checks the dot line end (arrow 10): it has its own
// outline (no triangle fallback), a circle centred on the line's end
// point whose diameter is 0.7 of the arrow width for the line weight
// (libvisio's marker 10: centred, scale 0.7), and the line is not
// shortened, so it reaches the circle's centre.
func TestDotArrow(t *testing.T) {
	const w = 1.0
	a := arrowOf(&model.LineEnd{Arrow: "dot"}, w)
	if a == nil || a.fallback {
		t.Fatalf("arrowOf(dot) = %+v, want an outline of its own", a)
	}
	win := w / vsd.PointsPerInch
	wantR := 0.7 * math.Max(0.1/(win*win+1)+2.54*win, 0.05) * vsd.PointsPerInch / 2
	for _, line := range [][]geom.Pt{
		{{X: 0, Y: 0}, {X: 100, Y: 0}},
		{{X: 5, Y: 5}, {X: 5, Y: 80}, {X: 60, Y: 20}},
	} {
		tip := line[len(line)-1]
		trimmed, _ := a.place(line, "#000000")
		if end := trimmed[len(trimmed)-1]; math.Hypot(end.X-tip.X, end.Y-tip.Y) > 1e-9 {
			t.Errorf("line to %v ends at %v, want the end point (the dot's centre)", tip, end)
		}
		out := a.outline(line)
		if len(out) < 16 {
			t.Fatalf("dot outline has %d points, want a circle", len(out))
		}
		for _, p := range out {
			if r := math.Hypot(p.X-tip.X, p.Y-tip.Y); math.Abs(r-wantR) > 1e-6 {
				t.Fatalf("outline point %v is %v from the end %v, want radius %v", p, r, tip, wantR)
			}
		}
	}
}
