package shift

import (
	"testing"

	"github.com/jhnoel/documentdriver/internal/xlsx/formula"
)

// TestSelectionAtEdge checks that a selection an insert would push past
// the grid stays whole at its address, and that others move.
func TestSelectionAtEdge(t *testing.T) {
	for _, tc := range []struct{ xml, want string }{
		{`<selection activeCell="A1048576" sqref="A1048576"/>`, `<selection activeCell="A1048576" sqref="A1048576"/>`},
		{`<selection activeCell="A9" sqref="A9 A1048576"/>`, `<selection activeCell="A9" sqref="A9 A1048576"/>`},
		{`<selection activeCell="A9" sqref="A9"/>`, `<selection activeCell="A10" sqref="A10"/>`},
	} {
		wrap := func(s string) string { return `<sheetViews><sheetView>` + s + `</sheetView></sheetViews>` }
		got, _, err := Element("sheetViews", wrap(tc.xml), formula.Sheets{Own: "S"}, formula.Edit{Sheet: "S", Kind: formula.InsertRows, At: 5, Count: 1})
		if err != nil || got != wrap(tc.want) {
			t.Errorf("%s: %q, %v", tc.xml, got, err)
		}
	}
}
