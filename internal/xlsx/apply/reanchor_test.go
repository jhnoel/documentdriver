package apply

import (
	"os"
	"slices"
	"testing"

	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
	"github.com/jhnoel/documentdriver/internal/xlsx/read"
	"github.com/jhnoel/documentdriver/internal/xlsx/xlsxtest"
)

// TestStructuralReanchorsValidationsAndFormats: through Run and read,
// a row or column delete that removes the top-left cell of a
// validation's or conditional format's range keeps each remaining
// cell's formula pointing where it pointed (the hunt's repro: B1:B3
// "=A1", A1:A3 "=A1>2", first row deleted; C1:E1 goes with row 1), inserts move them, and an
// absolute reference into the deleted row is a #REF! with a ref-error
// hazard naming the range.
func TestStructuralReanchorsValidationsAndFormats(t *testing.T) {
	xlsxtest.Skip(t, func() {
		b := xlsxtest.Book{
			Dxfs: []string{`<dxf><font><b/></font></dxf>`},
			Sheets: []xlsxtest.Sheet{{Name: "Sheet1", Dimension: "A1:A3",
				Rows: `<row r="1"><c r="A1"><v>1</v></c></row><row r="2"><c r="A2"><v>5</v></c></row><row r="3"><c r="A3"><v>9</v></c></row>`,
				Tail: `<conditionalFormatting sqref="A1:A3"><cfRule type="expression" dxfId="0" priority="1"><formula>A1&gt;2</formula></cfRule></conditionalFormatting>` +
					`<conditionalFormatting sqref="C1:E1"><cfRule type="expression" dxfId="0" priority="2"><formula>C2&gt;0</formula></cfRule></conditionalFormatting>` +
					`<dataValidations count="2"><dataValidation type="whole" operator="lessThan" sqref="B1:B3"><formula1>A1</formula1></dataValidation>` +
					`<dataValidation type="whole" operator="lessThan" sqref="D5:D7"><formula1>$D$5</formula1></dataValidation></dataValidations>`}}}
		in, err := b.Write(t.TempDir(), "in.xlsx")
		if err != nil {
			t.Fatal(err)
		}
		type shown struct{ at, f string }
		for _, tc := range []struct {
			name    string
			op      ops.Spec
			want    []shown
			hazards []string
		}{
			{"row.delete 1", &ops.RowDelete{At: ops.AtRows("Sheet1!1:1")},
				[]shown{{"Sheet1!A1:A2", "=A1>2"}, {"Sheet1!B1:B2", "=A1"}, {"Sheet1!D4:D6", "=$D$4"}}, nil},
			{"row.delete 5", &ops.RowDelete{At: ops.AtRows("Sheet1!5:5")},
				[]shown{{"Sheet1!A1:A3", "=A1>2"}, {"Sheet1!C1:E1", "=C2>0"}, {"Sheet1!B1:B3", "=A1"}, {"Sheet1!D5:D6", "=#REF!"}}, []string{"Sheet1!D5:D6"}},
			{"row.insert 1", &ops.RowInsert{At: ops.AtRows("Sheet1!1:1"), Position: ops.Before, Count: ops.Ptr(2)},
				[]shown{{"Sheet1!A3:A5", "=A3>2"}, {"Sheet1!C3:E3", "=C4>0"}, {"Sheet1!B3:B5", "=A3"}, {"Sheet1!D7:D9", "=$D$7"}}, nil},
			{"column.delete C", &ops.ColumnDelete{At: ops.AtCols("Sheet1!C:C")},
				[]shown{{"Sheet1!A1:A3", "=A1>2"}, {"Sheet1!C1:D1", "=C2>0"}, {"Sheet1!B1:B3", "=A1"}, {"Sheet1!C5:C7", "=$C$5"}}, nil},
			{"column.insert A", &ops.ColumnInsert{At: ops.AtCols("Sheet1!A:A"), Position: ops.Before},
				[]shown{{"Sheet1!B1:B3", "=B1>2"}, {"Sheet1!D1:F1", "=D2>0"}, {"Sheet1!C1:C3", "=B1"}, {"Sheet1!E5:E7", "=$E$5"}}, nil},
		} {
			out := t.TempDir() + "/out.xlsx"
			res, err := Run(in, ops.NewPlan(tc.op), Options{Out: out})
			if err != nil {
				t.Fatalf("%s: %v", tc.name, err)
			}
			var refs []string
			for _, h := range res.Hazards {
				if h.Kind == "ref-error" {
					refs = append(refs, h.ID)
				}
			}
			if !slices.Equal(refs, tc.hazards) {
				t.Errorf("%s: ref-error hazards %v, want %v", tc.name, refs, tc.hazards)
			}
			data, err := os.ReadFile(out) //nolint:gosec // test output
			if err != nil {
				t.Fatal(err)
			}
			c, err := read.Cells(data, read.CellsRequest{Sheet: "sheet:Sheet1"}, read.Options{})
			if err != nil {
				t.Fatal(err)
			}
			var got []shown
			for _, cf := range c.ConditionalFormats {
				for _, r := range cf.Rules {
					got = append(got, shown{cf.At, r.Formulas[0]})
				}
			}
			for _, v := range c.Validations {
				got = append(got, shown{v.At, v.Formula1})
			}
			if !slices.Equal(got, tc.want) {
				t.Errorf("%s: read shows %v, want %v", tc.name, got, tc.want)
			}
		}
	})
}
