package shift

import (
	"fmt"
	"slices"
	"testing"

	"github.com/jhnoel/documentdriver/internal/xlsx/formula"
)

// TestSharedIndexRange: a shared group is followed whatever its si, and
// the part of a split that no si is left for is written out.
func TestSharedIndexRange(t *testing.T) {
	const sheetXML = `<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData>` +
		`<row r="1"><c r="B1"><f t="shared" ref="B1:B5" si="%[1]s">Data!A3</f></c></row><row r="2"><c r="B2"><f t="shared" si="%[1]s"/></c></row>` +
		`<row r="3"><c r="B3"><f t="shared" si="%[1]s"/></c></row><row r="4"><c r="B4"><f t="shared" si="%[1]s"/></c></row>` +
		`<row r="5"><c r="B5"><f t="shared" si="%[1]s"/></c></row></sheetData></worksheet>`
	sh := formula.Sheets{Own: "Info", Order: []string{"Data", "Info"}}
	e := formula.Edit{Sheet: "Data", Kind: formula.InsertRows, At: 5, Count: 1}
	first := FormulaEdit{Row: 1, Col: 2, Text: "Data!A3", Shared: true, Ref: "B1:B2"}
	for _, tc := range []struct {
		si   string
		n, m int
	}{{"999999999", 999999999, 1000000000}, {"4294967294", 4294967294, 4294967295}, {"4294967295", 4294967295, 0}} {
		first.SI = tc.n
		want := []FormulaEdit{first}
		if tc.m > 0 {
			want = append(want, FormulaEdit{Row: 3, Col: 2, Text: "Data!A6", Shared: true, SI: tc.m, Ref: "B3:B5"},
				FormulaEdit{Row: 4, Col: 2, Shared: true, SI: tc.m}, FormulaEdit{Row: 5, Col: 2, Shared: true, SI: tc.m})
		} else {
			want = append(want, FormulaEdit{Row: 3, Col: 2, Text: "Data!A6", Plain: true},
				FormulaEdit{Row: 4, Col: 2, Text: "Data!A7", Plain: true}, FormulaEdit{Row: 5, Col: 2, Text: "Data!A8", Plain: true})
		}
		edits, _, err := OtherSheet(fmt.Sprintf(sheetXML, tc.si), sh, e)
		if err != nil || !slices.Equal(edits, want) {
			t.Errorf("si %s: %+v, %v; want %+v", tc.si, edits, err, want)
		}
	}
}
