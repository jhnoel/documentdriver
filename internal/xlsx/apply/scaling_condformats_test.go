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

// condFormatBook is a sheet of rows rows (xlsxtest.Grid) with a cellIs
// rule on column A of every row, each naming one of two dxfs.
func condFormatBook(t testing.TB, rows int) string {
	t.Helper()
	var cf strings.Builder
	for r := 1; r <= rows; r++ {
		n := strconv.Itoa(r)
		cf.WriteString(`<conditionalFormatting sqref="A` + n + `"><cfRule type="cellIs" dxfId="` + strconv.Itoa(r%2) + `" priority="` + n + `" operator="greaterThan"><formula>B` + n + `</formula></cfRule></conditionalFormatting>`)
	}
	p, err := xlsxtest.Book{SST: []string{"<t>x</t>"}, Dxfs: cfDxfs[:2], Sheets: []xlsxtest.Sheet{{Name: "Budget", Rows: xlsxtest.Grid(rows, 10), Tail: cf.String()}}}.Write(t.TempDir(), "cf.xlsx")
	if err != nil {
		t.Fatal(err)
	}
	return p
}

// TestScalingCondFormats: range.set_conditional_format replacing one
// block (with a new dxf) and range.delete_conditional_format removing
// every one are linear in the sheet and its conditional formats (units
// of 25 rows, each with one), in bytes and allocations, and the set in
// time too (a splice of one empty replacement per touching element was
// quadratic in time only).
func TestScalingCondFormats(t *testing.T) {
	xlsxtest.Skip(t, func() {
		laws.Scales(t, "xlsx apply range.set_conditional_format, many conditional formats", func(n int) (func() error, error) {
			in := condFormatBook(t, n*25)
			p := ops.NewPlan(&ops.RangeSetConditionalFormat{At: ops.AtSqref("Budget!A2"), Rules: []ops.CondRule{
				{Type: "cell_is", Operator: ops.Ptr("less_than"), Formulas: []string{"=0"}, Dxf: &ops.CondDxf{Fill: ops.Ptr("00FF00")}}}})
			return func() error { _, err := Run(in, p, Options{DryRun: true}); return err }, nil
		})
		laws.TimeScales(t, "xlsx apply range.set_conditional_format, many conditional formats", func(n int) (func() error, error) {
			in := condFormatBook(t, n*25)
			p := ops.NewPlan(&ops.RangeSetConditionalFormat{At: ops.AtSqref("Budget!A2"), Rules: []ops.CondRule{{Type: "unique_values"}}})
			return func() error { _, err := Run(in, p, Options{DryRun: true}); return err }, nil
		})
		laws.Scales(t, "xlsx apply range.delete_conditional_format, every conditional format", func(n int) (func() error, error) {
			in := condFormatBook(t, n*25)
			p := ops.NewPlan(&ops.RangeDeleteConditionalFormat{At: ops.AtSqref(model.Area("Budget", 1, 1, n*25, 10))})
			return func() error { _, err := Run(in, p, Options{DryRun: true}); return err }, nil
		})
	})
}
