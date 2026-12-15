package apply

import (
	"os"
	"path/filepath"
	"testing"

	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
	"github.com/jhnoel/documentdriver/internal/xlsx/xlsxtest"
)

// TestRenameThereAndBackRestoresBytes is sheet.rename's sequencing law
// (hunt4 finding 9): renaming a sheet to B and back in one plan writes
// every part as it was, references written with quotes they do not need
// ('Sheet1'!), quoted apart in a 3-D span, or naming another sheet
// included, in cell, conditional formatting and defined name formulas
// and hyperlink locations, when B needs no quotes; with a B that needs
// quotes, references written as Excel writes them (Sheet1!) are
// restored too.
func TestRenameThereAndBackRestoresBytes(t *testing.T) {
	xlsxtest.Skip(t, func() {
		for _, tc := range []struct{ name, mid, cf, refs, names string }{
			{"quoted by choice", "Tmp", "'Sheet1'!A1",
				`<row r="1"><c r="A1"><f>'Sheet1'!$A$1:$T$63*2</f></c><c r="B1"><f>SUM('Other':'Sheet1'!A1)+'Other'!A1+Sheet1!B2</f></c></row>`,
				`<definedName name="Rng">'Sheet1'!$A$1</definedName><definedName name="Both">'Other:Sheet1'!$B$2</definedName>`},
			{"as Excel writes", "Hunt Tmp", "Sheet1!A1",
				`<row r="1"><c r="A1"><f>Sheet1!$A$1:$T$63*2</f></c><c r="B1"><f>SUM(Other:Sheet1!A1)+'Other'!A1+'My Sheet'!B2</f></c></row>`,
				`<definedName name="Rng">Sheet1!$A$1</definedName><definedName name="Both">Other:Sheet1!$B$2</definedName>`},
		} {
			b := xlsxtest.Book{
				DefinedNames: tc.names,
				CalcPr:       `<calcPr calcId="191029" fullCalcOnLoad="1"/>`,
				Sheets: []xlsxtest.Sheet{
					{Name: "Other", Rows: tc.refs,
						Tail: `<conditionalFormatting sqref="A1"><cfRule type="expression" dxfId="0" priority="1"><formula>` + tc.cf + `&gt;0</formula></cfRule></conditionalFormatting>`},
					{Name: "Sheet1", Rows: `<row r="1"><c r="A1"><v>1</v></c></row>`},
					{Name: "My Sheet"},
				},
			}
			in, err := b.Write(t.TempDir(), "in.xlsx")
			if err != nil {
				t.Fatal(err)
			}
			out := filepath.Join(t.TempDir(), "out.xlsx")
			p := ops.NewPlan(&ops.SheetRename{At: ops.AtSheet("sheet:Sheet1"), Name: tc.mid}, &ops.SheetRename{At: ops.AtSheet("sheet:" + tc.mid), Name: "Sheet1"})
			if _, err := Run(in, p, Options{Out: out}); err != nil {
				t.Fatalf("%s: %v", tc.name, err)
			}
			before, err := os.ReadFile(in) //nolint:gosec // test input
			if err != nil {
				t.Fatal(err)
			}
			after, err := os.ReadFile(out) //nolint:gosec // test output
			if os.IsNotExist(err) {
				continue // nothing written: the plan was a no-op
			}
			if err != nil {
				t.Fatal(err)
			}
			bp, err := xlsxtest.Parts(before)
			if err != nil {
				t.Fatal(err)
			}
			ap, err := xlsxtest.Parts(after)
			if err != nil {
				t.Fatal(err)
			}
			for name, body := range bp {
				if string(ap[name]) != string(body) {
					t.Errorf("%s: %s changed:\n was %s\n now %s", tc.name, name, body, ap[name])
				}
			}
		}
	})
}
