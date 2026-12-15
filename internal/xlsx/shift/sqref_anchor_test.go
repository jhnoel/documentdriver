package shift

import (
	"slices"
	"testing"

	"github.com/jhnoel/documentdriver/internal/xlsx/formula"
)

// TestSqrefReanchor: conditional-format and validation formulas are
// relative to their block's top-left cell. When a delete removes that
// cell, each remaining cell keeps referring to what it referred to
// (the formula is re-anchored at the new top-left), and only a
// reference that really pointed into the deleted rows or columns
// becomes #REF!, with a ref-error naming the block's first area.
// Inserts and deletes that leave the top-left keep the plain shift.
func TestSqrefReanchor(t *testing.T) {
	const s = "S"
	sh := formula.Sheets{Own: s, Order: []string{s, "Other"}}
	delRows := func(at, n int) formula.Edit {
		return formula.Edit{Sheet: s, Kind: formula.DeleteRows, At: at, Count: n}
	}
	delCols := func(at, n int) formula.Edit {
		return formula.Edit{Sheet: s, Kind: formula.DeleteCols, At: at, Count: n}
	}
	insRows := func(at, n int) formula.Edit {
		return formula.Edit{Sheet: s, Kind: formula.InsertRows, At: at, Count: n}
	}
	insCols := func(at, n int) formula.Edit {
		return formula.Edit{Sheet: s, Kind: formula.InsertCols, At: at, Count: n}
	}
	cf := func(sqref, f string) string {
		return `<conditionalFormatting sqref="` + sqref + `"><cfRule type="expression" priority="1"><formula>` + f + `</formula></cfRule></conditionalFormatting>`
	}
	dv := func(pairs ...string) string {
		out := `<dataValidations count="` + string(rune('0'+len(pairs)/2)) + `">`
		for pair := range slices.Chunk(pairs, 2) {
			out += `<dataValidation type="whole" sqref="` + pair[0] + `"><formula1>` + pair[len(pair)-1] + `</formula1></dataValidation>`
		}
		return out + `</dataValidations>`
	}
	for _, tc := range []struct {
		name      string
		in        string
		e         formula.Edit
		want      string
		refErrors []string
	}{
		{"cf delete first row", cf("A1:A3", "A1&gt;2"), delRows(1, 1), cf("A1:A2", "A1&gt;2"), nil},
		{"cf delete first two rows", cf("A1:A5", "A1&gt;2"), delRows(1, 2), cf("A1:A3", "A1&gt;2"), nil},
		{"cf delete a middle row", cf("A1:A5", "A1&gt;2"), delRows(3, 1), cf("A1:A4", "A1&gt;2"), nil},
		{"cf delete first column", cf("A1:C1", "A1&gt;0"), delCols(1, 1), cf("A1:B1", "A1&gt;0"), nil},
		{"cf delete first rows, other sheet", cf("A1:A3", "Other!A1&gt;0"), delRows(1, 1), cf("A1:A2", "Other!A2&gt;0"), nil},
		{"cf absolute into the deleted row", cf("A1:A3", "$A$1&gt;0"), delRows(1, 1), cf("A1:A2", "#REF!&gt;0"), []string{"A1:A2"}},
		{"cf relative into the deleted row", cf("A2:A4", "A1&gt;0"), delRows(2, 1), cf("A2:A3", "#REF!&gt;0"), []string{"A2:A3"}},
		{"cf insert rows above", cf("A1:A3", "A1&gt;2"), insRows(1, 2), cf("A3:A5", "A3&gt;2"), nil},
		{"cf insert a column inside", cf("A1:C1", "B1&gt;0"), insCols(2, 1), cf("A1:D1", "C1&gt;0"), nil},
		{"cf insert a column before", cf("B1:C1", "B1&gt;0"), insCols(1, 1), cf("C1:D1", "C1&gt;0"), nil},
		{"dv delete first row", dv("B1:B3", "A1"), delRows(1, 1), dv("B1:B2", "A1"), nil},
		{"dv delete first column", dv("B1:D1", "B2"), delCols(2, 1), dv("B1:C1", "B2"), nil},
		{"dv two areas", dv("B1:B2 D1:D2", "A1"), delRows(1, 1), dv("B1:B1 D1:D1", "A1"), nil}, // ShiftSqref keeps an area that shrinks to one cell as an area
		{"dv each block its own anchor", dv("B1:B3", "A1", "C5", "A5"), delRows(1, 1), dv("B1:B2", "A1", "C4", "A4"), nil},
		{"dv insert rows inside", dv("B1:B3", "A1"), insRows(2, 1), dv("B1:B4", "A1"), nil},
	} {
		var got string
		var stats Stats
		var err error
		if tc.in[1] == 'c' {
			got, stats, err = ShiftConditionalFormatting(tc.in, sh, tc.e)
		} else {
			got, stats, err = ShiftDataValidations(tc.in, sh, tc.e)
		}
		if err != nil {
			t.Errorf("%s: %v", tc.name, err)
			continue
		}
		if got != tc.want {
			t.Errorf("%s:\n got %s\nwant %s", tc.name, got, tc.want)
		}
		if !slices.Equal(stats.RefErrors, tc.refErrors) {
			t.Errorf("%s: ref errors %v, want %v", tc.name, stats.RefErrors, tc.refErrors)
		}
	}
}
