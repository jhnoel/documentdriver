package text

import (
	"errors"
	"fmt"
	"math"
	"strconv"
	"strings"

	"github.com/jhnoel/documentdriver/internal/pptx/derive"
	"github.com/jhnoel/documentdriver/internal/pptx/ops/edit"
)

// RangeError is a value read can show that a new write may not hold:
// one its schema type's range does not allow (a font size under 1pt, a
// bullet size under 25%, a negative left margin), one outside its
// schema type's values (an alignment, underline, strike or autonumber
// scheme the type does not list, a level past 9, a colour name the
// schema does not know, a hex colour of three digits) or one the
// grammar does not take new (an empty bullet character, a language tag
// with a space). A file may already store one (a defect of the input,
// docs/contract.md section 10), and read shows it as stored, so
// ParseEdit reads it and the build refuses it only where it would
// write it: where the paragraph or run it lands on does not already
// hold that value. Parse refuses it at once.
//
// object.set reports a field's value the same way: a value read shows
// that the plan's checks refuse is kept where the object already holds
// it, and refused with a RangeError naming the field where it would
// write it.
type RangeError struct {
	// Field is the plan field the value is in ("fill", "geom", "text");
	// "" for html.
	Field string
	// Para is the paragraph the value is in, from 1; 0 when not known.
	Para int
	// Msg names the property and value and gives the range.
	Msg string
}

// Error implements error.
func (e *RangeError) Error() string {
	if e.Para > 0 {
		return "paragraph " + strconv.Itoa(e.Para) + ": " + e.Msg
	}
	return e.Msg
}

// outOfRange returns a RangeError with the formatted message.
func outOfRange(format string, args ...any) error {
	return &RangeError{Msg: fmt.Sprintf(format, args...)}
}

// inPara returns the RangeError err holds, placed in paragraph i (from
// 0), or err itself when it holds none.
func inPara(err error, i int) error {
	var re *RangeError
	if errors.As(err, &re) {
		re.Para = i + 1
		return re
	}
	return err
}

// isRange reports whether err is or wraps a RangeError.
func isRange(err error) bool {
	var re *RangeError
	return errors.As(err, &re)
}

// writeCheck checks a value the build writes where the text held
// another: a RangeError from the value's check (err, with prefix, the
// property and separator, before it) is refused, as Parse would refuse
// it; nil for nil.
func writeCheck(prefix string, err error) error {
	if err == nil {
		return nil
	}
	return &RangeError{Msg: fmt.Sprintf("%s%v: a value outside what its type allows is kept only where the text already holds it", prefix, err)}
}

// lengthPt reads "Npt" (negative when neg) and returns its canonical
// form and EMU value, checked against attribute attr of ctype. A value
// in points that the attribute's range (or sign) does not allow comes
// back with its canonical form and a RangeError.
func lengthPt(v string, neg bool, ctype, attr string) (string, int64, error) {
	m := reLen.FindStringSubmatch(v)
	if m == nil {
		return "", 0, fmt.Errorf("%s: want points, such as 18pt", v)
	}
	x, _ := strconv.ParseFloat(m[1], 64)
	if math.Abs(x) > 1e9 {
		return "", 0, fmt.Errorf("%s: out of range", v)
	}
	emu := derive.RoundEMU(x * derive.EMUPerPoint)
	canon := derive.FormatNum(float64(emu)/derive.EMUPerPoint) + "pt"
	if !neg && strings.HasPrefix(v, "-") {
		return canon, int64(emu), outOfRange("%s: want 0pt or more, such as 18pt", v)
	}
	if err := edit.CheckAttr(ctype, attr, strconv.FormatInt(int64(emu), 10)); err != nil {
		return canon, int64(emu), outOfRange("%s: %v", v, err)
	}
	return canon, int64(emu), nil
}

