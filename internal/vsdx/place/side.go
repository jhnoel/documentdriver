package place

import (
	"math"

	"github.com/jhnoel/documentdriver/internal/geom"
)

// sideTolerance is the slack, as a part of a box's width or height or as
// a part of a quarter turn, within which a point is on a border between
// two sides.
const sideTolerance = 1e-6

// Side returns which side of a shape's view box (Box) the view point pt
// (Site) is on, "top", "right", "bottom" or "left", and how far it is from
// the middle of that side. The sides are those of the box as it stands:
// top is the one that faces up once the box is flipped and rotated, and
// at 45 degrees the one that faces up and right. A point nearer the
// centre than any side, a corner, and a box without width or height give
// "".
func Side(box geom.Box, pt geom.Pt) (side string, off float64) {
	inv, ok := box.Matrix().Invert()
	if !ok || !(box.W > 0) || !(box.H > 0) {
		return "", 0
	}
	local := inv.Apply(pt)
	u, v := local.X/box.W-0.5, local.Y/box.H-0.5
	if box.FlipH {
		u = -u
	}
	if box.FlipV {
		v = -v
	}
	au, av := math.Abs(u), math.Abs(v)
	if !(math.Max(au, av) >= 0.25-sideTolerance) || !(math.Abs(au-av) > sideTolerance) {
		return "", 0
	}
	at := 0 // clockwise from the top
	switch {
	case av > au && v > 0:
		at = 2
	case au > av && u > 0:
		at = 1
	case au > av:
		at = 3
	}
	if av > au {
		off = math.Hypot(u*box.W, (av-0.5)*box.H)
	} else {
		off = math.Hypot((au-0.5)*box.W, v*box.H)
	}
	turns := math.Ceil((math.Mod(box.Rot, 360)-45)/90 - sideTolerance)
	return [4]string{"top", "right", "bottom", "left"}[(at+int(turns)+4)%4], off
}

// IsSide reports whether s is a name Side gives.
func IsSide(s string) bool {
	return s == "top" || s == "right" || s == "bottom" || s == "left"
}
