package htmlx

import (
	"errors"
	"strconv"
	"strings"

	"github.com/jhnoel/documentdriver/internal/ascii"
)

// ErrQuotedName is returned by QuotedName for a value that is not one
// quoted CSS string.
var ErrQuotedName = errors.New("want one quoted name")

// QuotedName reads a CSS value that is exactly one quoted string, in
// single or double quotes, with backslash escapes ("\'" is a quote, a line
// break is as QuoteName writes it, and a backslash before anything else
// keeps the byte that follows): the form pptx and
// vsdx write font-family in ('Calibri', 'O\'Neil'). Anything before or
// after the closing quote is ErrQuotedName. It does not trim spaces.
func QuotedName(v string) (string, error) {
	if len(v) < 2 || (v[0] != '\'' && v[0] != '"') {
		return "", ErrQuotedName
	}
	q := v[0]
	var b strings.Builder
	for i := 1; i < len(v); i++ {
		c := v[i]
		switch {
		case c == '\\' && i+1 < len(v):
			if r, ok := lineBreak(v[i:]); ok {
				b.WriteByte(r)
				i += 2
				continue
			}
			i++
			b.WriteByte(v[i])
		case c == q:
			if i != len(v)-1 {
				return "", ErrQuotedName
			}
			return b.String(), nil
		default:
			b.WriteByte(c)
		}
	}
	return "", ErrQuotedName
}

// lineBreak reads the escape of a line break that s starts with, as
// QuoteName writes it.
func lineBreak(s string) (byte, bool) {
	if len(s) < 3 || s[2] != ' ' {
		return 0, false
	}
	switch s[1] {
	case 'a':
		return '\n', true
	case 'c':
		return '\f', true
	case 'd':
		return '\r', true
	}
	return 0, false
}

// nameEscaper escapes what would end a single-quoted CSS string: the
// quote, a backslash and the line breaks of CSS.
var nameEscaper = strings.NewReplacer(`\`, `\\`, `'`, `\'`, "\n", `\a `, "\f", `\c `, "\r", `\d `)

// QuoteName writes s as one single-quoted CSS string, which QuotedName
// reads back as s and which no content of s can end early.
func QuoteName(s string) string {
	return "'" + nameEscaper.Replace(s) + "'"
}

// VarRef writes a reference to the CSS variable name, var(--accent1). ok
// is false for a name that is not of ASCII letters, digits and hyphens
// alone, which could say more than a name.
func VarRef(name string) (ref string, ok bool) {
	for i := 0; i < len(name); i++ {
		if !ascii.IsAlnum(rune(name[i])) && name[i] != '-' {
			return "", false
		}
	}
	return "var(--" + name + ")", name != ""
}

// Measure reads a CSS number with the unit suffix unit ("pt", "%", ""):
// decimal digits with at most one point and at least one digit, a
// leading minus only when neg; no exponent, no plus sign, no spaces. ok
// is false for anything else and for a value that does not fit a
// float64.
func Measure(v, unit string, neg bool) (f float64, ok bool) {
	s, found := strings.CutSuffix(v, unit)
	if !found || s == "" {
		return 0, false
	}
	body := s
	if body[0] == '-' {
		if !neg {
			return 0, false
		}
		body = body[1:]
	}
	dot, digit := false, false
	for i := 0; i < len(body); i++ {
		switch c := body[i]; {
		case c == '.' && !dot:
			dot = true
		case c >= '0' && c <= '9':
			digit = true
		default:
			return 0, false
		}
	}
	if !digit {
		return 0, false
	}
	f, err := strconv.ParseFloat(s, 64)
	if err != nil {
		return 0, false
	}
	return f, true
}