// spacing reads a CT_TextSpacing value: "N%" (a:spcPct, 1000ths of a
// percent, a:ST_TextSpacingPercentOrPercentString) or "Npt" (a:spcPts,
// 100ths of a point, a:ST_TextSpacingPoint). A value the type's range
// does not allow comes back with its canonical form and a RangeError.
func spacing(v string) (string, error) {
	if m := rePct.FindStringSubmatch(v); m != nil {
		x, ok := undecimal(m[1], 3)
		if !ok {
			return "", fmt.Errorf("%s: at most three decimals", v)
		}
		canon := decimal(x, 3) + "%"
		if err := edit.CheckAttr("a:CT_TextSpacingPercent", "val", strconv.FormatInt(x, 10)); err != nil {
			return canon, outOfRange("%s: %v", v, err)
		}
		return canon, nil
	}
	if m := reLen.FindStringSubmatch(v); m != nil {
		x, ok := undecimal(m[1], 2)
		if !ok {
			return "", fmt.Errorf("%s: at most two decimals", v)
		}
		canon := decimal(x, 2) + "pt"
		if err := edit.CheckAttr("a:CT_TextSpacingPoint", "val", strconv.FormatInt(x, 10)); err != nil {
			return canon, outOfRange("%s: %v", v, err)
		}
		return canon, nil
	}
	return "", fmt.Errorf("%s: want a percentage of a line (150%%) or points (12pt)", v)
}

// bulletSize reads a data-bu-size other than text: "N%" in 1000ths of a
// percent as PowerPoint writes them and read shows them (46.985%),
// between the whole percentages a:ST_TextBulletSizePercent allows (25%
// to 400%), or "Npt" in 100ths of a point (a:ST_TextFontSize). A size
// outside those comes back with its canonical form and a RangeError.
func bulletSize(v string) (string, error) {
	switch {
	case rePct.MatchString(v):
		x, ok := undecimal(strings.TrimSuffix(v, "%"), 3)
		if !ok {
			return "", errors.New("want 25% to 400% (to 1000ths of a percent), points (12pt) or text")
		}
		canon := decimal(x, 3) + "%"
		if !bulletPercent(x) {
			return canon, outOfRange("want 25%% to 400%% (to 1000ths of a percent), points (12pt) or text")
		}
		return canon, nil
	case reLen.MatchString(v):
		x, ok := undecimal(strings.TrimSuffix(v, "pt"), 2)
		if !ok {
			return "", errors.New("want 1pt to 4000pt (a:ST_TextFontSize)")
		}
		canon := decimal(x, 2) + "pt"
		if edit.CheckAttr("a:CT_TextBulletSizePoint", "val", strconv.FormatInt(x, 10)) != nil {
			return canon, outOfRange("want 1pt to 4000pt (a:ST_TextFontSize)")
		}
		return canon, nil
	}
	return "", errors.New("want a percentage of the text (75%), points (12pt) or text")
}

// bulletPercent reports whether x 1000ths of a percent is a bullet size
// a:ST_TextBulletSizePercent bounds: the whole percentages below and
// above it are both values of the type.
func bulletPercent(x int64) bool {
	lo, hi := x/1000, (x+999)/1000
	return x >= 0 && edit.CheckValue("a:ST_TextBulletSizePercent", strconv.FormatInt(lo, 10)+"%") == nil &&
		edit.CheckValue("a:ST_TextBulletSizePercent", strconv.FormatInt(hi, 10)+"%") == nil
}

// startAt checks an autonumber start (a:ST_TextBulletStartAtNum): any
// value the type does not allow, a whole number outside its range or
// another string a file stores there, is a RangeError.
func startAt(s string) error { return schemaValue("", "a:CT_TextAutonumberBullet", "startAt", s) }

// schemaValue checks v as attribute attr of ctype: a value the schema
// does not allow is a RangeError, its message prefix and the schema's
// reason.
func schemaValue(prefix, ctype, attr, v string) error {
	if err := edit.CheckAttr(ctype, attr, v); err != nil {
		return outOfRange("%s%v", prefix, err)
	}
	return nil
}

// level checks a paragraph level shown as data-level, lvl+1 (a:pPr@lvl,
// a:ST_TextIndentLevelType, 0 to 8): a level past 9 is a RangeError.
func level(l int) error {
	return schemaValue(fmt.Sprintf("data-level=\"%d\": want 1 to 9: ", l), "a:CT_TextParagraphProperties", "lvl", strconv.Itoa(l-1))
}

// checkLang checks a language tag (s:ST_Lang); "" is no language. A tag
// with a space, or one the schema does not allow, is a RangeError.
func checkLang(v string) error {
	if strings.ContainsAny(v, " \t\r\n") {
		return outOfRange("%q: a language tag has no spaces", v)
	}
	return schemaValue("", "a:CT_TextCharacterProperties", "lang", v)
}

// colorCheck checks a colour as written against the schema: a name,
// component or modifier it does not allow, or an sRGB value that is
// not six hex digits, is a RangeError.
func colorCheck(c derive.Color) error {
	if c.Kind == "srgb" && !reHex.MatchString("#"+c.Val) {
		return outOfRange("%q: want six hex digits", c.Val)
	}
	if err := edit.CheckSlideColor(c); err != nil {
		return outOfRange("%v", err)
	}
	return nil
}

