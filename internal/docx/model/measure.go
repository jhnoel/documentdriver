package model

import (
	"math"
	"strconv"
	"strings"

	"github.com/jhnoel/documentdriver/internal/ascii"
)

// Lengths and percentages read and written in WordprocessingML. The
// pinned Transitional wml.xsd types them with unions whose members are
// an integer count of a base unit and a universal measure
// (s:ST_UniversalMeasure: a decimal number and one of mm, cm, in, pt,
// pc, pi), or, for a table width, also a percentage:
//
//   - s:ST_TwipsMeasure, w:ST_SignedTwipsMeasure: twips or a measure;
//   - w:ST_HpsMeasure, w:ST_SignedHpsMeasure: half points or a measure;
//   - w:ST_MeasurementOrPercent (CT_TblWidth's w): fiftieths of a
//     percent, a percentage (s:ST_Percentage, "50%") or a measure, read
//     by the width's type.
//
// The attributes so typed were listed by script from the pinned schema
// (docs/design.md, "Measures"). Every reader of one goes through the
// parsers here and every writer through the formatters, so a value read
// shows is one an operation recognises as unchanged.

// twipsPerUnit are the twips in one of each universal measure unit
// (ECMA-376 s:ST_UniversalMeasure): mm, cm, in, pt, pc and pi.
var twipsPerUnit = map[string]float64{
	"mm": 1440 / 25.4, "cm": 1440 / 2.54, "in": 1440, "pt": 20, "pc": 240, "pi": 240,
}

// TwipsPerHalfPoint is the twips in one half point, the unit of
// w:ST_HpsMeasure's integer form.
const TwipsPerHalfPoint = 10

// TwipsMeasure parses a w:ST_TwipsMeasure or w:ST_SignedTwipsMeasure
// value: an integer number of twips, or a universal measure (a decimal
// number and one of mm, cm, in, pt, pc, pi) rounded to the nearest twip,
// as Word reads it. A number written with a zero fraction ("108.0", as
// LibreOffice writes some) is the integer. It reports false for anything
// else and for a value outside int64.
func TwipsMeasure(s string) (int64, bool) {
	return measure(s, 1)
}

// HpsMeasure parses a w:ST_HpsMeasure value (a font size) as the
// length it stores, in twips: an integer number of half points (ten
// twips each), or a universal measure read to the twip (TwipsMeasure),
// whether or not that is a whole number of half points ("11.3pt" is
// 226, a valid size read shows as stored). A negative value, or one in
// no form of the type, reports false. Whether a size is one a plan may
// newly write is HalfPoints's.
func HpsMeasure(s string) (int64, bool) {
	t, ok := measure(s, TwipsPerHalfPoint)
	if !ok || t < 0 {
		return 0, false
	}
	return t, true
}

// HalfPoints returns a font size of twips (HpsMeasure) as a whole number
// of half points, and false when it is not one: such a size is kept as
// stored, but never newly written (Word stores sizes in half points).
func HalfPoints(twips int64) (int64, bool) {
	if twips%TwipsPerHalfPoint != 0 {
		return 0, false
	}
	return twips / TwipsPerHalfPoint, true
}

// measure parses s as an integer count of units of base twips (with an
// optional sign, or a zero fraction) or as a universal measure rounded
// to the twip, and returns twips; false for anything else or a value
// outside int64.
func measure(s string, base int64) (int64, bool) {
	if v, ok := wholeNumber(s); ok {
		if v > math.MaxInt64/base || v < math.MinInt64/base {
			return 0, false
		}
		return v * base, true
	}
	if len(s) < 3 {
		return 0, false
	}
	per, ok := twipsPerUnit[s[len(s)-2:]]
	if !ok {
		return 0, false
	}
	f, ok := decimal(s[:len(s)-2])
	if !ok {
		return 0, false
	}
	t := math.Round(f * per)
	if math.Abs(t) >= math.MaxInt64 {
		return 0, false
	}
	return int64(t), true
}

// wholeNumber parses an integer (ParseI64), or one written as a
// decimal whose fraction is all zeros ("108.0").
func wholeNumber(s string) (int64, bool) {
	if v, ok := ParseI64(s); ok {
		return v, true
	}
	whole, frac, dotted := strings.Cut(s, ".")
	if !dotted || frac == "" || strings.Trim(frac, "0") != "" {
		return 0, false
	}
	return ParseI64(whole)
}

// decimal parses the number of a universal measure or a percentage: an
// optional minus sign, digits, and optionally a point and digits
// (the schema's -?[0-9]+(\.[0-9]+)?).
func decimal(num string) (float64, bool) {
	digits := strings.TrimPrefix(num, "-")
	whole, frac, dotted := strings.Cut(digits, ".")
	if !ascii.Digits(whole) || dotted && !ascii.Digits(frac) {
		return 0, false
	}
	f, err := strconv.ParseFloat(num, 64)
	if err != nil || math.IsInf(f, 0) {
		return 0, false
	}
	return f, true
}

