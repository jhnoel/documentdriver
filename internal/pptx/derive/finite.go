package derive

import (
	"errors"
	"math"
)

// ErrNotFinite is returned when a transform, under its groups, is not made
// of finite numbers, so it has no box to show.
var ErrNotFinite = errors.New("transform is not finite")

// finite reports whether every value is a number other than an infinity.
// Values are derived from what a document stores, so a sum or product can
// overflow.
func finite(vs ...float64) bool {
	for _, v := range vs {
		if math.IsInf(v, 0) || math.IsNaN(v) {
			return false
		}
	}
	return true
}

// finiteBox reports whether a placed object's map and box are finite.
func finiteBox(m Affine, b Xfrm) bool {
	return finite(m.A, m.B, m.C, m.D, m.E, m.F, b.X, b.Y, b.W, b.H, b.Rot)
}
