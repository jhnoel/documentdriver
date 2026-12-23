package render

import "math"

// maxDrawingSegments and maxDrawingWork bound what the patterns of one
// drawing cost together, whatever the number of its shapes: the path
// segments of its dashes, dots and hatch lines, and the edge tests that
// place them.
const (
	maxDrawingSegments = 2_000_000
	maxDrawingWork     = 500_000_000
)

// Budget counts what the patterns of one drawing have cost so far. The
// zero value is a drawing with none.
type Budget struct {
	segments int
	work     float64
}

// Spent reports whether the drawing has no room for another pattern. The
// pattern that reaches a bound is still drawn whole.
func (b *Budget) Spent() bool {
	return b.segments >= maxDrawingSegments || b.work >= maxDrawingWork
}

// Drew counts the segments of a pattern's path.
func (b *Budget) Drew(p Path) {
	b.segments += len(p)
}

// Filled counts the work of filling area with a pattern whose marks are
// spacing apart: every edge tested once for each grid cell of the area's
// box for dots, and once for each line for a hatch.
func (b *Budget) Filled(area []Poly, spacing float64, dots bool) {
	x0, y0, x1, y1 := math.Inf(1), math.Inf(1), math.Inf(-1), math.Inf(-1)
	edges := 0
	for _, pl := range area {
		edges += len(pl.Pts)
		for _, pt := range pl.Pts {
			x0, y0 = math.Min(x0, pt.X), math.Min(y0, pt.Y)
			x1, y1 = math.Max(x1, pt.X), math.Max(y1, pt.Y)
		}
	}
	w, h := (x1-x0)/spacing+1, (y1-y0)/spacing+1
	work := (w + h) * float64(edges)
	if dots {
		work = w * h * float64(edges)
	}
	if work > 0 {
		b.work += math.Min(work, maxHatchWork)
	}
}
