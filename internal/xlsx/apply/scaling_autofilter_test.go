package apply

import (
	"strconv"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/laws"
	"github.com/jhnoel/documentdriver/internal/xlsx/model"
	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
	"github.com/jhnoel/documentdriver/internal/xlsx/xlsxtest"
)

// autoFilterBook is a sheet of rows rows (xlsxtest.Grid, 10 columns)
// with a filter over all of them whose every column has a button
// setting (no criteria), and rows defined names besides its
// _xlnm._FilterDatabase.
func autoFilterBook(t testing.TB, rows int) string {
	t.Helper()
	var af, names strings.Builder
	af.WriteString(`<autoFilter ref="A1:J` + strconv.Itoa(rows) + `">`)
	for c := range 10 {
		af.WriteString(`<filterColumn colId="` + strconv.Itoa(c) + `" hiddenButton="1"/>`)
	}
	af.WriteString(`<sortState ref="A2:J` + strconv.Itoa(rows) + `"><sortCondition ref="B2:B` + strconv.Itoa(rows) + `"/></sortState></autoFilter>`)
	for r := 1; r <= rows; r++ {
		names.WriteString(`<definedName name="n` + strconv.Itoa(r) + `">Budget!$A$` + strconv.Itoa(r) + `</definedName>`)
	}
	names.WriteString(`<definedName name="_xlnm._FilterDatabase" localSheetId="0" hidden="1">Budget!$A$1:$J$` + strconv.Itoa(rows) + `</definedName>`)
	p, err := xlsxtest.Book{SST: []string{"<t>x</t>"}, DefinedNames: names.String(), Sheets: []xlsxtest.Sheet{{Name: "Budget", Rows: xlsxtest.Grid(rows, 10), Tail: af.String()}}}.Write(t.TempDir(), "af.xlsx")
	if err != nil {
		t.Fatal(err)
	}
	return p
}

// TestScalingAutoFilter: range.set_auto_filter moving the filter (its
// element and the name rewritten) and range.delete_auto_filter are
// linear in the sheet and the workbook's defined names (units of 25
// rows and 25 names), in bytes and allocations; and so is a column
// insert through the filter (its columns and sort state shifted).
func TestScalingAutoFilter(t *testing.T) {
	xlsxtest.Skip(t, func() {
		laws.Scales(t, "xlsx apply range.set_auto_filter, many rows and names", func(n int) (func() error, error) {
			in := autoFilterBook(t, n*25)
			p := ops.NewPlan(&ops.RangeSetAutoFilter{At: ops.AtRange(model.Area("Budget", 1, 1, n*25, 5))})
			return func() error { _, err := Run(in, p, Options{DryRun: true}); return err }, nil
		})
		laws.TimeScales(t, "xlsx apply range.set_auto_filter, many rows and names", func(n int) (func() error, error) {
			in := autoFilterBook(t, n*25)
			p := ops.NewPlan(&ops.RangeSetAutoFilter{At: ops.AtRange(model.Area("Budget", 1, 1, n*25, 5))})
			return func() error { _, err := Run(in, p, Options{DryRun: true}); return err }, nil
		})
		laws.Scales(t, "xlsx apply range.delete_auto_filter, many rows and names", func(n int) (func() error, error) {
			in := autoFilterBook(t, n*25)
			p := ops.NewPlan(&ops.RangeDeleteAutoFilter{At: ops.AtText("sheet:Budget")})
			return func() error { _, err := Run(in, p, Options{DryRun: true}); return err }, nil
		})
		laws.Scales(t, "xlsx apply column.insert through a filter, many rows and names", func(n int) (func() error, error) {
			in := autoFilterBook(t, n*25)
			p := ops.NewPlan(&ops.ColumnInsert{At: ops.AtCols("Budget!C:C"), Position: ops.Before})
			return func() error { _, err := Run(in, p, Options{DryRun: true}); return err }, nil
		})
	})
}
