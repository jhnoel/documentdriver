package render

import (
	"testing"

	"github.com/jhnoel/documentdriver/internal/geom"
)

// TestBudget checks that a drawing's patterns are counted together: many
// areas, each within its own bounds, spend the drawing's budget by their
// segments and by the work of placing them.
func TestBudget(t *testing.T) {
	area := []Poly{{Closed: true, Pts: []geom.Pt{{}, {X: 1000}, {X: 1000, Y: 1000}, {Y: 1000}}}}
	var small, drawn, worked Budget
	small.Filled(area, 4, true)
	small.Drew(make(Path, 1000))
	if small.Spent() {
		t.Error("one small area spends the budget")
	}
	for range 20 {
		drawn.Drew(make(Path, 100_000))
		worked.Filled(area, 0.2, true)
	}
	if !drawn.Spent() || !worked.Spent() {
		t.Errorf("spent by segments %v, by work %v, want both", drawn.Spent(), worked.Spent())
	}
}

// TestHatchComb checks that an outline crossing every line many times is
// cut at a bound on the pieces, not only on the lines.
func TestHatchComb(t *testing.T) {
	comb := Poly{Closed: true, Pts: []geom.Pt{{Y: 2000}}}
	for i := range 500 {
		x := float64(i) * 4
		comb.Pts = append(comb.Pts, geom.Pt{X: x}, geom.Pt{X: x + 2}, geom.Pt{X: x + 2, Y: 1999}, geom.Pt{X: x + 4, Y: 1999})
	}
	comb.Pts = append(comb.Pts, geom.Pt{X: 2000, Y: 2000})
	p, cut := Hatch([]Poly{comb}, 0, 1)
	if !cut || len(p) < 2*maxHatchPieces || len(p) > 2*maxHatchPieces+2000 {
		t.Errorf("%d segments, cut %v", len(p), cut)
	}
}
