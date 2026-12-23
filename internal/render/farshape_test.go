package render

import (
	"bytes"
	"math"
	"testing"

	"github.com/jhnoel/documentdriver/internal/geom"
)

// TestRasteriseFarShapes checks that shapes at no place, or beyond every
// picture in x, y or both, fail nothing, and that those wholly beyond it
// draw nothing.
func TestRasteriseFarShapes(t *testing.T) {
	draw := func(p Path) []uint8 {
		img, _, err := Rasterise(&Scene{W: 10, H: 10, Background: "#FFFFFF", Groups: []Group{{Items: []Item{
			{Kind: FillItem, Path: p}, {Kind: StrokeItem, Path: p, Width: 1},
		}}}}, 1)
		if err != nil {
			t.Fatal(err)
		}
		return img.Pix
	}
	blank := draw(nil)
	for _, v := range []float64{1e19, -1e19, 1e300, math.Inf(1), math.Inf(-1), math.NaN()} {
		draw(Polygon(geom.Pt{X: v, Y: 1}, geom.Pt{X: 5, Y: v}, geom.Pt{X: v, Y: v}, geom.Pt{X: 1, Y: 5}))
		for _, p := range []Path{
			Polygon(geom.Pt{X: v, Y: 1}, geom.Pt{X: 1.5 * v, Y: 1}, geom.Pt{X: v, Y: 5}),
			Polygon(geom.Pt{X: 1, Y: v}, geom.Pt{X: 1, Y: 1.5 * v}, geom.Pt{X: 5, Y: v}),
		} {
			if !bytes.Equal(draw(p), blank) {
				t.Errorf("a shape at %v draws", v)
			}
		}
	}
}
