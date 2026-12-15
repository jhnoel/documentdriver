package html

import (
	"math"
	"strconv"
	"strings"

	"github.com/jhnoel/documentdriver/internal/ascii"
)

// IndentCharsAttr is the paragraph attribute that holds character-unit
// indents: "left:2;first-line:-1.5", read's form of w:ind's w:leftChars
// (w:startChars), w:rightChars (w:endChars), w:firstLineChars and
// w:hangingChars (a negative first-line), each the stored hundredths of
// a character divided by 100.
const IndentCharsAttr = "data-indent-chars"

// IndentChars is a paragraph's character-unit indents (IndentCharsAttr),
// each in hundredths of a character: the start margin, the end margin
// and the first line (negative for a hanging indent).
type IndentChars struct {
	Left, Right, FirstLine Opt[int64]
}

// AttrError is a refusal of an attribute's value, named by the
// attribute: an operation reports it at its html field's @attribute
// (contract §2: ops[n].html@data-indent-chars).
type AttrError struct {
	Attr, Msg string
}

// Error returns the message.
func (e *AttrError) Error() string { return e.Attr + ": " + e.Msg }

// indentCharsErr is a refusal of a data-indent-chars value.
func indentCharsErr(msg string) error { return &AttrError{Attr: IndentCharsAttr, Msg: msg} }

// indentCharsCSS names, for each data-indent-chars key, the paragraph
// CSS property that states the same indent as a length.
var indentCharsCSS = map[string]string{"left": "margin-left", "right": "margin-right", "first-line": "text-indent"}

// ParseIndentChars parses a data-indent-chars value: one or more
// "key:number" separated by ";" (a trailing ";" and spaces around each
// part allowed), the keys left, right and first-line each at most once,
// the number a decimal of at most two fraction digits (hundredths of a
// character, w:leftChars's unit) within the 32-bit range Word stores.
func ParseIndentChars(s string) (IndentChars, error) {
	var out IndentChars
	parts := strings.Split(s, ";")
	if len(parts) > 1 && strings.TrimSpace(parts[len(parts)-1]) == "" {
		parts = parts[:len(parts)-1]
	}
	for _, part := range parts {
		key, num, ok := strings.Cut(part, ":")
		key, num = strings.TrimSpace(key), strings.TrimSpace(num)
		if !ok || key == "" {
			return IndentChars{}, indentCharsErr("is key:number pairs separated by ; (left:2;first-line:-1.5)")
		}
		var slot *Opt[int64]
		switch key {
		case "left":
			slot = &out.Left
		case "right":
			slot = &out.Right
		case "first-line":
			slot = &out.FirstLine
		default:
			return IndentChars{}, indentCharsErr("unknown key " + strconv.Quote(key) + "; the keys are left, right and first-line")
		}
		if slot.OK {
			return IndentChars{}, indentCharsErr("key " + key + " is given twice")
		}
		v, ok := parseHundredths(num)
		if !ok {
			return IndentChars{}, indentCharsErr(key + ": " + strconv.Quote(num) + " is not a number of characters in hundredths (2, 1.5, -0.25)")
		}
		*slot = Some(v)
	}
	return out, nil
}

// parseHundredths parses -?[0-9]+(\.[0-9]{1,2})? as hundredths, false
// for anything else or a value outside the 32-bit range.
func parseHundredths(s string) (int64, bool) {
	digits, neg := strings.CutPrefix(s, "-")
	whole, frac, dotted := strings.Cut(digits, ".")
	if !ascii.Digits(whole) || dotted && (!ascii.Digits(frac) || len(frac) > 2) || len(whole) > 10 {
		return 0, false
	}
	w, err := strconv.ParseInt(whole, 10, 64)
	if err != nil {
		return 0, false
	}
	for len(frac) < 2 {
		frac += "0"
	}
	f, err := strconv.ParseInt(frac, 10, 64)
	if err != nil {
		return 0, false
	}
	v := w*100 + f
	if neg {
		v = -v
	}
	if v > math.MaxInt32 || v < math.MinInt32 {
		return 0, false
	}
	return v, true
}

// checkIndentChars checks a paragraph's data-indent-chars value s
// against its inline style css (checked by ParagraphProperties; ""
// for none): the value parses, and no indent is given both ways, in
// characters and as a length.
func checkIndentChars(s, css string) error {
	ic, err := ParseIndentChars(s)
	if err != nil {
		return err
	}
	decls, err := Declarations(css)
	if err != nil {
		return err
	}
	for _, k := range []struct {
		key string
		set bool
	}{{"left", ic.Left.OK}, {"right", ic.Right.OK}, {"first-line", ic.FirstLine.OK}} {
		if !k.set {
			continue
		}
		for _, d := range decls {
			if d.Name == indentCharsCSS[k.key] {
				return indentCharsErr(k.key + " is given both in characters and as " + d.Name + "; give each indent one way")
			}
		}
	}
	return nil
}

// indentCharsInto adds to the w:ind attributes indent (by name) those
// of ic, each named as side names it (model.Side: w:startChars in a
// Strict part): a first line of zero or more is w:firstLineChars, a
// negative one w:hangingChars of its magnitude.
func indentCharsInto(indent map[string]int64, ic IndentChars, side func(string) string) {
	if ic.Left.OK {
		indent[side("leftChars")] = ic.Left.V
	}
	if ic.Right.OK {
		indent[side("rightChars")] = ic.Right.V
	}
	if ic.FirstLine.OK {
		if ic.FirstLine.V < 0 {
			indent["hangingChars"] = -ic.FirstLine.V
		} else {
			indent["firstLineChars"] = ic.FirstLine.V
		}
	}
}
