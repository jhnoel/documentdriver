package numfmt

import (
	"errors"
	"strings"
)

// MaxSections is the most sections a format code has: positive,
// negative, zero and text (ECMA-376 Part 1 §18.8.31, numFmts: "up to
// four sections of format codes, separated by semicolons").
const MaxSections = 4

// Check reports why format is not a format code a spreadsheet can lex,
// or nil when it is. It checks the lexical structure the other
// functions of this package walk (firstSection, scanSection): every
// quoted literal is closed, every backslash escape and _ (skip width)
// and * (repeat) mark is followed by the character it applies to, every
// bracket group ([Red], [$-409], [h]) is closed within its section, and
// there are at most MaxSections sections. It does not judge whether the
// characters of a section make sense together (Excel accepts many
// codes whose letters it shows as literals).
func Check(format string) error {
	if format == "" {
		return errors.New("a format code is not empty")
	}
	sections := 1
	for i := 0; i < len(format); i++ {
		switch c := format[i]; c {
		case '"':
			j := strings.IndexByte(format[i+1:], '"')
			if j < 0 {
				return errors.New(`a quoted literal is not closed with "`)
			}
			i += j + 1
		case '\\', '_', '*':
			w := runeLen(format[i+1:])
			if w == 0 {
				return errors.New(string(c) + " is the last character: it needs a character after it")
			}
			i += w
		case '[':
			j := strings.IndexAny(format[i+1:], "];")
			if j < 0 || format[i+1+j] != ']' {
				return errors.New("a [ group is not closed with ] in its section")
			}
			i += j + 1
		case ';':
			sections++
			if sections > MaxSections {
				return errors.New("a format code has at most four sections")
			}
		}
	}
	return nil
}

// IsGeneral reports whether format is the General format code, which
// spreadsheets match without regard to case (Classify's General): the
// built-in format 0 (BuiltIn).
func IsGeneral(format string) bool {
	return strings.EqualFold(format, "General")
}
