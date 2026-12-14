package apply

import (
	"fmt"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/laws"
	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
	"github.com/jhnoel/documentdriver/internal/xlsx/xlsxtest"
)

// TestScalingSheetDelete: sheet.delete is linear in the cells whose
// formulas it rewrites (units of 25 rows, each a formula on the deleted
// sheet) and in the sheets it scans and walks (OwnedParts reaches every
// part once; units of 4 sheets).
func TestScalingSheetDelete(t *testing.T) {
	xlsxtest.Skip(t, func() {
		laws.Scales(t, "xlsx apply sheet.delete, formulas", func(n int) (func() error, error) {
			var rows strings.Builder
			for r := 1; r <= n*25; r++ {
				fmt.Fprintf(&rows, `<row r="%d"><c r="A%d"><f>Gone!A1+%d</f><v>1</v></c><c r="B%d"><v>%d</v></c></row>`, r, r, r, r, r)
			}
			in, err := xlsxtest.Book{Sheets: []xlsxtest.Sheet{
				{Name: "Use", Rows: rows.String()},
				{Name: "Gone", Rows: `<row r="1"><c r="A1"><v>1</v></c></row>`},
			}}.Write(t.TempDir(), "refs.xlsx")
			if err != nil {
				return nil, err
			}
			p := ops.NewPlan(&ops.SheetDelete{At: ops.AtSheet("sheet:Gone")})
			return func() error { _, err := Run(in, p, Options{DryRun: true}); return err }, nil
		})
		laws.Scales(t, "xlsx apply sheet.delete, many sheets", func(n int) (func() error, error) {
			b := xlsxtest.Book{}
			for i := range n / 4 {
				b.Sheets = append(b.Sheets, xlsxtest.Sheet{Name: fmt.Sprintf("Sh_%d", i+1),
					Rows: `<row r="1"><c r="A1"><v>1</v></c></row>`, Tables: []string{fmt.Sprintf(`<table id="%d" name="T%d" displayName="T%d" ref="C1:C2"><autoFilter ref="C1:C2"/><tableColumns count="1"><tableColumn id="1" name="c"/></tableColumns></table>`, i+1, i+1, i+1)}})
			}
			in, err := b.Write(t.TempDir(), "many.xlsx")
			if err != nil {
				return nil, err
			}
			p := ops.NewPlan(&ops.SheetDelete{At: ops.AtSheet("sheet:Sh_1")})
			return func() error { _, err := Run(in, p, Options{DryRun: true}); return err }, nil
		})
	})
}
