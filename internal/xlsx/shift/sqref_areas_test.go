package shift

import (
	"fmt"
	"testing"

	"github.com/jhnoel/documentdriver/internal/xlsx/formula"
)

// TestReanchorAcrossAreas checks that a block of areas in different rows
// and columns keeps the formula of its remaining cells when a delete
// removes the area that held its top-left cell.
func TestReanchorAcrossAreas(t *testing.T) {
	xml := func(sqref, f string) string {
		return fmt.Sprintf(`<conditionalFormatting sqref="%s"><cfRule type="expression" priority="1"><formula>%s</formula></cfRule></conditionalFormatting>`, sqref, f)
	}
	for _, tc := range []struct {
		kind formula.EditKind
		want string
	}{
		{formula.DeleteRows, xml("C4:C9", "C4&gt;0")},
		{formula.DeleteCols, xml("B5:B10", "B5&gt;0")},
	} {
		got, _, err := ShiftConditionalFormatting(xml("A1 C5:C10", "A1&gt;0"), formula.Sheets{Own: "S", Order: []string{"S"}}, formula.Edit{Sheet: "S", Kind: tc.kind, At: 1, Count: 1})
		if err != nil || got != tc.want {
			t.Errorf("%v: %q, %v; want %q", tc.kind, got, err, tc.want)
		}
	}
}
