package read

import (
	"slices"
	"testing"

	"github.com/jhnoel/documentdriver/internal/xlsx/xlsxtest"
)

// TestSheetReadListsEveryMerge: read --sheet lists every merge and
// hyperlink of the sheet, as it lists every validation, even one
// outside the used range (hunt 6 #9: H2:I3 showed only with --range);
// --range still lists those that intersect it.
func TestSheetReadListsEveryMerge(t *testing.T) {
	b := xlsxtest.Book{Sheets: []xlsxtest.Sheet{{Name: "S", Dimension: "A1:B2",
		Rows: `<row r="1"><c r="A1"><v>1</v></c><c r="B1"><v>2</v></c></row><row r="2"><c r="A2"><v>3</v></c></row>`,
		Tail: `<mergeCells count="2"><mergeCell ref="A1:B1"/><mergeCell ref="H2:I3"/></mergeCells>` +
			`<hyperlinks><hyperlink ref="A2" location="S!A1"/><hyperlink ref="K9" location="S!B2"/></hyperlinks>`}}}
	input, err := b.Bytes()
	if err != nil {
		t.Fatal(err)
	}
	res := readCells(t, input, CellsRequest{Sheet: "sheet:S", Limit: DefaultLimit})
	if want := []string{"S!A1:B1", "S!H2:I3"}; !slices.Equal(res.Merges, want) {
		t.Errorf("--sheet merges %q, want %q", res.Merges, want)
	}
	if len(res.Hyperlinks) != 2 {
		t.Errorf("--sheet hyperlinks %+v, want both", res.Hyperlinks)
	}
	res = readCells(t, input, CellsRequest{Range: "S!A1:C3", Limit: DefaultLimit})
	if want := []string{"S!A1:B1"}; !slices.Equal(res.Merges, want) {
		t.Errorf("--range merges %q, want %q", res.Merges, want)
	}
}
