package shift

import (
	"strconv"
	"testing"

	"github.com/jhnoel/documentdriver/internal/laws"
	"github.com/jhnoel/documentdriver/internal/xlsx/formula"
)

// TestScalingCDATAFormulas: shifting a sheet whose formulas are CDATA
// sections allocates what the formulas hold, not the rest of the sheet
// for each.
func TestScalingCDATAFormulas(t *testing.T) {
	laws.Scales(t, "xlsx shift of CDATA formulas", func(n int) (func() error, error) {
		xml := []byte("<sheetData>")
		for r := 1; r <= n; r++ {
			at := strconv.Itoa(r)
			xml = append(xml, `<row r="`+at+`"><c r="A`+at+`"><f><![CDATA[B1+1]]></f></c></row>`...)
		}
		text := string(append(xml, "</sheetData>"...))
		return func() error {
			_, _, err := SheetData(text, formula.Sheets{Own: "S"}, formula.Edit{Sheet: "S", Kind: formula.InsertRows, At: 5, Count: 1})
			return err
		}, nil
	})
}
