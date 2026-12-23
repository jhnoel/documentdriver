package shift

import (
	"testing"

	"github.com/jhnoel/documentdriver/internal/xlsx/formula"
)

// TestGuardConsolidation checks that a pivot cache's consolidation
// ranges are guarded as its worksheet source is.
func TestGuardConsolidation(t *testing.T) {
	const cache = `<cache><cacheSource type="consolidation"><consolidation><rangeSets><rangeSet ref="A10:B20" sheet="Data"/></rangeSets></consolidation></cacheSource></cache>`
	for _, tc := range []struct {
		sheet  string
		at     int
		refuse bool
	}{{"Data", 5, true}, {"data", 20, true}, {"Data", 21, false}, {"Other", 5, false}} {
		err := Guard(Parts{PivotCaches: []string{cache}}, tc.sheet, formula.Edit{Sheet: tc.sheet, Kind: formula.InsertRows, At: tc.at, Count: 1})
		if (err != nil) != tc.refuse {
			t.Errorf("%s at %d: %v", tc.sheet, tc.at, err)
		}
	}
}

// TestGuardOtherWorkbook checks that a pivot cache's source in another
// workbook does not count as a range of the sheet it shares a name with.
func TestGuardOtherWorkbook(t *testing.T) {
	for _, name := range []string{"rangeSet", "worksheetSource"} {
		cache := `<cache xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><` + name + ` ref="A1:B9" sheet="Data" r:id="rId1"/></cache>`
		err := Guard(Parts{PivotCaches: []string{cache}}, "Data", formula.Edit{Sheet: "Data", Kind: formula.InsertRows, At: 3, Count: 1})
		if err != nil {
			t.Errorf("%s: %v", name, err)
		}
	}
}
