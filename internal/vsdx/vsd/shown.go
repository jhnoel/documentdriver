package vsd

import "github.com/jhnoel/documentdriver/internal/geom"

// FormatShown formats v, a length already in the view's units, the
// way read prints a length in those units: inches (in) at full
// precision (FormatInches), points to two decimals (geom.FormatNum).
func FormatShown(v float64, in bool) string {
	if in {
		return FormatInches(v)
	}
	return geom.FormatNum(v)
}

// ShowPoints formats pts, a length in view points, as read shows it
// in the selected units: geom.FormatNum points, or (in) the inches
// pts / PointsPerInch at full precision. It is the one formatter of
// read's lengths and of the writes' identity check (SameShown).
func ShowPoints(pts float64, in bool) string {
	if in {
		return FormatShown(pts/PointsPerInch, true)
	}
	return FormatShown(pts, false)
}

// ShowInches formats inches, a stored length in inches (a page's
// PageWidth or PageHeight), as read shows it in the selected units:
// the inches at full precision (in), or geom.FormatNum of the points
// inches * PointsPerInch.
func ShowInches(inches float64, in bool) string {
	if in {
		return FormatShown(inches, true)
	}
	return FormatShown(inches*PointsPerInch, false)
}

// SameShown reports whether v, a plan length in the plan's units
// (inches when in, else points), is the value read shows as shown
// (ShowPoints or ShowInches in the same units): the contract's
// identity rule, compared in read's form, so read's own value sent
// back writes nothing and any other value is written.
func SameShown(v float64, in bool, shown string) bool {
	return FormatShown(v, in) == shown
}
