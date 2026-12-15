package ops_test

import (
	"slices"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
	"github.com/jhnoel/documentdriver/internal/xlsx/xlsxtest"
)

// TestSheetDeleteRefErrorNamesBlocks: deleting a sheet that another
// sheet's conditional format and validation formulas name reports one
// ref-error per block, its id the block's first area as the contract
// says, not the sheet twice (hunt 6 #9: two "sheet:Data" entries).
func TestSheetDeleteRefErrorNamesBlocks(t *testing.T) {
	xlsxtest.Skip(t, func() {
		b := xlsxtest.Book{
			Dxfs: []string{`<dxf><font><b/></font></dxf>`},
			Sheets: []xlsxtest.Sheet{
				{Name: "My Data", Rows: `<row r="1"><c r="A1"><v>1</v></c></row>`, Tail: `<conditionalFormatting sqref="A1:C3 E1:E3"><cfRule type="expression" dxfId="0" priority="1"><formula>A1&gt;Other!$B$1</formula></cfRule></conditionalFormatting>` +
					`<dataValidations count="2"><dataValidation type="list" sqref="A1:A3"><formula1>Other!$A$1:$A$3</formula1></dataValidation>` +
					`<dataValidation type="custom" sqref="B1:B3"><formula1>B1&gt;Other!$B$1</formula1></dataValidation></dataValidations>`},
				{Name: "Other", Rows: `<row r="1"><c r="A1"><v>1</v></c></row>`},
			},
		}
		r := runOps(t, b, &ops.SheetDelete{At: ops.AtSheet("sheet:Other")}).ok()
		want := []string{"'My Data'!A1:C3", "'My Data'!A1:A3", "'My Data'!B1:B3"}
		if got := r.env[0].RefErrors; !slices.Equal(got, want) {
			t.Errorf("RefErrors = %q, want %q", got, want)
		}
		if s := r.sheet(1); !strings.Contains(s, `<formula>A1&gt;#REF!</formula>`) || !strings.Contains(s, `<formula1>#REF!</formula1>`) {
			t.Errorf("sheet: %s", s)
		}
	})
}
