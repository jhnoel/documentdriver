package apply

import (
	"strconv"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/laws"
	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
	"github.com/jhnoel/documentdriver/internal/xlsx/xlsxtest"
)

// shiftNamesBook is a small Budget sheet and n workbook-scoped defined
// names, Shift_k pointing at Budget!$B$(k+1), so that inserting or
// deleting row 1 or column A rewrites every one of them (none turns
// into #REF!).
func shiftNamesBook(t *testing.T, n int) string {
	t.Helper()
	var names strings.Builder
	for k := 1; k <= n; k++ {
		names.WriteString(`<definedName name="Shift_` + strconv.Itoa(k) + `">Budget!$B$` + strconv.Itoa(k+1) + `</definedName>`)
	}
	return writeBook(t, xlsxtest.Book{SST: []string{"<t>x</t>"}, DefinedNames: names.String(), Sheets: []xlsxtest.Sheet{
		{Name: "Budget", Rows: xlsxtest.Grid(2, 2)},
	}})
}

// shiftOthersBook is a small Budget sheet and a sheet Other of n rows,
// each holding one formula that points at Budget (=Budget!$B$(k+1)), so
// that inserting or deleting row 1 or column A rewrites n formulas on
// another sheet.
func shiftOthersBook(t *testing.T, n int) string {
	t.Helper()
	var rows strings.Builder
	for k := 1; k <= n; k++ {
		r := strconv.Itoa(k)
		rows.WriteString(`<row r="` + r + `"><c r="A` + r + `"><f>Budget!$B$` + strconv.Itoa(k+1) + `</f><v>0</v></c></row>`)
	}
	return writeBook(t, xlsxtest.Book{SST: []string{"<t>x</t>"}, Sheets: []xlsxtest.Sheet{
		{Name: "Budget", Rows: xlsxtest.Grid(2, 2)},
		{Name: "Other", Rows: rows.String()},
	}})
}

// shiftPlans are the four structural edits that move every reference
// of the shift books: row.insert before row 1, row.delete of row 1,
// column.insert before column A and column.delete of column A.
func shiftPlans() []struct {
	name string
	plan *ops.Plan
} {
	return []struct {
		name string
		plan *ops.Plan
	}{
		{"row.insert", ops.NewPlan(&ops.RowInsert{At: ops.AtRows("Budget!1:1"), Position: ops.Before})},
		{"row.delete", ops.NewPlan(&ops.RowDelete{At: ops.AtRows("Budget!1:1")})},
		{"column.insert", ops.NewPlan(&ops.ColumnInsert{At: ops.AtCols("Budget!A:A"), Position: ops.Before})},
		{"column.delete", ops.NewPlan(&ops.ColumnDelete{At: ops.AtCols("Budget!A:A")})},
	}
}

// TestScalingShiftNames: a structural edit that rewrites every defined
// name of the workbook is linear in the names (one unit is one name),
// not a walk of every name and a workbook handle per rewritten name; and
// one that rewrites a formula per row of another sheet is linear in
// those formulas.
func TestScalingShiftNames(t *testing.T) {
	xlsxtest.Skip(t, func() {
		for _, c := range shiftPlans() {
			laws.Scales(t, "xlsx apply "+c.name+", every defined name shifted", func(n int) (func() error, error) {
				in := shiftNamesBook(t, n)
				return func() error { _, err := Run(in, c.plan, Options{DryRun: true}); return err }, nil
			})
			laws.Scales(t, "xlsx apply "+c.name+", a formula per row of another sheet shifted", func(n int) (func() error, error) {
				in := shiftOthersBook(t, n)
				return func() error { _, err := Run(in, c.plan, Options{DryRun: true}); return err }, nil
			})
		}
	})
}
