package model

import (
	"math"
	"strconv"
	"strings"

	"github.com/jhnoel/documentdriver/internal/ascii"
)

// twipsPerUnit are the twips in one of each universal measure unit
// (ECMA-376 s:ST_UniversalMeasure): mm, cm, in, pt, pc and pi.
var twipsPerUnit = map[string]float64{
	"mm": 1440 / 25.4, "cm": 1440 / 2.54, "in": 1440, "pt": 20, "pc": 240, "pi": 240,
}

// TwipsMeasure parses a w:ST_TwipsMeasure or w:ST_SignedTwipsMeasure
// value: an integer number of twips, or a universal measure (a decimal
// number and one of mm, cm, in, pt, pc, pi) rounded to the nearest twip,
// as Word reads it. It reports false for anything else and for a value
// outside int64.
func TwipsMeasure(s string) (int64, bool) {
	if v, ok := ParseI64(s); ok {
		return v, true
	}
	if len(s) < 3 {
		return 0, false
	}
	per, ok := twipsPerUnit[s[len(s)-2:]]
	if !ok {
		return 0, false
	}
	num := s[:len(s)-2]
	digits := strings.TrimPrefix(num, "-")
	whole, frac, dotted := strings.Cut(digits, ".")
	if !ascii.Digits(whole) || dotted && !ascii.Digits(frac) {
		return 0, false
	}
	f, err := strconv.ParseFloat(num, 64)
	if err != nil {
		return 0, false
	}
	t := math.Round(f * per)
	if math.Abs(t) >= math.MaxInt64 {
		return 0, false
	}
	return int64(t), true
}
