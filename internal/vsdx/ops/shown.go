package ops

import "github.com/jhnoel/documentdriver/internal/vsdx/vsd"

// shownLength reports whether v, a plan length in the plan's units
// (scale points each: 1 for pt, vsd.PointsPerInch for in), is cur, a
// view length in points, as read shows it in those units
// (vsd.SameShown over vsd.ShowPoints): the identity check of every
// length an operation compares before it writes, so read's value
// sent back writes nothing and any other value is written.
func shownLength(v, scale, cur float64) bool {
	in := scale != 1
	return vsd.SameShown(v, in, vsd.ShowPoints(cur, in))
}
