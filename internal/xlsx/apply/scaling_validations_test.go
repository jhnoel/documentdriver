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

// validationBook is a sheet of rows rows (xlsxtest.Grid) with a whole
// number validation on column A of every row.
func validationBook(t testing.TB, rows int) string {
	t.Helper()
	var dv strings.Builder
	dv.WriteString(`<dataValidations count="` + strconv.Itoa(rows) + `">`)
	for r := 1; r <= rows; r++ {
		n := strconv.Itoa(r)
		dv.WriteString(`<dataValidation type="whole" operator="greaterThan" showErrorMessage="1" sqref="A` + n + `"><formula1>B` + n + `</formula1></dataValidation>`)
	}
	dv.WriteString("</dataValidations>")
	p, err := xlsxtest.Book{SST: []string{"<t>x</t>"}, Sheets: []xlsxtest.Sheet{{Name: "Budget", Rows: xlsxtest.Grid(rows, 10), Tail: dv.String()}}}.Write(t.TempDir(), "dv.xlsx")
	if err != nil {
		t.Fatal(err)
	}
	return p
}

// TestScalingValidations: range.set_validation replacing one validation
// and range.delete_validation removing every one are linear in the
// sheet and its validations (units of 25 rows, each with one).
func TestScalingValidations(t *testing.T) {
	xlsxtest.Skip(t, func() {
		laws.Scales(t, "xlsx apply range.set_validation, many validations", func(n int) (func() error, error) {
			in := validationBook(t, n*25)
			p := ops.NewPlan(&ops.RangeSetValidation{At: ops.AtSqref("Budget!A2"), Type: "list", Items: []string{"a", "b"}, ShowErrorMessage: ops.Ptr(true)})
			return func() error { _, err := Run(in, p, Options{DryRun: true}); return err }, nil
		})
		laws.Scales(t, "xlsx apply range.delete_validation, every validation", func(n int) (func() error, error) {
			in := validationBook(t, n*25)
			p := ops.NewPlan(&ops.RangeDeleteValidation{At: ops.AtSqref(model.Area("Budget", 1, 1, n*25, 10))})
			return func() error { _, err := Run(in, p, Options{DryRun: true}); return err }, nil
		})
	})
}
