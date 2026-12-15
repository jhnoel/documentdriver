// Package units holds the numeric literal of a ShapeSheet formula and
// its unit table: where a number's digits end and how a unit converts
// to internal units. The formula lexer and evaluator use it, and so
// can packages the formula package's own tests import (inherit, for a
// THEMEVAL default), which could not import formula itself.
package units

import (
	"math"
	"strconv"

	"github.com/jhnoel/documentdriver/internal/ascii"
)

// CoreEnd returns the end of the numeric part of the number at s[i:]:
// digits, an optional fraction and an optional exponent. The exponent
// is taken only when an e or E is followed by an optional sign and a
// digit, so 1E-4 is one number and a trailing E is a unit.
func CoreEnd(s string, i int) int {
	j := i
	for j < len(s) && ascii.IsDigit(rune(s[j])) {
		j++
	}
	if j < len(s) && s[j] == '.' {
		j++
		for j < len(s) && ascii.IsDigit(rune(s[j])) {
			j++
		}
	}
	if j < len(s) && (s[j] == 'e' || s[j] == 'E') {
		k := j + 1
		if k < len(s) && (s[k] == '+' || s[k] == '-') {
			k++
		}
		if k < len(s) && ascii.IsDigit(rune(s[k])) {
			for k < len(s) && ascii.IsDigit(rune(s[k])) {
				k++
			}
			j = k
		}
	}
	return j
}

// Split parses s, the whole text of one number literal with an
// optional unit (0.24PT, 25.4MM, 1E-4), into its value and its unit
// as written. ok is false when s is not one such literal (a sign, a
// space or anything after the unit's letters included) or its value
// is not finite.
func Split(s string) (v float64, unit string, ok bool) {
	if s == "" || !(ascii.IsDigit(rune(s[0])) || s[0] == '.' && len(s) > 1 && ascii.IsDigit(rune(s[1]))) {
		return 0, "", false
	}
	end := CoreEnd(s, 0)
	u := end
	for u < len(s) && ascii.IsAlpha(rune(s[u])) {
		u++
	}
	if u != len(s) {
		return 0, "", false
	}
	v, err := strconv.ParseFloat(s[:end], 64)
	if err != nil || math.IsNaN(v) || math.IsInf(v, 0) {
		return 0, "", false
	}
	return v, s[end:], true
}

// Convert converts v in the given unit to internal units (inches for
// a length, radians for an angle): the closed list of decision (c)
// (IN, FT, MM, CM, M, PT, DEG, RAD, and none) plus the implicit units
// DL, DP, DT (drawing, page and text lengths, already in internal
// inches) and DA (angle, already in internal radians). Division by
// the exact per-inch count keeps 25.4MM exactly 1.
func Convert(v float64, unit string) (float64, bool) {
	switch {
	case unit == "" || ascii.EqualFold(unit, "IN") ||
		ascii.EqualFold(unit, "DL") || ascii.EqualFold(unit, "DP") ||
		ascii.EqualFold(unit, "DT") || ascii.EqualFold(unit, "RAD") ||
		ascii.EqualFold(unit, "DA"):
		return v, true
	case ascii.EqualFold(unit, "FT"):
		return v * 12, true
	case ascii.EqualFold(unit, "MM"):
		return v / 25.4, true
	case ascii.EqualFold(unit, "CM"):
		return v / 2.54, true
	case ascii.EqualFold(unit, "M"):
		return v / 0.0254, true
	case ascii.EqualFold(unit, "PT"):
		return v / 72, true
	case ascii.EqualFold(unit, "DEG"):
		return v * math.Pi / 180, true
	}
	return 0, false
}
