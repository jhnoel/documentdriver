package ops

import (
	"slices"
	"testing"

	"github.com/jhnoel/documentdriver/internal/xlsx/sheet"
)

// TestParseSqrefAddress: the sheet once (quoted names with spaces
// included), then space-separated ranges; whole columns as the grid's;
// what is refused.
func TestParseSqrefAddress(t *testing.T) {
	for in, want := range map[string][]sheet.Box{
		"Budget!A1":               {bx(1, 1, 1, 1)},
		"Budget!B2:A1 C3":         {bx(1, 1, 2, 2), bx(3, 3, 3, 3)},
		"'My Sheet'!A1 B2:C3  D4": {bx(1, 1, 1, 1), bx(2, 2, 3, 3), bx(4, 4, 4, 4)},
		"Budget!C:C 2:2":          {bx(1, 3, 1048576, 3), bx(2, 1, 2, 16384)},
		"'A1 B2'!C3":              {bx(3, 3, 3, 3)},
	} {
		got, err := ParseSqrefAddress(in)
		if err != nil || !slices.Equal(got.Areas, want) {
			t.Errorf("%s: %+v %v", in, got, err)
		}
	}
	if got, _ := ParseSqrefAddress("'My Sheet'!A1 B2"); got.Sheet != "My Sheet" {
		t.Errorf("sheet %q", got.Sheet)
	}
	for _, bad := range []string{"", "A1", "Budget!A1 ", "Budget!A1 Other!B2", "Budget!A1 $B$2", "Budget!A1 B", "Budget!$A$1", "sheet:Budget", "Budget!A1 'x'"} {
		if _, err := ParseSqrefAddress(bad); err == nil {
			t.Errorf("%q parsed", bad)
		}
	}
}

// TestSpliceValidations: count kept right, the first removed one's
// place, a self-closing element opened, an element without count left
// without, and "" when none is left.
func TestSpliceValidations(t *testing.T) {
	const a, b = `<dataValidation sqref="A1"/>`, `<dataValidation sqref="B1"><formula1>1</formula1></dataValidation>`
	add := `<dataValidation sqref="C1"/>`
	wrapped := `<x:dataValidations count="1">` + add + `</x:dataValidations>`
	for _, c := range []struct {
		xml    string
		remove []int
		add    string
		want   string
	}{
		{"", nil, add, wrapped},
		{"", nil, "", ""},
		{`<dataValidations count="2">` + a + b + `</dataValidations>`, []int{1}, add, `<dataValidations count="2">` + a + add + `</dataValidations>`},
		{`<dataValidations count="2">` + a + b + `</dataValidations>`, nil, add, `<dataValidations count="3">` + a + b + add + `</dataValidations>`},
		{`<dataValidations count="2">` + a + b + `</dataValidations>`, []int{0}, "", `<dataValidations count="1">` + b + `</dataValidations>`},
		{`<dataValidations count="2">` + a + b + `</dataValidations>`, []int{0, 1}, "", ""},
		{`<dataValidations disablePrompts="1">` + a + `</dataValidations>`, nil, add, `<dataValidations disablePrompts="1">` + a + add + `</dataValidations>`},
		{`<dataValidations count="0" />`, nil, add, wrapped},
	} {
		list := sheet.ValidationList{}
		if c.xml != "" {
			var err error
			if list, err = sheet.ReadValidations(c.xml); err != nil {
				t.Fatal(err)
			}
		}
		got, err := SpliceValidations(c.xml, list, c.remove, c.add, wrapped)
		if err != nil || got != c.want {
			t.Errorf("%s %v:\n got %s %v\nwant %s", c.xml, c.remove, got, err, c.want)
		}
	}
}

// bx is the box of rows r1..r2, columns c1..c2.
func bx(r1, c1, r2, c2 int) sheet.Box { return sheet.Box{R1: r1, C1: c1, R2: r2, C2: c2} }
