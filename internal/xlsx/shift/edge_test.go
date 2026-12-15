package shift

import (
	"errors"
	"testing"

	"github.com/jhnoel/documentdriver/internal/xlsx/formula"
)

// TestShiftColsClipsAtEdge: a column insert keeps a run that reaches
// column XFD there and drops the columns it pushes past the edge, as
// Excel does with formatting (hunt4 finding 5: 94 corpus workbooks have
// a run to 16384); a run wholly pushed past the edge goes. Delete is
// unchanged.
func TestShiftColsClipsAtEdge(t *testing.T) {
	ins := func(at, n int) formula.Edit { return formula.Edit{Kind: formula.InsertCols, At: at, Count: n} }
	for _, tc := range []struct {
		name, in, want string
		e              formula.Edit
	}{
		{"run to the edge keeps its end", `<cols><col min="5" max="16384" width="9"/></cols>`, `<cols><col min="6" max="16384" width="9"/></cols>`, ins(2, 1)},
		{"run spanning the point to the edge", `<cols><col min="2" max="16384"/></cols>`, `<cols><col min="2" max="16384"/></cols>`, ins(3, 4)},
		{"run near the edge is clipped", `<cols><col min="1" max="1"/><col min="16000" max="16383"/></cols>`, `<cols><col min="1" max="1"/><col min="16005" max="16384"/></cols>`, ins(2, 5)},
		{"run pushed wholly past the edge goes", `<cols><col min="1" max="1"/><col min="16384" max="16384" hidden="1"/></cols>`, `<cols><col min="1" max="1"/></cols>`, ins(2, 1)},
		{"the only run pushed past the edge", `<cols><col min="16380" max="16384"/></cols>`, ``, ins(1, 10)},
	} {
		got, err := ShiftCols(tc.in, tc.e)
		if err != nil || got != tc.want {
			t.Errorf("%s: got %q, %v; want %q", tc.name, got, err, tc.want)
		}
	}
	if got, err := ShiftCols(`<cols><col min="5" max="16384"/></cols>`, formula.Edit{Kind: formula.DeleteCols, At: 2, Count: 1}); err != nil || got != `<cols><col min="4" max="16383"/></cols>` {
		t.Errorf("delete: got %q, %v", got, err)
	}
}

// TestSheetDataEmptyRowsPastEdge: a row insert drops an empty row it
// pushes past row 1,048,576 (LibreOffice writes one with only its
// height: 60384.xlsx, tdf137091.xlsx); a row there with a cell still
// refuses.
func TestSheetDataEmptyRowsPastEdge(t *testing.T) {
	e := formula.Edit{Sheet: "Budget", Kind: formula.InsertRows, At: 2, Count: 1}
	for _, tc := range []struct{ name, in, want string }{
		{"start and end tags",
			`<sheetData><row r="1"><c r="A1"><v>1</v></c></row><row r="1048576" ht="12.8" customHeight="false"></row></sheetData>`,
			`<sheetData><row r="1"><c r="A1"><v>1</v></c></row></sheetData>`},
		{"self-closing, two rows",
			`<sheetData><row r="3"><c r="A3"><v>1</v></c></row><row r="1048575" hidden="1"/><row r="1048576"> </row></sheetData>`,
			`<sheetData><row r="4"><c r="A4"><v>1</v></c></row><row r="1048576" hidden="1"/></sheetData>`},
	} {
		got, _, err := SheetData(tc.in, own, e)
		if err != nil || got != tc.want {
			t.Errorf("%s:\n got  %s %v\n want %s", tc.name, got, err, tc.want)
		}
	}
	_, _, err := SheetData(`<sheetData><row r="1048576"><c r="B1048576" s="1"/></row></sheetData>`, own, e)
	var r *Refused
	if !errors.As(err, &r) {
		t.Errorf("a row with a cell past the edge: %v", err)
	}
}
