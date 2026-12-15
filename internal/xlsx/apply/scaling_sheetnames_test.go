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

// otherNamesBook is a book of sheets Budget, Other and Third with n
// workbook-scoped names on Other and n names scoped to Budget, each
// naming one cell.
func otherNamesBook(t *testing.T, n int) string {
	t.Helper()
	var b strings.Builder
	for i := 1; i <= n; i++ {
		k := strconv.Itoa(i)
		b.WriteString(`<definedName name="W_` + k + `">Other!$A$` + k + `</definedName>`)
		b.WriteString(`<definedName name="L_` + k + `" localSheetId="0">Budget!$A$` + k + `</definedName>`)
	}
	return writeBook(t, xlsxtest.Book{SST: []string{"<t>x</t>"}, DefinedNames: b.String(), Sheets: []xlsxtest.Sheet{
		{Name: "Budget", Rows: xlsxtest.Grid(2, 2)},
		{Name: "Other", Rows: xlsxtest.Grid(1, 1)},
		{Name: "Third", Rows: xlsxtest.Grid(1, 1)},
	}})
}

// TestScalingSheetNames: sheet.rename and sheet.delete of a sheet that
// n defined names refer to rewrite every one of them in time and memory
// linear in the names (one unit is two names), not with a walk of the
// workbook per rewritten name.
func TestScalingSheetNames(t *testing.T) {
	xlsxtest.Skip(t, func() {
		for _, c := range []struct {
			name string
			op   ops.Spec
		}{
			{"xlsx apply sheet.rename, many names", &ops.SheetRename{At: ops.AtSheet(model.SheetID("Other")), Name: "Renamed"}},
			{"xlsx apply sheet.delete, many names", &ops.SheetDelete{At: ops.AtSheet(model.SheetID("Other"))}},
		} {
			setup := func(n int) (func() error, error) {
				in := otherNamesBook(t, n)
				p := ops.NewPlan(c.op)
				return func() error { _, err := Run(in, p, Options{DryRun: true}); return err }, nil
			}
			laws.Scales(t, c.name, setup)
			laws.TimeScales(t, c.name, setup)
		}
	})
}
