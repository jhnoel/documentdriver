package ops

import (
	"strings"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/xlsx/model"
	"github.com/jhnoel/documentdriver/internal/xlsx/sheet"
)

// SqrefAddress is one or more areas of one sheet, as a data validation
// stores them (ST_Sqref): the first range sheet-qualified and each
// other one after a space, without sheet and without "$":
// "Budget!A2:A10", "Budget!A2:A10 C2 D1:D5". A range may be a cell, an
// area, whole rows or whole columns; Areas holds each one's bounds, in
// the order written (whole rows and columns as the grid's: Budget!A:A
// is A1:A1048576, the form Excel stores).
type SqrefAddress struct {
	Raw, Sheet string
	Areas      []sheet.Box
}

// DecodePlan implements cli.PlanDecoder.
func (a *SqrefAddress) DecodePlan(v *cli.Value, path string, d *cli.Decoder) {
	s, ok := addressString(d, v, path)
	if !ok {
		return
	}
	got, err := ParseSqrefAddress(s)
	if err != nil {
		badAddress(d, v, path, err, "a sheet-qualified range, or several separated by spaces with the sheet given once, such as Budget!A2:A10 C2")
		return
	}
	*a = got
}

// ParseSqrefAddress parses s as a SqrefAddress: the shortest prefix of
// s up to a space that model.ParseRef reads as a range (so that a
// quoted sheet name may hold spaces), then the space-separated ranges
// after it, each an A1 range without "!" or "$". The error is a
// *model.AddressError.
func ParseSqrefAddress(s string) (SqrefAddress, error) {
	var first model.Ref
	rest := ""
	found := false
	var firstErr error
	for i := 0; i <= len(s); i++ {
		if i < len(s) && s[i] != ' ' {
			continue
		}
		r, err := parseRange(s[:i])
		if err == nil {
			first, rest, found = r, s[i:], true
			break
		}
		if firstErr == nil || i == len(s) {
			firstErr = err
		}
	}
	if !found {
		return SqrefAddress{}, firstErr
	}
	r1, c1, r2, c2 := first.Range.Bounds()
	out := SqrefAddress{Raw: s, Sheet: first.Sheet, Areas: []sheet.Box{{R1: r1, C1: c1, R2: r2, C2: c2}}}
	if rest != "" && strings.TrimSpace(rest) == "" {
		return SqrefAddress{}, &model.AddressError{Input: s, Reason: "trailing spaces are not accepted"}
	}
	for f := range strings.FieldsSeq(rest) {
		if strings.ContainsAny(f, "!$'") {
			return SqrefAddress{}, &model.AddressError{Input: s, Reason: "give the sheet once, before the first range, and no $: Budget!A1:A10 C1"}
		}
		boxes, ok := sheet.SqrefBoxes(f)
		if !ok {
			return SqrefAddress{}, &model.AddressError{Input: s, Reason: "the range " + f + " is not an A1 range"}
		}
		out.Areas = append(out.Areas, boxes...)
	}
	return out, nil
}

// AtSqref is SqrefAddress s, for tests and NewPlan; it panics on an
// address that does not parse (a test's own mistake, never input).
func AtSqref(s string) SqrefAddress {
	a, err := ParseSqrefAddress(s)
	if err != nil {
		panic("ops: " + err.Error())
	}
	return a
}
