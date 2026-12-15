package apply

import (
	"errors"
	"os"
	"path/filepath"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
	"github.com/jhnoel/documentdriver/internal/xlsx/xlsxtest"
)

// edgeBook is a workbook whose sheet Two has content that reaches the
// last row or column without data there: a column run to 16384, an
// empty formatted row at 1,048,576 (as LibreOffice writes), formulas,
// an autoFilter, merges, a conditional format, a data validation and
// defined names ending at XFD or 1,048,576.
func edgeBook() xlsxtest.Book {
	return xlsxtest.Book{
		DefinedNames: `<definedName name="_xlnm.Print_Area" localSheetId="1">Two!$A$1:$XFD$1048576</definedName>` +
			`<definedName name="Cols">Two!$C:$XFD</definedName><definedName name="Rows">Two!$4:$1048576</definedName>`,
		Sheets: []xlsxtest.Sheet{
			{Name: "One", Rows: `<row r="1"><c r="A1"><f>Two!A3</f></c></row>`},
			{Name: "Two", Dimension: "A1:C3",
				Head: `<cols><col min="5" max="16384" width="9" customWidth="1"/></cols>`,
				Rows: `<row r="1"><c r="B1"><f>SUM(C1:XFD1)</f></c><c r="C1"><f>SUM(A3:A1048576)</f></c></row>` +
					`<row r="3"><c r="A3"><v>1</v></c></row><row r="1048576" ht="12.8" customHeight="1"></row>`,
				Tail: `<autoFilter ref="A1:XFD1"/><mergeCells count="2"><mergeCell ref="C5:XFD5"/><mergeCell ref="A7:A1048576"/></mergeCells>` +
					`<conditionalFormatting sqref="A1:XFD1048576"><cfRule type="cellIs" dxfId="0" priority="1" operator="greaterThan"><formula>1</formula></cfRule></conditionalFormatting>` +
					`<dataValidations count="1"><dataValidation type="whole" operator="between" sqref="B:XFD 4:1048576"><formula1>0</formula1><formula2>10</formula2></dataValidation></dataValidations>`},
		},
	}
}

// TestInsertAtSheetEdge (hunt4 finding 5): column.insert and row.insert
// on a sheet whose content reaches the last column or row, with no
// data pushed past it, apply through the gate: the column run and the
// ranges to the edge keep their end there, the empty edge row goes,
// and no part the result does not list changes. A cell that would be
// pushed past the edge still refuses, and a plan that fails after the
// insert writes nothing.
func TestInsertAtSheetEdge(t *testing.T) {
	xlsxtest.Skip(t, func() {
		in, err := edgeBook().Write(t.TempDir(), "in.xlsx")
		if err != nil {
			t.Fatal(err)
		}
		data, err := os.ReadFile(in) //nolint:gosec // test input
		if err != nil {
			t.Fatal(err)
		}
		for _, tc := range []struct {
			name string
			op   ops.Spec
			want []string
		}{
			{"column.insert", &ops.ColumnInsert{At: ops.AtCols("Two!B:B"), Position: ops.Before}, []string{
				`<col min="6" max="16384" width="9" customWidth="1"/>`, `<c r="C1"><f>SUM(D1:XFD1)</f>`, `<autoFilter ref="A1:XFD1"/>`,
				`<mergeCell ref="D5:XFD5"/>`, `sqref="A1:XFD1048576"`, `sqref="C:XFD 4:1048576"`, `<row r="1048576" ht="12.8" customHeight="1"></row>`,
				`Two!$A$1:$XFD$1048576`, `Two!$D:$XFD`}},
			{"row.insert", &ops.RowInsert{At: ops.AtRows("Two!2:2"), Position: ops.Before}, []string{
				`<col min="5" max="16384" width="9" customWidth="1"/>`, `<f>SUM(A4:A1048576)</f>`, `<mergeCell ref="A8:A1048576"/>`,
				`sqref="B:XFD 5:1048576"`, `</row></sheetData>`, `Two!$5:$1048576`, `<c r="A1"><f>Two!A4</f>`}},
		} {
			out := filepath.Join(t.TempDir(), "out.xlsx")
			got, err := Run(in, ops.NewPlan(tc.op), Options{Out: out})
			if err != nil {
				t.Errorf("%s: %v", tc.name, err)
				continue
			}
			written, err := os.ReadFile(out) //nolint:gosec // test output
			if err != nil {
				t.Fatal(err)
			}
			checkUntouched(t, data, written, got.Parts)
			parts, err := xlsxtest.Parts(written)
			if err != nil {
				t.Fatal(err)
			}
			all := string(parts["xl/workbook.xml"]) + string(parts["xl/worksheets/sheet1.xml"]) + string(parts["xl/worksheets/sheet2.xml"])
			for _, w := range tc.want {
				if !strings.Contains(all, w) {
					t.Errorf("%s: output lacks %s", tc.name, w)
				}
			}
			if tc.name == "row.insert" && strings.Contains(all, `r="1048576"`) {
				t.Errorf("row.insert kept the row pushed past the edge")
			}
			// Atomicity: a later op that fails leaves nothing written.
			out2 := filepath.Join(t.TempDir(), "out2.xlsx")
			if _, err := Run(in, ops.NewPlan(tc.op, &ops.CellSet{At: ops.AtCell("'dd no such sheet'!A1"), Value: ops.Num(1)}), Options{Out: out2}); err == nil {
				t.Errorf("%s: the failing plan applied", tc.name)
			}
			if _, err := os.Stat(out2); !errors.Is(err, os.ErrNotExist) {
				t.Errorf("%s: a failed plan wrote %s: %v", tc.name, out2, err)
			}
		}
		// Data at the edge still refuses.
		b := edgeBook()
		b.Sheets[1].Rows = strings.Replace(b.Sheets[1].Rows, `<row r="3"><c r="A3"><v>1</v></c></row>`, `<row r="3"><c r="A3"><v>1</v></c><c r="XFD3"><v>2</v></c></row>`, 1)
		in2, err := b.Write(t.TempDir(), "in.xlsx")
		if err != nil {
			t.Fatal(err)
		}
		_, err = Run(in2, ops.NewPlan(&ops.ColumnInsert{At: ops.AtCols("Two!B:B"), Position: ops.Before}), Options{DryRun: true})
		var e *cli.Error
		if !errors.As(err, &e) || e.Code != cli.CodeOperationFailed || !strings.Contains(e.Detail, "past column XFD") {
			t.Errorf("a cell pushed past XFD: %v", err)
		}
	})
}