// tabStops reads a data-tabs value: stops in points, each optionally
// with :l, :ctr, :r or :dec, space separated. It returns the canonical
// form; a negative position or an alignment the schema does not allow
// comes back with that form and a RangeError (a:ST_Coordinate32 holds
// every position a file can store, so one out of its range is never
// read's and is refused as any other malformed stop).
func tabStops(v string) (string, error) {
	var stops []string
	var kept error
	for _, s := range strings.Fields(v) {
		m := reTabStop.FindStringSubmatch(s)
		if m == nil {
			return "", fmt.Errorf("data-tabs stop %q: want a position in points, optionally :l, :ctr, :r or :dec", s)
		}
		pos, _, err := lengthPt(m[1], false, "a:CT_TextTabStop", "pos")
		switch {
		case pos == "":
			return "", fmt.Errorf("data-tabs: %w", err)
		case err != nil && kept == nil:
			kept = wrap("data-tabs: ", err)
		}
		if m[2] != "" {
			if err := schemaValue(fmt.Sprintf("data-tabs stop %q: ", s), "a:CT_TextTabStop", "algn", m[3]); err != nil && kept == nil {
				kept = err
			}
			pos += m[2]
		}
		stops = append(stops, pos)
	}
	if len(stops) == 0 {
		return "", errors.New("empty data-tabs; leave it out for no tab stops")
	}
	return strings.Join(stops, " "), kept
}

// fontSize reads a font-size in points and returns it as the run
// format holds it (points, no unit). A size a:ST_TextFontSize does not
// allow (a negative one included) comes back with that form and a
// RangeError.
func fontSize(v string) (string, error) {
	if reLen.FindStringSubmatch(v) == nil {
		return "", fmt.Errorf("%s: want points, such as 18pt", v)
	}
	x, _ := strconv.ParseFloat(strings.TrimSuffix(v, "pt"), 64)
	sz := math.Round(x * 100)
	if math.Abs(sz) > math.MaxInt32 {
		return "", fmt.Errorf("%s: out of range (1pt to 4000pt, a:ST_TextFontSize)", v)
	}
	s := derive.FormatNum(sz / 100)
	if edit.CheckAttr("a:CT_TextCharacterProperties", "sz", strconv.FormatInt(int64(sz), 10)) != nil {
		return s, outOfRange("%s: out of range (1pt to 4000pt, a:ST_TextFontSize)", v)
	}
	return s, nil
}

// baseline reads a vertical-align, the baseline shift as a percentage
// of the font size to 1000ths. A shift a:ST_Percentage does not allow
// comes back with its canonical form and a RangeError.
func baseline(v string) (string, error) {
	const want = "want the baseline shift as a percentage of the font size (30%%, -25%%), at most three decimals"
	m := rePct.FindStringSubmatch(v)
	if m == nil {
		return "", fmt.Errorf("%s: "+want, v)
	}
	x, ok := undecimal(m[1], 3)
	if !ok {
		return "", fmt.Errorf("%s: "+want, v)
	}
	canon := decimal(x, 3) + "%"
	if edit.CheckAttr("a:CT_TextCharacterProperties", "baseline", strconv.FormatInt(x, 10)) != nil {
		return canon, outOfRange("%s: "+want, v)
	}
	return canon, nil
}

// letterSpacing reads a letter-spacing in points to 100ths. A spacing
// a:ST_TextPoint does not allow (beyond 4000pt either way) comes back
// with its canonical form and a RangeError.
func letterSpacing(v string) (string, error) {
	const want = "want points from -4000pt to 4000pt, at most two decimals"
	m := reLen.FindStringSubmatch(v)
	if m == nil {
		return "", fmt.Errorf("%s: "+want, v)
	}
	x, ok := undecimal(m[1], 2)
	if !ok {
		return "", fmt.Errorf("%s: "+want, v)
	}
	canon := decimal(x, 2) + "pt"
	if edit.CheckAttr("a:CT_TextCharacterProperties", "spc", strconv.FormatInt(x, 10)) != nil {
		return canon, outOfRange("%s: "+want, v)
	}
	return canon, nil
}

// wrap returns err with prefix before its message, keeping it in the
// chain; nil for nil.
func wrap(prefix string, err error) error {
	if err == nil {
		return nil
	}
	return fmt.Errorf("%s%w", prefix, err)
}
