package place

import (
	"fmt"
	"math"

	"github.com/jhnoel/documentdriver/internal/geom"
)

// sideTolerance is the slack, as a part of a box's width or height or as
// a part of a quarter turn, within which a point is on a border between
// two sides.
const sideTolerance = 1e-6

// OnSide is a side of a box, clockwise from the top; NoSide is none.
type OnSide uint8

// NoSide is the OnSide of a point that is on no side.
const NoSide OnSide = 0

// String returns "top", "right", "bottom" or "left", and "" for NoSide.
func (s OnSide) String() string {
	switch s {
	case 1:
		return "top"
	case 2:
		return "right"
	case 3:
		return "bottom"
	case 4:
		return "left"
	}
	return ""
}

// MarshalText returns the name of the side, so that JSON shows it.
func (s OnSide) MarshalText() ([]byte, error) {
	return []byte(s.String()), nil
}

// UnmarshalText reads what MarshalText writes.
func (s *OnSide) UnmarshalText(text []byte) error {
	for side := range OnSide(5) {
		if side.String() == string(text) {
			*s = side
			return nil
		}
	}
	return fmt.Errorf("%q is no side", text)
}

// Side returns which side of a shape's view box (Box) the view point pt
// (Site) is on, and how far it is from the middle of that side. The sides are those of the box as it stands:
// top is the one that faces up once the box is flipped and rotated, and
// at 45 degrees the one that faces up and right. A point nearer the
// centre than any side, a corner, and a box without width or height give
// NoSide.
func Side(box geom.Box, pt geom.Pt) (side OnSide, off float64) {
	inv, ok := box.Matrix().Invert()
	if !ok || !(box.W > 0) || !(box.H > 0) {
		return NoSide, 0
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
		return NoSide, 0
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
	return [4]OnSide{1, 2, 3, 4}[(at+int(turns)+4)%4], off
}

// IsSide reports whether s is the name of a side.
func IsSide(s string) bool {
	return s == "top" || s == "right" || s == "bottom" || s == "left"
}