// Width is a table, cell or margin width (CT_TblWidth) as read
// resolves it: its type (dxa, pct, auto or nil) and, for dxa, the
// length in twips, for pct the percentage.
type Width struct {
	Type    string
	Twips   int64
	Percent float64
}

// TableWidth parses a CT_TblWidth's w and type attributes (w:w and
// w:type; hasW false when there is no w:w). A dxa width is a twips
// measure (TwipsMeasure: twips or a universal measure); a pct width is
// fiftieths of a percent (an integer, Transitional's unqualified form)
// or a percentage ("50%"); an auto or nil width holds any of these, its
// length unused. A w that is not a form its type takes (a measure of a
// pct width, a percentage of a dxa one), a missing w, and a type that
// is none of these four, report false.
func TableWidth(w string, hasW bool, typ string) (Width, bool) {
	if !hasW {
		return Width{}, false
	}
	switch typ {
	case "dxa":
		t, ok := TwipsMeasure(w)
		return Width{Type: typ, Twips: t}, ok
	case "pct":
		p, ok := percentOrFiftieths(w)
		return Width{Type: typ, Percent: p}, ok
	case "auto", "nil":
		if _, ok := TwipsMeasure(w); ok {
			return Width{Type: typ}, true
		}
		_, ok := Percent(w)
		return Width{Type: typ}, ok
	}
	return Width{}, false
}

// percentOrFiftieths parses a pct width: an integer count of fiftieths
// of a percent (or one with a zero fraction) or a percentage, as a
// percentage.
func percentOrFiftieths(w string) (float64, bool) {
	if v, ok := wholeNumber(w); ok {
		return float64(v) / 50, true
	}
	return Percent(w)
}

// Percent parses an s:ST_Percentage ("50%", "-12.5%") as the number
// before the percent sign.
func Percent(s string) (float64, bool) {
	num, ok := strings.CutSuffix(s, "%")
	if !ok {
		return 0, false
	}
	return decimal(num)
}

// IsUniversalMeasure reports whether s is in a universal measure's form
// (a number and a unit), as opposed to an integer count.
func IsUniversalMeasure(s string) bool {
	if len(s) < 3 {
		return false
	}
	_, unit := twipsPerUnit[s[len(s)-2:]]
	return unit
}

// FormatTwips is the value to write for a length of v twips in an
// attribute that holds cur (has false when it holds none): cur itself
// when it already reads as v (a universal measure of v kept as stored),
// else v in cur's form when cur is a universal measure, else v in the
// form of the part's conformance class (strict: a universal measure in
// points, as Word's Strict files write lengths; else twips).
func FormatTwips(cur string, has, strict bool, v int64) string {
	if has {
		if t, ok := TwipsMeasure(cur); ok && t == v {
			return cur
		}
	}
	if has && IsUniversalMeasure(cur) || !has && strict {
		return PointsMeasure(v)
	}
	return strconv.FormatInt(v, 10)
}

// FormatHalfPoints is FormatTwips for a font size of v half points
// (w:ST_HpsMeasure): cur when it already reads as v, else v in points
// when cur is a universal measure or, with none, the part is Strict,
// else the count of half points.
func FormatHalfPoints(cur string, has, strict bool, v int64) string {
	if has {
		if t, ok := HpsMeasure(cur); ok && t == v*TwipsPerHalfPoint {
			return cur
		}
	}
	if has && IsUniversalMeasure(cur) || !has && strict {
		return PointsMeasure(v * TwipsPerHalfPoint)
	}
	return strconv.FormatInt(v, 10)
}

// FormatPercent is the w:w to write for a pct width of percent p, given
// the w it holds (cur; has false for none): cur when it already reads
// as p, else p as a percentage ("50%") when cur is one or, with none,
// the part is Strict, else fiftieths of a percent rounded to the
// nearest.
func FormatPercent(cur string, has, strict bool, p float64) string {
	if has {
		if q, ok := percentOrFiftieths(cur); ok && q == p {
			return cur
		}
	}
	_, isPct := Percent(cur)
	if has && isPct || !has && strict {
		return strconv.FormatFloat(p, 'f', -1, 64) + "%"
	}
	return strconv.FormatInt(int64(math.Round(p*50)), 10)
}

// PointsMeasure writes twips as a universal measure in points, as Word
// writes one: whole points bare ("36pt"), else two decimals ("5.40pt"),
// exact since a twip is a twentieth of a point.
func PointsMeasure(twips int64) string {
	sign := ""
	whole, rest := twips/20, twips%20
	if twips < 0 {
		sign, whole, rest = "-", -whole, -rest
	}
	if rest == 0 {
		return sign + strconv.FormatInt(whole, 10) + "pt"
	}
	frac := strconv.FormatInt(rest*5, 10)
	if len(frac) < 2 {
		frac = "0" + frac
	}
	return sign + strconv.FormatInt(whole, 10) + "." + frac + "pt"
}
