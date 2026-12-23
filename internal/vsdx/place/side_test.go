package place

import (
	"math"
	"testing"

	"github.com/jhnoel/documentdriver/internal/geom"
)

// TestSide checks that the middle of each edge of a box is on the side it
// faces, whatever the box's rotation and flips, and which points are on
// no side.
func TestSide(t *testing.T) {
	names := [4]string{"top", "right", "bottom", "left"}
	for _, flips := range [][2]bool{{false, false}, {true, false}, {false, true}, {true, true}} {
		for _, rot := range []float64{0, 10, 44, 45, 46, 90, 134, 135, 136, 180, 225, 269, 270, 315, 316, 350, 360} {
			box := geom.Box{X: 100, Y: 50, W: 80, H: 30, Rot: rot, FlipH: flips[0], FlipV: flips[1]}
			seen := map[string]bool{}
			for _, mid := range []geom.Pt{{X: 40, Y: 0}, {X: 80, Y: 15}, {X: 40, Y: 30}, {X: 0, Y: 15}} {
				at := box.Matrix().Apply(mid)
				// The bearing of the edge from the centre, clockwise from up.
				bearing := math.Atan2(at.X-140, 65-at.Y) * 180 / math.Pi
				want := names[int(math.Ceil((bearing-45)/90-1e-6)+4)%4]
				side, off := Side(box, at)
				got := side.String()
				if got != want || off > 1e-9 {
					t.Errorf("rot %v flips %v: %v is on %q, %v from its middle; want %q, 0", rot, flips, mid, got, off, want)
				}
				seen[got] = true
			}
			if len(seen) != 4 {
				t.Errorf("rot %v flips %v: sides %v", rot, flips, seen)
			}
		}
	}
	box := geom.Box{W: 80, H: 40}
	for _, tc := range []struct {
		x, y float64
		want string
		off  float64
	}{
		{40, 20, "", 0}, {45, 20, "", 0}, {0, 0, "", 0}, {80, 40, "", 0},
		{60, 20, "right", 20}, {10, 0, "top", 30}, {40, 45, "bottom", 5}, {-10, 20, "left", 10},
	} {
		if got, off := Side(box, geom.Pt{X: tc.x, Y: tc.y}); got.String() != tc.want || math.Abs(off-tc.off) > 1e-9 {
			t.Errorf("(%v, %v) is on %q, %v; want %q, %v", tc.x, tc.y, got, off, tc.want, tc.off)
		}
	}
	for _, box := range []geom.Box{{W: 80}, {H: 40}, {}, {W: math.NaN(), H: 1}, {W: math.Inf(1), H: 1}} {
		if got, _ := Side(box, geom.Pt{X: 1, Y: 1}); got != NoSide {
			t.Errorf("%v: a point is on %q", box, got)
		}
	}
}
